//! Signals, block sections, routes and switches. See docs/SIGNALS.md.

mod places;

use std::collections::HashMap;

use crate::format::signalling::{Aspect, AspectIndex, SignallingFile};
use crate::format::track::{NodeId, SignId, SignalId};
use crate::track::{Path, Track};
use crate::train::{Train, TrainId};
use crate::world::Event;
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

pub struct Signalling {
    aspects: Vec<Aspect>,
    signal_ids: Vec<SignalId>,
    signal_indices: HashMap<SignalId, usize>,
    /// One per signal, in the order of the file. Empty without rules.
    shown_aspects: Vec<AspectIndex>,
    /// Indices of signals.
    signals: TracksidePlaces<usize>,
    signs: TracksidePlaces<SignId>,
}

impl Signalling {
    pub fn new(track: &Track, rules: Option<SignallingFile>) -> Self {
        let signal_ids: Vec<SignalId> = track.signals().iter().map(|signal| signal.id).collect();
        Self {
            shown_aspects: rules
                .iter()
                .flat_map(|_| signal_ids.iter().map(|_| AspectIndex(0)))
                .collect(),
            aspects: rules.map_or_else(Vec::new, |rules| rules.aspects),
            signal_indices: signal_ids
                .iter()
                .enumerate()
                .map(|(index, &id)| (id, index))
                .collect(),
            signal_ids,
            signals: TracksidePlaces::new(
                track,
                track.signals().iter().enumerate().map(|(index, signal)| {
                    (index, signal.segment, signal.distance, signal.direction)
                }),
            ),
            signs: TracksidePlaces::new(
                track,
                track
                    .signs()
                    .iter()
                    .map(|sign| (sign.id, sign.segment, sign.distance, sign.direction)),
            ),
        }
    }

    /// An unlit one for a signal that does not exist, or without rules.
    pub fn aspect(&self, signal: SignalId) -> &Aspect {
        self.signal_indices
            .get(&signal)
            .and_then(|&index| self.shown_aspects.get(index))
            .map_or(&UNLIT, |&aspect| self.aspect_at(aspect))
    }

    /// Of an event.
    pub fn aspect_at(&self, aspect: AspectIndex) -> &Aspect {
        self.aspects.get(aspect.0).unwrap_or(&UNLIT)
    }

    /// The first one that faces a train past this distance along its path, and the metres left.
    pub fn next_signal(&self, path: &Path, front_distance: f64) -> Option<(SignalId, f64)> {
        self.signals
            .between(path, front_distance, path.length())
            .next()
            .map(|(index, distance)| (self.signal_ids[index], distance - front_distance))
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
        if !self.shown_aspects.is_empty() {
            let passed = self
                .signals
                .between(&train.path, from_distance, to_distance);
            events.extend(passed.map(|(index, _)| Event::SignalPassed {
                train: id,
                signal: self.signal_ids[index],
                aspect: self.shown_aspects[index],
            }));
        }
        if !self.signs.is_empty() {
            let passed = self.signs.between(&train.path, from_distance, to_distance);
            events.extend(passed.map(|(sign, _)| Event::SignPassed { train: id, sign }));
        }
    }

    /// Missing when nothing drives the switches: no rules, or no signals.
    pub fn switch_position(&self, _node: NodeId) -> Option<SwitchState> {
        None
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
