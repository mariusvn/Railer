//! A train as the signals know it: the sections it stands on, and its way ahead.

use std::ops::Range;

use super::front_overhang;
use super::places::TracksidePlaces;
use super::sections::{MetSection, Sections};
use crate::format::track::SignalKind;
use crate::track::Path;
use crate::train::Train;

/// Routes are asked for this far ahead of a train, and for this many signals at least. A driver sees
/// two signals ahead, and each one depends on the next two.
const DISPATCH_DISTANCE: f64 = 5000.0;
const DISPATCH_SIGNAL_COUNT: usize = 4;

pub struct FollowedTrain {
    pub path: Path,
    /// Of its buffers, at the end of the last step.
    pub front_distance: f64,
    /// All those along the path.
    pub sections: Vec<MetSection>,
    /// All those that face the train along the path.
    pub signals: Vec<MetSignal>,
    /// In `signals`: from this one on, no route is asked.
    pub destination: Option<usize>,
    /// The sections under the train, in `sections`, from its rear buffers to its first axle.
    pub rear_section: usize,
    pub front_section: usize,
    /// In `signals`: the first one its first axle has not passed.
    pub next_signal: usize,
    /// In `signals`: the first one too far ahead to ask for its route.
    pub horizon: usize,
    /// Those still ahead of the first axle, the nearest first.
    pub routes: Vec<Route>,
    /// Until its first routes: it finds its switches already in place.
    pub is_new: bool,
}

#[derive(Clone, Copy)]
pub struct MetSignal {
    /// In the order of the track file.
    pub signal: usize,
    pub distance: f64,
    pub kind: SignalKind,
}

/// From a protected signal to the next protected stop, past the shunting signals in between.
pub struct Route {
    /// In `FollowedTrain::signals`. Once a train has passed it, the next shunting signal of the route.
    pub entry: usize,
    /// In the same list, its length when no signal ends the route.
    pub end: usize,
    /// It started from a shunting signal, so those it goes past concern its driver.
    pub is_for_shunting: bool,
    /// In `FollowedTrain::sections`.
    pub sections: Range<usize>,
    pub is_locked: bool,
}

impl MetSignal {
    /// Opens only for a route.
    pub fn is_protected(&self) -> bool {
        self.kind != SignalKind::Block
    }
}

impl FollowedTrain {
    pub fn new(
        train: &Train,
        sections: &Sections,
        signals: &TracksidePlaces<usize>,
        kind_of: impl Fn(usize) -> SignalKind,
    ) -> Self {
        let path = train.path.clone();
        let signals: Vec<MetSignal> = signals
            .between(&path, f64::NEG_INFINITY, path.length())
            .map(|(signal, distance)| MetSignal {
                signal,
                distance,
                kind: kind_of(signal),
            })
            .collect();
        let destination = path.destination.and_then(|destination| {
            let last_at_platform = signals
                .iter()
                .rposition(|met| met.is_protected() && destination.contains(met.distance));
            last_at_platform.or_else(|| {
                signals
                    .iter()
                    .position(|met| met.is_protected() && met.distance > destination.end_distance)
            })
        });
        Self {
            sections: sections.along_path(&path),
            signals,
            destination,
            path,
            front_distance: 0.0,
            rear_section: 0,
            front_section: 0,
            next_signal: 0,
            horizon: 0,
            routes: Vec::new(),
            is_new: true,
        }
    }

    /// False when the train was replaced, or moved from outside.
    pub fn is_same(&self, train: &Train) -> bool {
        self.front_distance == train.vehicles[0].previous_front_distance && self.path == train.path
    }

    /// Returns whether anything changed for the signals.
    pub fn advance(&mut self, train: &Train) -> bool {
        self.front_distance = train.front_distance();
        let first_axle = self.front_distance - front_overhang(train);
        let rear = train.rear_distance();
        let before = self.places();

        self.front_section = self
            .sections
            .partition_point(|section| section.start_distance <= first_axle)
            .saturating_sub(1);
        self.rear_section = self
            .sections
            .partition_point(|section| section.end_distance <= rear)
            .min(self.front_section);
        let signals_within = |distance: f64| {
            self.signals
                .partition_point(|signal| signal.distance <= distance)
        };
        let next_signal = signals_within(first_axle);
        self.horizon = signals_within(first_axle + DISPATCH_DISTANCE)
            .max(next_signal + DISPATCH_SIGNAL_COUNT)
            .min(self.signals.len());
        self.next_signal = next_signal;
        self.routes.retain_mut(|route| {
            if route.entry >= next_signal {
                return true;
            }
            // The rest of a route stays set, for the shunting signals still ahead.
            let shunting_signal = (next_signal..route.end)
                .find(|&index| self.signals[index].kind == SignalKind::Shunting);
            let Some(entry) = shunting_signal.filter(|_| route.is_locked) else {
                return false;
            };
            let entry_distance = self.signals[entry].distance;
            route.entry = entry;
            route.sections.start = self
                .sections
                .partition_point(|section| section.end_distance <= entry_distance);
            true
        });
        self.places() != before
    }

    fn places(&self) -> [usize; 4] {
        [
            self.rear_section,
            self.front_section,
            self.next_signal,
            self.horizon,
        ]
    }

    /// The one that would start from this protected signal.
    pub fn route_from(&self, entry: usize) -> Route {
        let end = (entry + 1..self.signals.len())
            .find(|&index| {
                self.signals[index].kind == SignalKind::ProtectedStop
                    || self.destination == Some(index)
            })
            .unwrap_or(self.signals.len());
        let start_distance = self.signals[entry].distance;
        let start = self
            .sections
            .partition_point(|section| section.end_distance <= start_distance);
        Route {
            entry,
            end,
            is_for_shunting: self.signals[entry].kind == SignalKind::Shunting,
            sections: start..self.first_section_after(end),
            is_locked: false,
        }
    }

    /// Up to the next protected signal, whatever the signals say: the train stands on them, or
    /// nothing stops it before them.
    pub fn sections_without_route(&self) -> Range<usize> {
        let end = (self.next_signal..self.signals.len())
            .find(|&index| self.signals[index].is_protected())
            .unwrap_or(self.signals.len());
        self.rear_section..self.first_section_after(end)
    }

    /// Kept for this train, those under it included.
    pub fn held_sections(&self) -> impl Iterator<Item = usize> {
        self.sections_without_route()
            .chain(self.routes.iter().flat_map(|route| route.sections.clone()))
    }

    fn first_section_after(&self, signal: usize) -> usize {
        self.signals
            .get(signal)
            .map_or(self.sections.len(), |signal| {
                self.sections
                    .partition_point(|section| section.start_distance < signal.distance)
            })
    }
}
