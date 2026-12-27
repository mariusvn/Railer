//! Asks for the routes of the trains, moves and locks the switches, and chooses the aspects.

use std::collections::BTreeMap;

use super::followed_train::{FollowedTrain, Route};
use super::places::TracksidePlaces;
use super::sections::{Branch, Sections};
use super::{RouteState, SwitchPosition, SwitchState};
use crate::format::signalling::{
    AspectIndex, BlockCondition, RouteCondition, Rule, SignallingFile,
};
use crate::format::track::{NodeId, Side, SignalId, SignalKind, SignalMount, TravelDirection};
use crate::track::{DirectedSegment, Direction, Track};
use crate::train::{Train, TrainId};
use crate::world::{Event, STEP_SECONDS};

pub struct Interlocking {
    pub rules: SignallingFile,
    /// One per signal, in the order of the track file.
    pub shown_aspects: Vec<AspectIndex>,
    /// In the same order.
    signals: Vec<SignalSettings>,
    sections: Sections,
    /// In the order of `Sections::switches`.
    switches: Vec<SwitchState>,
    trains: BTreeMap<TrainId, FollowedTrain>,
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
    /// To stop from the speed of the line there.
    stopping_distance: f64,
}

#[derive(Clone, Copy, Default)]
struct SectionState {
    is_occupied: bool,
    /// By trains that go forward, then by those that go backward.
    is_held: [bool; 2],
}

/// From a signal to the next one, by the switches as they stand.
struct Block {
    is_route_set: bool,
    is_occupied: bool,
    length: f64,
    /// Kilometres per hour, the lowest of the switches it takes by their diverging branch.
    diverging_speed: Option<f64>,
    next_signal: Option<usize>,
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
                let distance_on_segment = signal.distance.min(length);
                let (direction, distance) = match signal.direction {
                    TravelDirection::Forward => (Direction::Forward, distance_on_segment),
                    TravelDirection::Backward => {
                        (Direction::Backward, length - distance_on_segment)
                    }
                };
                let line_speed = track
                    .speed_limits()
                    .iter()
                    .filter(|limit| {
                        limit.segment == signal.segment
                            && (limit.start_distance..=limit.end_distance)
                                .contains(&distance_on_segment)
                    })
                    .map(|limit| limit.kilometres_per_hour / 3.6)
                    .min_by(f64::total_cmp)
                    .unwrap_or(0.0);
                SignalSettings {
                    id: signal.id,
                    kind: signal.kind,
                    shows_reduced_speed: signal.shows_reduced_speed,
                    is_usual_direction: !matches!(
                        (rules.usual_side, signal.mount),
                        (Side::Left, SignalMount::Right) | (Side::Right, SignalMount::Left)
                    ),
                    directed_segment: DirectedSegment {
                        segment: signal.segment,
                        direction,
                    },
                    distance,
                    stopping_distance: line_speed.powi(2) / (2.0 * rules.warning_deceleration),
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
            sections,
            trains: BTreeMap::new(),
        };
        interlocking.choose_aspects(track, places);
        interlocking
    }

    pub fn step(
        &mut self,
        track: &Track,
        places: &TracksidePlaces<usize>,
        trains: &BTreeMap<TrainId, Train>,
        events: &mut Vec<Event>,
    ) {
        let have_trains_moved = self.follow_trains(places, trains);
        let have_switches_moved = self.move_switches(events);
        if have_trains_moved || have_switches_moved {
            self.request_routes();
            self.lock_routes(events);
            self.choose_aspects(track, places);
        }
    }

    pub fn switch(&self, node: NodeId) -> Option<SwitchState> {
        let index = self
            .sections
            .switches
            .iter()
            .position(|switch| switch.node == node)?;
        Some(self.switches[index])
    }

    pub fn routes(&self) -> impl Iterator<Item = RouteState> {
        self.trains.iter().flat_map(move |(&id, train)| {
            let signal_id = move |index: usize| self.signals[train.signals[index].signal].id;
            train.routes.iter().map(move |route| RouteState {
                train: id,
                entry: signal_id(route.entry),
                exit: train.next_protected(route.entry + 1).map(signal_id),
                is_locked: route.is_locked,
            })
        })
    }

    /// Returns whether any train changed section, or met a new signal.
    fn follow_trains(
        &mut self,
        places: &TracksidePlaces<usize>,
        trains: &BTreeMap<TrainId, Train>,
    ) -> bool {
        let followed_count = self.trains.len();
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
                self.signals[signal].kind != SignalKind::Block
            });
            followed.advance(train);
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

    fn request_routes(&mut self) {
        let ids: Vec<TrainId> = self.trains.keys().copied().collect();
        for id in ids {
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
                    let place = train.routes.partition_point(|set| set.entry < route.entry);
                    train.routes.insert(place, route);
                }
            }
            if let Some(train) = self.trains.get_mut(&id) {
                train.is_new = false;
            }
        }
    }

    /// The nearest one that the train needs and does not have yet, if nothing prevents it.
    fn next_route(&self, id: TrainId) -> Option<Route> {
        let train = &self.trains[&id];
        let end = train
            .destination
            .map_or(train.horizon, |destination| destination.min(train.horizon));
        let entry = (train.next_signal..end).find(|&index| {
            train.signals[index].is_protected
                && train.routes.iter().all(|route| route.entry != index)
        })?;
        let first_block_end = train
            .signals
            .get(entry + 1)
            .map_or(f64::INFINITY, |signal| signal.distance);
        let sections = train.sections_after(entry);
        sections
            .clone()
            .all(|index| {
                let is_first_block = train.sections[index].start_distance < first_block_end;
                self.is_available(id, index, is_first_block)
            })
            .then_some(Route {
                entry,
                sections,
                is_locked: false,
            })
    }

    /// Whether a section of the path of a train is not held for another way. Past the first block of
    /// a route, trains may follow one another.
    fn is_available(&self, id: TrainId, index: usize, is_exclusive: bool) -> bool {
        let wanted = &self.trains[&id].sections[index];
        self.trains.iter().all(|(&holder_id, holder)| {
            holder.held_sections().all(|held_index| {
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
        let mut section_states = vec![SectionState::default(); self.sections.count];
        let mut is_route_locked = vec![false; self.signals.len()];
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
            }
        }
        for (switch, section) in self.switches.iter_mut().zip(&section_states) {
            switch.is_locked = section.is_held.contains(&true) && switch.moved_share == 1.0;
        }

        let blocks: Vec<Block> = (0..self.signals.len())
            .map(|signal| {
                self.block_after(
                    track,
                    places,
                    signal,
                    &section_states,
                    is_route_locked[signal],
                )
            })
            .collect();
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
                aspects[signal] = Some(self.choose_aspect(signal, &blocks, &aspects));
            }
        }
        self.shown_aspects = aspects.into_iter().flatten().collect();
    }

    fn block_after(
        &self,
        track: &Track,
        places: &TracksidePlaces<usize>,
        signal: usize,
        section_states: &[SectionState],
        is_route_locked: bool,
    ) -> Block {
        let settings = &self.signals[signal];
        let mut block = Block {
            is_route_set: is_route_locked,
            is_occupied: false,
            length: 0.0,
            diverging_speed: None,
            next_signal: None,
        };
        let mut is_held_for_it = false;
        let mut is_held_against_it = false;
        let mut is_switch_against_it = false;
        let mut directed_segment = settings.directed_segment;
        let mut start_distance = settings.distance;
        // Going round a loop would never end.
        for _ in 0..=track.segments().count() {
            let next_signal = places
                .along(directed_segment)
                .iter()
                .find(|&&(distance, _)| distance > start_distance);
            let end_distance = next_signal.map_or(f64::INFINITY, |&(distance, _)| distance);
            for met in self.sections.along(directed_segment) {
                if met.end_distance <= start_distance || met.start_distance >= end_distance {
                    continue;
                }
                let state = &section_states[met.section];
                block.is_occupied |= state.is_occupied;
                is_held_for_it |= state.is_held[usize::from(!met.is_forward)];
                is_held_against_it |= state.is_held[usize::from(met.is_forward)];
                block.length +=
                    met.end_distance.min(end_distance) - met.start_distance.max(start_distance);
                if let Some((switch, SwitchPosition::Diverging)) = met.branch {
                    let speed = self.sections.switches[switch].diverging_speed;
                    block.diverging_speed = [block.diverging_speed, speed]
                        .into_iter()
                        .flatten()
                        .min_by(f64::total_cmp);
                }
            }
            if let Some(&(_, next_signal)) = next_signal {
                block.next_signal = Some(next_signal);
                break;
            }
            let exit = directed_segment.exit();
            let next_segment = self
                .sections
                .next_segment(track, exit, |switch| self.switches[switch].position);
            let Some(next_segment) = next_segment else {
                is_switch_against_it = !track.connected_ends(exit).is_empty();
                break;
            };
            directed_segment = next_segment;
            start_distance = f64::NEG_INFINITY;
        }
        if block.next_signal.is_none() {
            block.length = f64::INFINITY;
        }
        if settings.kind == SignalKind::Block {
            block.is_route_set = !is_held_against_it
                && !is_switch_against_it
                && (is_held_for_it || settings.is_usual_direction);
        }
        block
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
        let is_next_short = next_signal
            .is_some_and(|next| blocks[next].length < self.signals[next].stopping_distance);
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
        && rule.diverging_speed.is_none_or(|highest| {
            block
                .diverging_speed
                .is_some_and(|speed| speed <= f64::from(highest))
        })
        && (rule.shows_reduced_speed.is_none()
            || rule.shows_reduced_speed == signal.shows_reduced_speed)
}
