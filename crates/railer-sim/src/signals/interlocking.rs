//! Asks for the routes of the trains, moves and locks the switches, and chooses the aspects.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::Arc;

use anyhow::ensure;
use serde::{Deserialize, Serialize};

use super::dispatcher::{Dispatcher, SavedDispatcher, TrainPosition};
use super::followed_train::{FollowedTrain, Route, SavedFollowedTrain};
use super::places::TracksidePlaces;
use super::sections::{Branch, MetSection, Sections};
use super::{BlockStretch, RouteState, SignalBlock, SwitchPosition, SwitchState};
use crate::format::signalling::{
    AspectIndex, BlockCondition, RouteCondition, Rule, SignallingFile,
};
use crate::format::track::{NodeId, Side, Signal, SignalId, SignalKind, SignalMount};
use crate::track::{DirectedSegment, Direction, Path, Track};
use crate::train::{Train, TrainId};
use crate::world::{Event, STANDSTILL_SPEED, STEP_SECONDS};

/// Kilometres per hour, above which a track is not one of a yard.
const MAIN_TRACK_SPEED: f64 = 40.0;

/// What a save holds of the interlocking, or an area hands over to the next one: by id, so that it
/// fits another part of the same network. The ways and the blocks come again from it.
#[derive(Deserialize, Serialize)]
pub struct SavedInterlocking {
    /// In `SignallingFile::aspects`.
    shown_aspects: BTreeMap<SignalId, usize>,
    switches: BTreeMap<NodeId, SwitchState>,
    trains: BTreeMap<TrainId, SavedFollowedTrain>,
    run_past: BTreeSet<SignalId>,
    dispatcher: Option<SavedDispatcher>,
    is_order_changed: bool,
    is_by_hand: bool,
}

impl SavedInterlocking {
    /// The others are followed again from their place, once they are back.
    pub fn keep_trains(&mut self, is_kept: impl Fn(TrainId) -> bool) {
        self.trains.retain(|&id, _| is_kept(id));
    }

    /// Without changing those it has.
    pub fn add_switches(&mut self, others: &BTreeMap<NodeId, SwitchState>) {
        for (&node, &state) in others {
            self.switches.entry(node).or_insert(state);
        }
    }

    /// Those that are not on this track, and no longer as they were at first.
    pub fn switches_out_of(&self, track: &Track) -> BTreeMap<NodeId, SwitchState> {
        let known: BTreeSet<NodeId> = track.switches().iter().map(|node| node.id).collect();
        let far = self.switches.iter().filter(|&(node, state)| {
            !known.contains(node) && state.position != SwitchPosition::Through
        });
        far.map(|(&node, &state)| (node, state)).collect()
    }
}

pub struct Interlocking {
    pub rules: SignallingFile,
    /// One per signal, in the order of the track file.
    pub shown_aspects: Vec<AspectIndex>,
    /// In the same order.
    signals: Vec<SignalSettings>,
    sections: Arc<Sections>,
    /// In the order of the track file.
    kinds: Arc<[SignalKind]>,
    /// In the order of `Sections::switches`.
    switches: Vec<SwitchState>,
    trains: BTreeMap<TrainId, FollowedTrain>,
    /// One per signal: a shunting signal opened by the route of a train that only runs past it.
    is_run_past: Vec<bool>,
    /// One per signal, computed again only when a switch or a signal it met changes.
    ways: Vec<BlockWay>,
    /// Those of the switches when `ways` was last brought up to date.
    way_positions: Vec<SwitchPosition>,
    /// Those the shown aspects were chosen from.
    blocks: Vec<Block>,
    /// Gives each section an order of trains. Missing when they take their ways as these get free.
    dispatcher: Option<Dispatcher>,
    is_order_changed: bool,
    /// The player sets the switches, and no route is asked. See docs/SIGNALS.md.
    is_by_hand: bool,
    /// How many times a switch was sent to its other position.
    switch_changes: u64,
}

struct SignalSettings {
    id: SignalId,
    kind: SignalKind,
    shows_reduced_speed: Option<u32>,
    /// For the trains that use the track in its usual direction.
    is_usual_direction: bool,
    directed_segment: DirectedSegment,
    /// From the entrance of the segment.
    distance: f64,
}

#[derive(Clone, Copy, Default)]
struct SectionState {
    is_occupied: bool,
    /// By trains that go forward, then by those that go backward.
    is_held: [bool; 2],
}

/// From a signal to the next one, by the switches as they stand.
struct Way {
    /// Distances from the entrance of each segment.
    stretches: Vec<(DirectedSegment, f64, f64)>,
    next_signal: Option<usize>,
    /// It ends at a switch set for the other branch.
    is_cut: bool,
    /// It goes on out of the area.
    is_open: bool,
    /// Those whose position chose the way.
    met_switches: Vec<usize>,
    /// Those that end it, or that it goes past because they are run past.
    met_signals: Vec<usize>,
}

/// What the block of a signal keeps as long as its way stays the same.
struct BlockWay {
    /// With whether the way goes through them forward.
    sections: Vec<(usize, bool)>,
    length: f64,
    stopping_distance: f64,
    diverging_speed: Option<f64>,
    next_signal: Option<usize>,
    is_cut: bool,
    /// It goes on out of the area.
    is_open: bool,
    met_switches: Vec<usize>,
    met_signals: Vec<usize>,
}

#[derive(Debug, PartialEq)]
struct Block {
    is_route_set: bool,
    is_occupied: bool,
    length: f64,
    /// To stop from the fastest speed at the signal that the limits after it leave possible.
    stopping_distance: f64,
    /// Kilometres per hour, the lowest of the switches it takes by their diverging branch.
    diverging_speed: Option<f64>,
    next_signal: Option<usize>,
    /// Only by hand: the way goes on to the end of the track.
    track_ends: bool,
}

impl Interlocking {
    pub fn new(track: &Track, places: &TracksidePlaces<usize>, rules: SignallingFile) -> Self {
        let sections = Sections::new(track);
        let signals = track
            .signals()
            .iter()
            .map(|signal| {
                let length = track
                    .segment(signal.segment)
                    .map_or(0.0, |segment| segment.length());
                let direction = Direction::from(signal.direction);
                SignalSettings {
                    id: signal.id,
                    kind: signal.kind,
                    shows_reduced_speed: signal.shows_reduced_speed,
                    is_usual_direction: is_usual_direction(
                        track,
                        &sections,
                        rules.usual_side,
                        signal,
                    ),
                    directed_segment: DirectedSegment {
                        segment: signal.segment,
                        direction,
                    },
                    distance: match direction {
                        Direction::Forward => signal.distance.min(length),
                        Direction::Backward => length - signal.distance.min(length),
                    },
                }
            })
            .collect();
        let mut interlocking = Self {
            rules,
            shown_aspects: Vec::new(),
            signals,
            switches: vec![
                SwitchState {
                    position: SwitchPosition::Through,
                    moved_share: 1.0,
                    is_locked: false,
                };
                sections.switches.len()
            ],
            sections: Arc::new(sections),
            kinds: track.signals().iter().map(|signal| signal.kind).collect(),
            trains: BTreeMap::new(),
            is_run_past: vec![false; track.signals().len()],
            ways: Vec::new(),
            way_positions: Vec::new(),
            blocks: Vec::new(),
            dispatcher: None,
            is_order_changed: false,
            is_by_hand: false,
            switch_changes: 0,
        };
        interlocking.way_positions = interlocking.switch_positions();
        interlocking.ways = interlocking.all_ways(track, places);
        interlocking.choose_aspects(track, places);
        interlocking
    }

    pub fn save(&self) -> SavedInterlocking {
        let ids = || self.signals.iter().map(|signal| signal.id);
        SavedInterlocking {
            shown_aspects: ids()
                .zip(self.shown_aspects.iter().map(|aspect| aspect.0))
                .collect(),
            switches: self.switches().collect(),
            trains: self
                .trains
                .iter()
                .map(|(&id, train)| (id, train.save()))
                .collect(),
            run_past: ids()
                .zip(&self.is_run_past)
                .filter(|(_, is_run_past)| **is_run_past)
                .map(|(id, _)| id)
                .collect(),
            dispatcher: self.dispatcher.as_ref().map(Dispatcher::save),
            is_order_changed: self.is_order_changed,
            is_by_hand: self.is_by_hand,
        }
    }

    /// On an interlocking just made with the same rules, from the same track or another part of the same
    /// network. Trains must be on it. What it does not say stays as on a new one.
    pub fn restore(
        &mut self,
        track: &Track,
        places: &TracksidePlaces<usize>,
        saved: SavedInterlocking,
    ) -> anyhow::Result<()> {
        let aspect_count = self.rules.aspects.len();
        ensure!(
            saved
                .shown_aspects
                .values()
                .all(|&aspect| aspect < aspect_count),
            "the saved signals are not those of these rules"
        );
        for (switch, state) in self.sections.switches.iter().zip(&mut self.switches) {
            if let Some(known) = saved.switches.get(&switch.node) {
                *state = *known;
            }
        }
        // By hand, the ways pass the switches met from a branch: none can be kept from the other mode.
        let are_ways_outdated = self.is_by_hand != saved.is_by_hand;
        self.is_by_hand = saved.is_by_hand;
        let previous_run_past = std::mem::replace(
            &mut self.is_run_past,
            if saved.is_by_hand {
                run_past_by_hand(track)
            } else {
                let ids = self.signals.iter().map(|signal| signal.id);
                ids.map(|id| saved.run_past.contains(&id)).collect()
            },
        );
        self.is_order_changed = saved.is_order_changed;
        self.trains = saved
            .trains
            .into_iter()
            .map(|(id, train)| {
                let train = FollowedTrain::from_saved(train, |path| self.way_along(places, path));
                (id, train)
            })
            .collect();
        self.dispatcher = saved
            .dispatcher
            .map(|dispatcher| self.restore_dispatcher(places, dispatcher))
            .transpose()?;
        if are_ways_outdated {
            self.way_positions = self.switch_positions();
            self.ways = self.all_ways(track, places);
        } else {
            self.update_ways(track, places, &previous_run_past);
        }
        // Of the signals that were not there. The rest stays as it was until the next change.
        let (switches, is_run_past) = (self.switches.clone(), self.is_run_past.clone());
        self.choose_aspects(track, places);
        self.switches = switches;
        self.is_run_past = is_run_past;
        for (signal, shown) in self.signals.iter().zip(&mut self.shown_aspects) {
            if let Some(&known) = saved.shown_aspects.get(&signal.id) {
                *shown = AspectIndex(known);
            }
        }
        // Empty, the blocks count as changed: the aspects are chosen again at the next change.
        self.blocks = Vec::new();
        Ok(())
    }

    pub fn restore_dispatcher(
        &self,
        places: &TracksidePlaces<usize>,
        saved: SavedDispatcher,
    ) -> anyhow::Result<Dispatcher> {
        Dispatcher::from_saved(saved, self.sections.count, |path| {
            self.way_along(places, path)
        })
    }

    fn way_along(&self, places: &TracksidePlaces<usize>, path: Path) -> FollowedTrain {
        FollowedTrain::from_path(path, &self.sections, places, |signal| {
            self.signals[signal].kind
        })
    }

    pub fn step(
        &mut self,
        track: &Track,
        places: &TracksidePlaces<usize>,
        trains: &BTreeMap<TrainId, Train>,
        clock_seconds: f64,
        events: &mut Vec<Event>,
    ) {
        let have_trains_moved = self.follow_trains(track, places, trains, clock_seconds);
        let have_switches_moved = self.move_switches(events);
        if have_trains_moved || have_switches_moved || self.is_order_changed {
            self.is_order_changed = false;
            self.request_routes(clock_seconds);
            self.lock_routes(events);
            self.choose_aspects(track, places);
        }
    }

    pub fn switch(&self, node: NodeId) -> Option<SwitchState> {
        Some(self.switches[self.switch_index(node)?])
    }

    fn switch_index(&self, node: NodeId) -> Option<usize> {
        self.sections
            .switches
            .iter()
            .position(|switch| switch.node == node)
    }

    pub fn switches(&self) -> impl Iterator<Item = (NodeId, SwitchState)> {
        self.sections
            .switches
            .iter()
            .map(|switch| switch.node)
            .zip(self.switches.iter().copied())
    }

    pub fn is_by_hand(&self) -> bool {
        self.is_by_hand
    }

    pub fn switch_changes(&self) -> u64 {
        self.switch_changes
    }

    pub fn set_by_hand(&mut self, track: &Track, places: &TracksidePlaces<usize>) {
        if self.is_by_hand {
            return;
        }
        self.is_by_hand = true;
        self.dispatcher = None;
        for train in self.trains.values_mut() {
            train.may_depart = false;
            train.routes.clear();
        }
        // A shunting signal on a main track must not slow the trains that run past it.
        self.is_run_past = run_past_by_hand(track);
        self.ways = self.all_ways(track, places);
        self.blocks = Vec::new();
        self.choose_aspects(track, places);
        self.is_order_changed = true;
    }

    /// To the other position. Missing for an unknown switch.
    pub fn throw_switch(&mut self, node: NodeId) -> Option<SwitchPosition> {
        let index = self.switch_index(node)?;
        let position = match self.switches[index].position {
            SwitchPosition::Through => SwitchPosition::Diverging,
            SwitchPosition::Diverging => SwitchPosition::Through,
        };
        self.command_switch((index, position), false);
        self.is_order_changed = true;
        Some(position)
    }

    /// Whether this stretch of a path stands on the section of the switch.
    pub fn is_on_switch(
        &self,
        node: NodeId,
        path: &Path,
        rear_distance: f64,
        front_distance: f64,
    ) -> bool {
        self.switch_index(node).is_some_and(|index| {
            self.sections.along_path(path).iter().any(|met| {
                met.section == index
                    && met.start_distance < front_distance
                    && rear_distance < met.end_distance
            })
        })
    }

    pub fn routes(&self) -> impl Iterator<Item = RouteState> {
        self.trains.iter().flat_map(move |(&id, train)| {
            let signal_id = move |index: usize| self.signals[train.signals[index].signal].id;
            train.routes.iter().map(move |route| RouteState {
                train: id,
                entry: signal_id(route.entry),
                exit: (route.end < train.signals.len()).then(|| signal_id(route.end)),
                is_locked: route.is_locked,
            })
        })
    }

    pub fn may_depart(&self, id: TrainId) -> bool {
        if self.is_by_hand {
            return true;
        }
        self.trains.get(&id).is_none_or(|train| train.may_depart)
    }

    pub fn sections(&self) -> &Arc<Sections> {
        &self.sections
    }

    pub fn kinds(&self) -> &Arc<[SignalKind]> {
        &self.kinds
    }

    pub fn dispatcher(&self) -> Option<&Dispatcher> {
        self.dispatcher.as_ref()
    }

    /// Its changes count from the next step on.
    pub fn change_order(&mut self) -> Option<&mut Dispatcher> {
        self.is_order_changed = true;
        self.dispatcher.as_mut()
    }

    /// From now on no train gets a way before its turn. They all stay where they are until then.
    pub fn start_dispatching(&mut self, clock_seconds: f64) {
        let mut dispatcher = Dispatcher::new(self.sections.count);
        for (&id, train) in &mut self.trains {
            train.may_depart = false;
            train.routes.clear();
            dispatcher.stand(id, train, clock_seconds);
        }
        self.dispatcher = Some(dispatcher);
        self.is_order_changed = true;
    }

    /// Of the trains that the dispatcher follows, with one past the last section that each holds.
    pub fn positions(
        &self,
        trains: &BTreeMap<TrainId, Train>,
    ) -> BTreeMap<TrainId, (TrainPosition, usize)> {
        self.trains
            .iter()
            .filter_map(|(&id, followed)| {
                let train = trains.get(&id)?;
                let position = TrainPosition {
                    front_distance: train.front_distance(),
                    rear_distance: train.rear_distance(),
                    first_axle_distance: train.front_distance() - train.front_overhang(),
                    is_standing: train.speed().abs() < STANDSTILL_SPEED,
                };
                let held_end = followed.held_sections().max().map_or(0, |last| last + 1);
                Some((id, (position, held_end)))
            })
            .collect()
    }

    /// The train that keeps this one from its next route, and where along its path.
    pub fn waits_for(&self, id: TrainId) -> Option<(TrainId, f64)> {
        if self.is_by_hand {
            return None;
        }
        let train = self.trains.get(&id).filter(|train| train.has_driver)?;
        // One that is in its way, though it has its route: it passed a closed signal.
        let held_end = train.held_sections().max().map_or(0, |last| last + 1);
        let in_the_way = (train.front_section + 1..held_end).find_map(|index| {
            let held = &train.sections[index];
            self.trains.iter().find_map(|(&other, occupier)| {
                let is_there = occupier.sections[occupier.rear_section..=occupier.front_section]
                    .iter()
                    .any(|met| met.section == held.section && met.is_forward != held.is_forward);
                (other != id && train.path.joins != Some(other) && is_there)
                    .then_some((other, held.start_distance))
            })
        });
        if in_the_way.is_some() {
            return in_the_way;
        }
        let sections = if train.may_depart {
            let entry = self.next_entry(train)?;
            train.route_from(entry).sections
        } else {
            train.front_section + 1..train.first_section_after_protected_signal()
        };
        if let Some(dispatcher) = &self.dispatcher
            && let Some((other, section)) = dispatcher.first_ahead(id, train, sections.clone())
        {
            let met = train.sections[sections]
                .iter()
                .find(|met| met.section == section);
            return Some((
                other,
                met.map_or(train.front_distance, |met| met.start_distance),
            ));
        }
        sections.into_iter().find_map(|index| {
            let wanted = &train.sections[index];
            self.trains
                .iter()
                .find(|&(&other, holder)| {
                    other != id
                        && train.path.joins != Some(other)
                        && holder
                            .held_sections()
                            .any(|held| holder.sections[held].section == wanted.section)
                })
                .map(|(&other, _)| (other, wanted.start_distance))
        })
    }

    /// Returns whether any train changed section, or met a new signal.
    fn follow_trains(
        &mut self,
        track: &Track,
        places: &TracksidePlaces<usize>,
        trains: &BTreeMap<TrainId, Train>,
        clock_seconds: f64,
    ) -> bool {
        let followed_count = self.trains.len();
        if let Some(dispatcher) = &mut self.dispatcher {
            for &id in self.trains.keys().filter(|id| !trains.contains_key(id)) {
                dispatcher.forget(id);
            }
        }
        self.trains.retain(|id, _| trains.contains_key(id));
        let mut has_changed = self.trains.len() != followed_count;
        for (&id, train) in trains {
            if let Some(followed) = self.trains.get_mut(&id)
                && followed.is_same(train)
            {
                has_changed |= followed.advance(train);
                continue;
            }
            let mut followed = FollowedTrain::new(train, &self.sections, places, |signal| {
                self.signals[signal].kind
            });
            followed.advance(train);
            if let Some(previous) = self.trains.get(&id)
                && previous.has_new_trip(track, train)
            {
                followed.take_over(previous);
            }
            followed.has_driver = train.has_driver();
            // By hand, only what is under the train is ever held.
            if !followed.has_driver || self.is_by_hand {
                followed.may_depart = false;
                followed.routes.clear();
            }
            if let Some(dispatcher) = &mut self.dispatcher {
                followed.may_depart = false;
                if !dispatcher.knows(id, &followed.path) {
                    dispatcher.stand(id, &followed, clock_seconds);
                }
            }
            self.trains.insert(id, followed);
            has_changed = true;
        }
        has_changed
    }

    /// Returns whether any of them has just reached its position.
    fn move_switches(&mut self, events: &mut Vec<Event>) -> bool {
        let mut has_changed = false;
        for (state, switch) in self.switches.iter_mut().zip(&self.sections.switches) {
            if state.moved_share < 1.0 {
                state.moved_share =
                    (state.moved_share + STEP_SECONDS / self.rules.switch_seconds).min(1.0);
                if state.moved_share == 1.0 {
                    has_changed = true;
                    events.push(Event::SwitchMoved {
                        node: switch.node,
                        position: state.position,
                    });
                }
            }
        }
        has_changed
    }

    fn request_routes(&mut self, clock_seconds: f64) {
        if let Some(dispatcher) = &mut self.dispatcher {
            for (&id, train) in &self.trains {
                dispatcher.follow(id, train, clock_seconds);
            }
        }
        self.repeat_switch_orders();
        // A way that one train gets may bring the turn of another one.
        while self.request_routes_once(clock_seconds) && self.dispatcher.is_some() {}
    }

    /// A train that passed a closed signal may have moved a switch of a route since.
    fn repeat_switch_orders(&mut self) {
        let branches: Vec<Branch> = self
            .trains
            .values()
            .flat_map(|train| {
                let routes = train.routes.iter().filter(|route| !route.is_locked);
                routes.flat_map(|route| &train.sections[route.sections.clone()])
            })
            .filter_map(|met| met.branch)
            .collect();
        for branch in branches {
            self.command_switch(branch, false);
        }
    }

    /// Returns whether any train got something.
    fn request_routes_once(&mut self, clock_seconds: f64) -> bool {
        let mut has_given = false;
        let ids: Vec<TrainId> = self.trains.keys().copied().collect();
        for id in ids {
            let could_depart = self.may_depart(id);
            self.give_permission_to_depart(id);
            self.set_switches_without_route(id);
            while let Some(route) = self.next_route(id) {
                let train = &self.trains[&id];
                let is_new = train.is_new;
                let branches: Vec<Branch> = train.sections[route.sections.clone()]
                    .iter()
                    .filter_map(|section| section.branch)
                    .collect();
                for branch in branches {
                    self.command_switch(branch, is_new);
                }
                if let Some(train) = self.trains.get_mut(&id) {
                    train
                        .routes
                        .retain(|set| !(route.entry..route.end).contains(&set.entry));
                    let place = train.routes.partition_point(|set| set.entry < route.entry);
                    train.routes.insert(place, route);
                }
                has_given = true;
            }
            has_given |= self.may_depart(id) != could_depart;
            if let Some(train) = self.trains.get_mut(&id) {
                train.is_new = false;
                if let Some(dispatcher) = &mut self.dispatcher {
                    dispatcher.hold(id, train, train.held_sections(), clock_seconds);
                }
            }
        }
        has_given
    }

    /// The first protected signal ahead without a route, as far as routes are asked.
    fn next_entry(&self, train: &FollowedTrain) -> Option<usize> {
        let end = train
            .destination
            .map_or(train.horizon, |destination| destination.min(train.horizon));
        (train.next_signal..end).find(|&index| {
            train.signals[index].is_protected()
                && !train
                    .routes
                    .iter()
                    .any(|route| (route.entry..route.end).contains(&index))
        })
    }

    fn has_turn(&self, id: TrainId, sections: Range<usize>) -> bool {
        self.dispatcher
            .as_ref()
            .is_none_or(|dispatcher| dispatcher.has_turn(id, &self.trains[&id], sections))
    }

    /// The nearest one that the train needs and does not have yet, if nothing prevents it.
    fn next_route(&self, id: TrainId) -> Option<Route> {
        let train = &self.trains[&id];
        if !train.may_depart {
            return None;
        }
        let entry = self.next_entry(train)?;
        let route = train.route_from(entry);
        (self.has_turn(id, route.sections.clone())
            && self.is_way_available(id, route.sections.clone(), entry + 1))
        .then_some(route)
    }

    /// Exclusive up to the first signal of any kind but shunting, from `first_signal` on.
    fn is_way_available(&self, id: TrainId, sections: Range<usize>, first_signal: usize) -> bool {
        let train = &self.trains[&id];
        let first_block_end = train.signals[first_signal..]
            .iter()
            .find(|signal| signal.kind != SignalKind::Shunting)
            .map_or(f64::INFINITY, |signal| signal.distance);
        sections.into_iter().all(|index| {
            let is_first_block = train.sections[index].start_distance < first_block_end;
            self.is_available(id, index, is_first_block)
        })
    }

    /// Once its way to the first protected signal is free, for the rest of its trip.
    fn give_permission_to_depart(&mut self, id: TrainId) {
        let train = &self.trains[&id];
        // Without a trip further than where it stands, it would hold the way for nothing.
        let has_way_to_go = train
            .path
            .destination
            .is_none_or(|end_distance| end_distance > train.front_distance + 1.0);
        if self.is_by_hand || train.may_depart || !train.has_driver || !has_way_to_go {
            return;
        }
        let way = train.front_section + 1..train.first_section_after_protected_signal();
        let may_depart =
            self.has_turn(id, way.clone()) && self.is_way_available(id, way, train.next_signal);
        if let Some(train) = self.trains.get_mut(&id) {
            train.may_depart = may_depart;
        }
    }

    /// Whether a section of the path of a train is not held for another way. Past the first block of
    /// a route, trains may follow one another.
    fn is_available(&self, id: TrainId, index: usize, is_exclusive: bool) -> bool {
        let train = &self.trains[&id];
        let wanted = &train.sections[index];
        self.trains.iter().all(|(&holder_id, holder)| {
            train.path.joins == Some(holder_id)
                || holder.held_sections().all(|held_index| {
                    let held = &holder.sections[held_index];
                    held.section != wanted.section
                        || (holder_id == id && held.branch == wanted.branch)
                        || (!is_exclusive
                            && held.is_forward == wanted.is_forward
                            && held.branch == wanted.branch)
                })
        })
    }

    /// Up to the first protected signal, no route sets the way of a train. A switch already under it
    /// follows its path at once, like one forced by the wheels.
    fn set_switches_without_route(&mut self, id: TrainId) {
        let train = &self.trains[&id];
        let commands: Vec<(Branch, bool)> = train
            .sections_without_route()
            .filter_map(|index| {
                let branch = train.sections[index].branch?;
                let is_immediate = train.is_new || index <= train.front_section;
                self.is_available(id, index, true)
                    .then_some((branch, is_immediate))
            })
            .collect();
        for (branch, is_immediate) in commands {
            self.command_switch(branch, is_immediate);
        }
    }

    fn command_switch(&mut self, (switch, position): Branch, is_immediate: bool) {
        let state = &mut self.switches[switch];
        if state.position != position {
            self.switch_changes += 1;
            state.position = position;
            state.moved_share = 1.0 - state.moved_share;
        }
        if is_immediate {
            state.moved_share = 1.0;
        }
    }

    fn lock_routes(&mut self, events: &mut Vec<Event>) {
        for (&id, train) in &mut self.trains {
            let FollowedTrain {
                sections,
                signals,
                routes,
                ..
            } = train;
            for route in routes.iter_mut().filter(|route| !route.is_locked) {
                route.is_locked = sections[route.sections.clone()]
                    .iter()
                    .filter_map(|section| section.branch)
                    .all(|(switch, position)| {
                        let state = &self.switches[switch];
                        state.position == position && state.moved_share == 1.0
                    });
                if route.is_locked {
                    events.push(Event::RouteSet {
                        train: id,
                        signal: self.signals[signals[route.entry].signal].id,
                    });
                }
            }
        }
    }

    fn choose_aspects(&mut self, track: &Track, places: &TracksidePlaces<usize>) {
        let (section_states, is_route_locked, is_run_past) = self.train_states();
        let previous_run_past = std::mem::replace(&mut self.is_run_past, is_run_past);
        for (switch, section) in self.switches.iter_mut().zip(&section_states) {
            switch.is_locked = section.is_held.contains(&true) && switch.moved_share == 1.0;
        }
        self.update_ways(track, places, &previous_run_past);

        // shortcut: every block and aspect is read again from the kept ways, which is cheap. Follow
        // only the changed sections if this ever shows in a profile.
        let blocks = self.blocks_along(&self.ways, &section_states, &is_route_locked);
        if blocks != self.blocks {
            self.shown_aspects = self.aspects_of(&blocks);
            self.blocks = blocks;
        }
    }

    /// The state of the sections, the locked routes and the run past signals, as the trains make them.
    fn train_states(&self) -> (Vec<SectionState>, Vec<bool>, Vec<bool>) {
        let mut section_states = vec![SectionState::default(); self.sections.count];
        let mut is_route_locked = vec![false; self.signals.len()];
        let mut is_run_past = vec![false; self.signals.len()];
        for train in self.trains.values() {
            for index in train.held_sections() {
                let held = &train.sections[index];
                section_states[held.section].is_held[usize::from(!held.is_forward)] = true;
            }
            for occupied in &train.sections[train.rear_section..=train.front_section] {
                section_states[occupied.section].is_occupied = true;
            }
            for route in train.routes.iter().filter(|route| route.is_locked) {
                is_route_locked[train.signals[route.entry].signal] = true;
                for met in &train.signals[route.entry..route.end] {
                    if met.kind == SignalKind::Shunting {
                        is_route_locked[met.signal] = true;
                        is_run_past[met.signal] = !route.is_for_shunting;
                    }
                }
            }
        }
        // By hand, set once for good: no route ever changes it.
        if self.is_by_hand {
            is_run_past.clone_from(&self.is_run_past);
        }
        (section_states, is_route_locked, is_run_past)
    }

    fn switch_positions(&self) -> Vec<SwitchPosition> {
        self.switches.iter().map(|switch| switch.position).collect()
    }

    fn update_ways(
        &mut self,
        track: &Track,
        places: &TracksidePlaces<usize>,
        previous_run_past: &[bool],
    ) {
        let positions = self.switch_positions();
        if positions == self.way_positions && previous_run_past == self.is_run_past {
            return;
        }
        for signal in 0..self.ways.len() {
            let way = &self.ways[signal];
            let is_outdated = way
                .met_switches
                .iter()
                .any(|&switch| positions[switch] != self.way_positions[switch])
                || way
                    .met_signals
                    .iter()
                    .any(|&met| previous_run_past[met] != self.is_run_past[met]);
            if is_outdated {
                self.ways[signal] = self.block_way(track, places, signal);
            }
        }
        self.way_positions = positions;
    }

    fn all_ways(&self, track: &Track, places: &TracksidePlaces<usize>) -> Vec<BlockWay> {
        (0..self.signals.len())
            .map(|signal| self.block_way(track, places, signal))
            .collect()
    }

    fn blocks_along(
        &self,
        ways: &[BlockWay],
        section_states: &[SectionState],
        is_route_locked: &[bool],
    ) -> Vec<Block> {
        ways.iter()
            .enumerate()
            .map(|(signal, way)| {
                self.block_along(signal, way, section_states, is_route_locked[signal])
            })
            .collect()
    }

    fn aspects_of(&self, blocks: &[Block]) -> Vec<AspectIndex> {
        let mut aspects: Vec<Option<AspectIndex>> = vec![None; blocks.len()];
        for first_signal in 0..blocks.len() {
            // From the nearest signal to the farthest, then back: each aspect depends on the next one.
            let mut chain = Vec::new();
            let mut ahead = Some(first_signal);
            while let Some(signal) = ahead
                && aspects[signal].is_none()
                && !chain.contains(&signal)
            {
                chain.push(signal);
                ahead = blocks[signal].next_signal;
            }
            for signal in chain.into_iter().rev() {
                aspects[signal] = Some(self.choose_aspect(signal, blocks, &aspects));
            }
        }
        aspects.into_iter().flatten().collect()
    }

    /// Computes everything again, to check what was kept.
    #[cfg(test)]
    pub fn assert_matches_full_computation(&self, track: &Track, places: &TracksidePlaces<usize>) {
        let (section_states, is_route_locked, is_run_past) = self.train_states();
        assert_eq!(self.is_run_past, is_run_past);
        let ways = self.all_ways(track, places);
        let blocks = self.blocks_along(&ways, &section_states, &is_route_locked);
        assert_eq!(self.blocks, blocks);
        assert_eq!(self.shown_aspects, self.aspects_of(&blocks));
    }

    /// The one of a signal, for the switches as they stand. Trains run past the shunting signals.
    pub fn signal_block(
        &self,
        track: &Track,
        places: &TracksidePlaces<usize>,
        signal: usize,
    ) -> SignalBlock {
        let way = self.way_after(track, places, signal, |next| {
            self.signals[next].kind == SignalKind::Shunting
        });
        let mut switches: Vec<NodeId> = self
            .sections_along(&way)
            .filter_map(|(met, _)| Some(self.sections.switches[met.branch?.0].node))
            .collect();
        switches.dedup();
        SignalBlock {
            stretches: way
                .stretches
                .iter()
                .map(|&(DirectedSegment { segment, direction }, start, end)| {
                    let length = track
                        .segment(segment)
                        .map_or(0.0, |segment| segment.length());
                    let (start_distance, end_distance) = match direction {
                        Direction::Forward => (start, end),
                        Direction::Backward => (length - end, length - start),
                    };
                    BlockStretch {
                        segment,
                        start_distance,
                        end_distance,
                    }
                })
                .collect(),
            switches,
            end_signal: way.next_signal.map(|next| self.signals[next].id),
        }
    }

    pub fn is_run_past(&self, signal: usize) -> bool {
        self.is_run_past[signal]
    }

    fn way_after(
        &self,
        track: &Track,
        places: &TracksidePlaces<usize>,
        signal: usize,
        is_skipped: impl Fn(usize) -> bool,
    ) -> Way {
        let settings = &self.signals[signal];
        let mut way = Way {
            stretches: Vec::new(),
            next_signal: None,
            is_cut: false,
            is_open: false,
            met_switches: Vec::new(),
            met_signals: Vec::new(),
        };
        let mut directed_segment = settings.directed_segment;
        let mut start_distance = settings.distance;
        let mut is_first_segment = true;
        // Going round a loop would never end.
        for _ in 0..=track.segments().count() {
            let length = track
                .segment(directed_segment.segment)
                .map_or(0.0, |segment| segment.length());
            let next_signal = places
                .along(directed_segment)
                .iter()
                .find(|&&(distance, next)| {
                    let is_ahead = distance > start_distance || !is_first_segment;
                    if is_ahead {
                        way.met_signals.push(next);
                    }
                    is_ahead && !is_skipped(next)
                });
            let end_distance = next_signal.map_or(length, |&(distance, _)| distance);
            if end_distance > start_distance {
                way.stretches
                    .push((directed_segment, start_distance, end_distance));
            }
            if let Some(&(_, next_signal)) = next_signal {
                way.next_signal = Some(next_signal);
                break;
            }
            let exit = directed_segment.exit();
            let met_switch = Cell::new(None);
            let position_of = |switch: usize| {
                met_switch.set(Some(switch));
                self.switches[switch].position
            };
            let next_segment = if self.is_by_hand {
                self.sections
                    .next_segment_trailing(track, exit, position_of)
            } else {
                self.sections.next_segment(track, exit, position_of)
            };
            way.met_switches.extend(met_switch.get());
            let Some(next_segment) = next_segment else {
                way.is_cut = !track.connected_ends(exit).is_empty();
                way.is_open = track.is_open(exit);
                break;
            };
            directed_segment = next_segment;
            start_distance = 0.0;
            is_first_segment = false;
        }
        way
    }

    /// In the order they are met, with their part of the way in metres.
    fn sections_along(&self, way: &Way) -> impl Iterator<Item = (MetSection, f64)> {
        way.stretches
            .iter()
            .flat_map(move |&(directed_segment, start_distance, end_distance)| {
                self.sections
                    .along(directed_segment)
                    .map(move |met| {
                        let start = met.start_distance.max(start_distance);
                        (met, met.end_distance.min(end_distance) - start)
                    })
                    .filter(|&(_, metres)| metres > 0.0)
            })
    }

    fn block_way(&self, track: &Track, places: &TracksidePlaces<usize>, signal: usize) -> BlockWay {
        let way = self.way_after(track, places, signal, |next| self.is_run_past[next]);
        let mut sections = Vec::new();
        let mut length = 0.0;
        let mut diverging_speed: Option<f64> = None;
        for (met, metres) in self.sections_along(&way) {
            sections.push((met.section, met.is_forward));
            length += metres;
            if let Some((switch, SwitchPosition::Diverging)) = met.branch {
                let speed = self.sections.switches[switch].diverging_speed;
                diverging_speed = [diverging_speed, speed]
                    .into_iter()
                    .flatten()
                    .min_by(f64::total_cmp);
            }
        }
        if way.next_signal.is_none() {
            length = f64::INFINITY;
        }
        BlockWay {
            sections,
            length,
            stopping_distance: self.stopping_distance(track, &way),
            diverging_speed,
            next_signal: way.next_signal,
            is_cut: way.is_cut,
            is_open: way.is_open,
            met_switches: way.met_switches,
            met_signals: way.met_signals,
        }
    }

    fn block_along(
        &self,
        signal: usize,
        way: &BlockWay,
        section_states: &[SectionState],
        is_route_locked: bool,
    ) -> Block {
        let mut block = Block {
            is_route_set: is_route_locked,
            is_occupied: false,
            length: way.length,
            stopping_distance: way.stopping_distance,
            diverging_speed: way.diverging_speed,
            next_signal: way.next_signal,
            track_ends: self.is_by_hand && way.next_signal.is_none() && !way.is_cut && !way.is_open,
        };
        let mut is_held_for_it = false;
        let mut is_held_against_it = false;
        for &(section, is_forward) in &way.sections {
            let state = &section_states[section];
            block.is_occupied |= state.is_occupied;
            is_held_for_it |= state.is_held[usize::from(!is_forward)];
            is_held_against_it |= state.is_held[usize::from(is_forward)];
        }
        let settings = &self.signals[signal];
        if self.is_by_hand {
            // There is no train to protect it from, in either direction.
            block.is_route_set = true;
        } else if settings.kind == SignalKind::Block {
            block.is_route_set = !is_held_against_it
                && !way.is_cut
                && (is_held_for_it || settings.is_usual_direction);
        }
        block
    }

    /// A lower limit soon after a signal already slows the trains down before it.
    fn stopping_distance(&self, track: &Track, way: &Way) -> f64 {
        let deceleration = self.rules.warning_deceleration;
        let mut shortest = f64::INFINITY;
        let mut travelled = 0.0;
        for &(DirectedSegment { segment, direction }, start_distance, end_distance) in
            &way.stretches
        {
            let length = track
                .segment(segment)
                .map_or(0.0, |segment| segment.length());
            for limit in track
                .speed_limits()
                .iter()
                .filter(|limit| limit.segment == segment)
            {
                let (limit_start, limit_end) = match direction {
                    Direction::Forward => (limit.start_distance, limit.end_distance),
                    Direction::Backward => {
                        (length - limit.end_distance, length - limit.start_distance)
                    }
                };
                if limit_end > start_distance && limit_start < end_distance {
                    let distance = travelled + (limit_start - start_distance).max(0.0);
                    let speed = limit.kilometres_per_hour / 3.6;
                    shortest = shortest.min(distance + speed.powi(2) / (2.0 * deceleration));
                }
            }
            travelled += end_distance - start_distance;
        }
        // Without any limit, nothing says how fast trains run.
        if shortest.is_finite() { shortest } else { 0.0 }
    }

    fn choose_aspect(
        &self,
        signal: usize,
        blocks: &[Block],
        aspects: &[Option<AspectIndex>],
    ) -> AspectIndex {
        let next_signal = blocks[signal].next_signal;
        let next_aspect = next_signal
            .and_then(|next| aspects[next])
            .map(|aspect| self.rules.aspects[aspect.0].name.as_str());
        let is_next_short =
            next_signal.is_some_and(|next| blocks[next].length < blocks[next].stopping_distance);
        self.rules
            .rules
            .iter()
            .find(|rule| {
                does_rule_fit(
                    rule,
                    &self.signals[signal],
                    &blocks[signal],
                    next_aspect,
                    is_next_short,
                )
            })
            .and_then(|rule| self.rules.aspect_index(&rule.aspect))
            // Never happens with rules that were validated.
            .unwrap_or(AspectIndex(0))
    }
}

/// The shunting signals on main tracks: they say nothing to the trains there.
fn run_past_by_hand(track: &Track) -> Vec<bool> {
    track
        .signals()
        .iter()
        .map(|signal| {
            signal.kind == SignalKind::Shunting
                && track
                    .speed_limits()
                    .iter()
                    .filter(|limit| {
                        limit.segment == signal.segment
                            && limit.start_distance <= signal.distance
                            && signal.distance <= limit.end_distance
                    })
                    .map(|limit| limit.kilometres_per_hour)
                    .min_by(f64::total_cmp)
                    .is_some_and(|limit| limit > MAIN_TRACK_SPEED)
        })
        .collect()
}

/// The side a signal stands on tells it. A signal above the track looks at the nearest ones, ahead then
/// behind, that stand beside it.
fn is_usual_direction(
    track: &Track,
    sections: &Sections,
    usual_side: Side,
    signal: &Signal,
) -> bool {
    let is_on_usual_side = |signal: &Signal| match signal.mount {
        SignalMount::Left => Some(usual_side == Side::Left),
        SignalMount::Right => Some(usual_side == Side::Right),
        SignalMount::Above => None,
    };
    if let Some(is_usual) = is_on_usual_side(signal) {
        return is_usual;
    }
    let own_direction = Direction::from(signal.direction);
    for (direction, is_ahead) in [(own_direction, true), (own_direction.opposite(), false)] {
        let mut way = DirectedSegment {
            segment: signal.segment,
            direction,
        };
        for _ in 0..=track.segments().count() {
            let neighbour = track
                .signals()
                .iter()
                .filter(|other| other.segment == way.segment)
                .find_map(|other| {
                    Some((Direction::from(other.direction), is_on_usual_side(other)?))
                });
            if let Some((other_direction, is_usual)) = neighbour {
                let is_same_way = (other_direction == way.direction) == is_ahead;
                return is_same_way == is_usual;
            }
            let next = sections.next_segment(track, way.exit(), |_| SwitchPosition::Through);
            let Some(next) = next else {
                break;
            };
            way = next;
        }
    }
    true
}

fn does_rule_fit(
    rule: &Rule,
    signal: &SignalSettings,
    block: &Block,
    next_aspect: Option<&str>,
    is_next_short: bool,
) -> bool {
    (rule.kinds.is_empty() || rule.kinds.contains(&signal.kind))
        && rule
            .route
            .is_none_or(|route| (route == RouteCondition::Set) == block.is_route_set)
        && rule
            .block
            .is_none_or(|state| (state == BlockCondition::Occupied) == block.is_occupied)
        && (rule.next.is_empty()
            || next_aspect.is_some_and(|next| rule.next.iter().any(|name| name == next)))
        && (!rule.next_is_short || is_next_short)
        && (!rule.track_ends || block.track_ends)
        && rule.diverging_speed.is_none_or(|highest| {
            block
                .diverging_speed
                .is_some_and(|speed| speed <= f64::from(highest))
        })
        && (rule.shows_reduced_speed.is_none()
            || rule.shows_reduced_speed == signal.shows_reduced_speed)
}
