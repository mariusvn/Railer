//! Signals, block sections, routes and switches. See docs/SIGNALS.md.

mod followed_train;
mod interlocking;
mod places;
mod sections;

use std::collections::{BTreeMap, HashMap};

use crate::format::signalling::{Aspect, AspectIndex, SignallingFile};
use crate::format::track::{NodeId, SignId, SignalId};
use crate::track::{Path, Track};
use crate::train::{Train, TrainId};
use crate::world::Event;
use interlocking::Interlocking;
use places::TracksidePlaces;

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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SwitchPosition {
    Through,
    Diverging,
}

#[derive(Clone, Copy, Debug, PartialEq)]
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

pub struct Signalling {
    signal_ids: Vec<SignalId>,
    signal_indices: HashMap<SignalId, usize>,
    /// Indices of signals, in the order of the track file.
    signals: TracksidePlaces<usize>,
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
            signals,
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

    /// The first one that faces a train past this distance along its path, and the metres left.
    pub fn next_signal(&self, path: &Path, front_distance: f64) -> Option<(SignalId, f64)> {
        self.signals
            .between(path, front_distance, path.length())
            .next()
            .map(|(index, distance)| (self.signal_ids[index], distance - front_distance))
    }

    /// Missing when nothing drives the switches: no rules, or no signals.
    pub fn switch_position(&self, node: NodeId) -> Option<SwitchState> {
        self.interlocking.as_ref()?.switch(node)
    }

    /// Those set, or being set, ahead of the trains.
    pub fn routes(&self) -> impl Iterator<Item = RouteState> {
        self.interlocking.iter().flat_map(Interlocking::routes)
    }

    pub(crate) fn step(
        &mut self,
        track: &Track,
        trains: &BTreeMap<TrainId, Train>,
        events: &mut Vec<Event>,
    ) {
        if let Some(interlocking) = &mut self.interlocking {
            interlocking.step(track, &self.signals, trains, events);
        }
    }

    /// Signals and signs that the front axle has just passed, going forward. Those facing the other way
    /// say nothing to a train that is pushed back.
    pub(crate) fn report_passed(&self, id: TrainId, train: &Train, events: &mut Vec<Event>) {
        let leading_vehicle = &train.vehicles[0];
        let overhang = front_overhang(train);
        let from_distance = leading_vehicle.previous_front_distance - overhang;
        let to_distance = leading_vehicle.front_distance - overhang;
        if to_distance <= from_distance {
            return;
        }
        if let Some(interlocking) = &self.interlocking {
            let passed = self
                .signals
                .between(&train.path, from_distance, to_distance);
            events.extend(passed.map(|(index, _)| Event::SignalPassed {
                train: id,
                signal: self.signal_ids[index],
                aspect: interlocking.shown_aspects[index],
            }));
        }
        if !self.signs.is_empty() {
            let passed = self.signs.between(&train.path, from_distance, to_distance);
            events.extend(passed.map(|(sign, _)| Event::SignPassed { train: id, sign }));
        }
    }
}

/// Between the buffers and the first axle.
fn front_overhang(train: &Train) -> f64 {
    train.vehicles[0]
        .shape
        .axle_distances()
        .next()
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests;
