//! Signals, block sections, routes and switches. See docs/SIGNALS.md.

pub mod dispatcher;
mod followed_train;
mod interlocking;
mod places;
mod sections;

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use anyhow::{Context, bail};
use serde::{Deserialize, Serialize};

use crate::format::signalling::{Aspect, AspectIndex, SignallingFile};
use crate::format::track::{NodeId, SegmentId, SignId, SignalId, SignalKind};
use crate::track::{Path, Track};
use crate::train::{Train, TrainId};
use crate::world::Event;
pub(crate) use dispatcher::SavedDispatcher;
use dispatcher::{Dispatcher, TrainPosition};
use followed_train::FollowedTrain;
use interlocking::Interlocking;
pub(crate) use interlocking::SavedInterlocking;
use places::TracksidePlaces;
use sections::Sections;

/// Of a signal without rules.
static UNLIT: Aspect = Aspect {
    name: String::new(),
    lamps: Vec::new(),
    stop: None,
    speed: None,
    speed_at_next: None,
    next_may_be_closed: false,
    is_repeated: false,
};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum SwitchPosition {
    Through,
    Diverging,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SwitchState {
    /// Where it stands, or where it is going.
    pub position: SwitchPosition,
    /// From 0, still in the other position, to 1, in place.
    pub moved_share: f64,
    /// Kept in place for a train.
    pub is_locked: bool,
}

impl SwitchState {
    /// From 0, set for the through branch, to 1, set for the diverging one.
    pub fn diverging_share(&self) -> f64 {
        match self.position {
            SwitchPosition::Through => 1.0 - self.moved_share,
            SwitchPosition::Diverging => self.moved_share,
        }
    }
}

/// The way of a train from a protected signal to the next one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RouteState {
    pub train: TrainId,
    pub entry: SignalId,
    /// Missing when no signal ends it before the end of the path.
    pub exit: Option<SignalId>,
    /// False while its switches move. The entry signal opens afterwards.
    pub is_locked: bool,
}

/// What a signal protects: from it to the next one that trains obey, by the switches as they stand.
/// They all are set for their through branch before any train runs.
#[derive(Clone, Debug, PartialEq)]
pub struct SignalBlock {
    /// In the order they are met.
    pub stretches: Vec<BlockStretch>,
    /// Those that the block goes through.
    pub switches: Vec<NodeId>,
    /// Missing at the end of the track, or at a switch set for its other branch.
    pub end_signal: Option<SignalId>,
}

/// Distances from the start of the segment, whatever the direction of the signal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockStretch {
    pub segment: SegmentId,
    pub start_distance: f64,
    pub end_distance: f64,
}

/// The order of the trains at one time, with what never changes on the line.
pub(crate) struct DispatchSnapshot {
    sections: Arc<Sections>,
    signals: Arc<TracksidePlaces<usize>>,
    kinds: Arc<[SignalKind]>,
    pub dispatcher: Dispatcher,
}

impl DispatchSnapshot {
    pub fn way_along(&self, path: Path) -> FollowedTrain {
        FollowedTrain::from_path(path, &self.sections, &self.signals, |signal| {
            self.kinds[signal]
        })
    }
}

pub struct Signalling {
    signal_ids: Vec<SignalId>,
    signal_indices: HashMap<SignalId, usize>,
    /// Indices of signals, in the order of the track file.
    signals: Arc<TracksidePlaces<usize>>,
    signs: TracksidePlaces<SignId>,
    /// Missing without rules or without signals: nothing is lit and no switch moves.
    interlocking: Option<Interlocking>,
}

impl Signalling {
    pub fn new(track: &Track, rules: Option<SignallingFile>) -> Self {
        let signal_ids: Vec<SignalId> = track.signals().iter().map(|signal| signal.id).collect();
        let signals =
            TracksidePlaces::new(
                track,
                track.signals().iter().enumerate().map(|(index, signal)| {
                    (index, signal.segment, signal.distance, signal.direction)
                }),
            );
        let signs = track
            .signs()
            .iter()
            .map(|sign| (sign.id, sign.segment, sign.distance, sign.direction));
        Self {
            signal_indices: signal_ids
                .iter()
                .enumerate()
                .map(|(index, &id)| (id, index))
                .collect(),
            interlocking: rules
                .filter(|_| !signal_ids.is_empty())
                .map(|rules| Interlocking::new(track, &signals, rules)),
            signal_ids,
            signals: Arc::new(signals),
            signs: TracksidePlaces::new(track, signs),
        }
    }

    /// What a signal shows now: an unlit aspect without rules, or when it does not exist.
    pub fn aspect(&self, signal: SignalId) -> &Aspect {
        self.signal_indices
            .get(&signal)
            .zip(self.interlocking.as_ref())
            .map_or(&UNLIT, |(&index, interlocking)| {
                self.aspect_at(interlocking.shown_aspects[index])
            })
    }

    /// Of an event.
    pub fn aspect_at(&self, aspect: AspectIndex) -> &Aspect {
        self.interlocking
            .as_ref()
            .and_then(|interlocking| interlocking.rules.aspects.get(aspect.0))
            .unwrap_or(&UNLIT)
    }

    /// The first one that a train obeys past this distance along its path, and the metres left.
    pub fn next_signal(&self, path: &Path, front_distance: f64) -> Option<(SignalId, f64)> {
        self.signals
            .between(path, front_distance, path.length())
            .find(|&(index, _)| self.is_obeyed(index))
            .map(|(index, distance)| (self.signal_ids[index], distance - front_distance))
    }

    /// Missing when nothing drives the switches: no rules, or no signals.
    pub fn switch_position(&self, node: NodeId) -> Option<SwitchState> {
        self.interlocking.as_ref()?.switch(node)
    }

    /// For good. On the track these signals were made from.
    pub(crate) fn set_by_hand(&mut self, track: &Track) {
        if let Some(interlocking) = &mut self.interlocking {
            interlocking.set_by_hand(track, &self.signals);
        }
    }

    pub fn is_by_hand(&self) -> bool {
        self.interlocking
            .as_ref()
            .is_some_and(Interlocking::is_by_hand)
    }

    /// Which switches exist, for the map.
    pub fn switches(&self) -> impl Iterator<Item = (NodeId, SwitchState)> + '_ {
        self.interlocking.iter().flat_map(Interlocking::switches)
    }

    pub(crate) fn switch_changes(&self) -> u64 {
        self.interlocking
            .as_ref()
            .map_or(0, Interlocking::switch_changes)
    }

    pub(crate) fn throw_switch(&mut self, node: NodeId) -> Option<SwitchPosition> {
        self.interlocking.as_mut()?.throw_switch(node)
    }

    pub(crate) fn is_on_switch(
        &self,
        node: NodeId,
        path: &Path,
        rear_distance: f64,
        front_distance: f64,
    ) -> bool {
        self.interlocking.as_ref().is_some_and(|interlocking| {
            interlocking.is_on_switch(node, path, rear_distance, front_distance)
        })
    }

    /// On the track these signals were made from. Missing without rules, or for an unknown signal.
    pub fn block(&self, track: &Track, signal: SignalId) -> Option<SignalBlock> {
        let index = *self.signal_indices.get(&signal)?;
        let interlocking = self.interlocking.as_ref()?;
        Some(interlocking.signal_block(track, &self.signals, index))
    }

    /// Shunting signals open for a train that runs past them, but say nothing to its driver.
    fn is_obeyed(&self, signal: usize) -> bool {
        self.interlocking
            .as_ref()
            .is_none_or(|interlocking| !interlocking.is_run_past(signal))
    }

    /// Those set, or being set, ahead of the trains.
    pub fn routes(&self) -> impl Iterator<Item = RouteState> {
        self.interlocking.iter().flat_map(Interlocking::routes)
    }

    /// False after a new trip, while another train holds its way to the first protected signal.
    pub fn may_depart(&self, id: TrainId) -> bool {
        self.interlocking
            .as_ref()
            .is_none_or(|interlocking| interlocking.may_depart(id))
    }

    /// Whether trains wait for their turn, rather than take their ways as these get free.
    pub fn is_dispatching(&self) -> bool {
        self.dispatcher().is_some()
    }

    /// Without signals there is nothing to dispatch.
    pub(crate) fn start_dispatching(&mut self, clock_seconds: f64) {
        if let Some(interlocking) = &mut self.interlocking {
            interlocking.start_dispatching(clock_seconds);
        }
    }

    pub(crate) fn dispatcher(&self) -> Option<&Dispatcher> {
        self.interlocking.as_ref()?.dispatcher()
    }

    pub(crate) fn change_order(&mut self) -> Option<&mut Dispatcher> {
        self.interlocking.as_mut()?.change_order()
    }

    /// What the planning needs, as it is now. Missing without signals or without a dispatcher.
    pub(crate) fn snapshot(&self) -> Option<DispatchSnapshot> {
        let interlocking = self.interlocking.as_ref()?;
        Some(DispatchSnapshot {
            sections: Arc::clone(interlocking.sections()),
            signals: Arc::clone(&self.signals),
            kinds: Arc::clone(interlocking.kinds()),
            dispatcher: interlocking.dispatcher()?.clone(),
        })
    }

    pub(crate) fn save(&self) -> Option<SavedInterlocking> {
        self.interlocking.as_ref().map(Interlocking::save)
    }

    /// On signals just made from the same track and rules.
    pub(crate) fn restore(
        &mut self,
        track: &Track,
        saved: Option<SavedInterlocking>,
    ) -> anyhow::Result<()> {
        match (&mut self.interlocking, saved) {
            (Some(interlocking), Some(saved)) => interlocking.restore(track, &self.signals, saved),
            (None, None) => Ok(()),
            _ => bail!("the save and this route do not agree on having signals"),
        }
    }

    /// A snapshot as it was saved, with the order of the trains of then.
    pub(crate) fn restore_snapshot(
        &self,
        saved: SavedDispatcher,
    ) -> anyhow::Result<DispatchSnapshot> {
        let interlocking = self
            .interlocking
            .as_ref()
            .context("a saved search for a line without signals")?;
        Ok(DispatchSnapshot {
            sections: Arc::clone(interlocking.sections()),
            signals: Arc::clone(&self.signals),
            kinds: Arc::clone(interlocking.kinds()),
            dispatcher: interlocking.restore_dispatcher(&self.signals, saved)?,
        })
    }

    /// See `Interlocking::positions`.
    pub(crate) fn positions(
        &self,
        trains: &BTreeMap<TrainId, Train>,
    ) -> BTreeMap<TrainId, (TrainPosition, usize)> {
        self.interlocking
            .as_ref()
            .map(|interlocking| interlocking.positions(trains))
            .unwrap_or_default()
    }

    /// The train that keeps this one from its next route, and where along its path.
    pub fn waits_for(&self, id: TrainId) -> Option<(TrainId, f64)> {
        self.interlocking.as_ref()?.waits_for(id)
    }

    pub(crate) fn step(
        &mut self,
        track: &Track,
        trains: &BTreeMap<TrainId, Train>,
        clock_seconds: f64,
        events: &mut Vec<Event>,
    ) {
        if let Some(interlocking) = &mut self.interlocking {
            interlocking.step(track, &self.signals, trains, clock_seconds, events);
        }
    }

    /// Signals and signs that the front axle has just passed, going forward. Those facing the other way
    /// say nothing to a train that is pushed back.
    pub(crate) fn report_passed(&self, id: TrainId, train: &Train, events: &mut Vec<Event>) {
        let overhang = train.front_overhang();
        let from_distance = train.previous_front_distance() - overhang;
        let to_distance = train.front_distance() - overhang;
        if to_distance <= from_distance {
            return;
        }
        if let Some(interlocking) = &self.interlocking {
            let passed = self
                .signals
                .between(train.travel_path(), from_distance, to_distance)
                .filter(|&(index, _)| self.is_obeyed(index));
            events.extend(passed.map(|(index, _)| Event::SignalPassed {
                train: id,
                signal: self.signal_ids[index],
                aspect: interlocking.shown_aspects[index],
            }));
        }
        if !self.signs.is_empty() {
            let passed = self
                .signs
                .between(train.travel_path(), from_distance, to_distance);
            events.extend(passed.map(|(sign, _)| Event::SignPassed { train: id, sign }));
        }
    }
}

#[cfg(test)]
mod tests;
