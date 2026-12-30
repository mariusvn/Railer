//! A train as the signals know it: the sections it stands on, and its way ahead.

use serde::{Deserialize, Serialize};
use std::ops::Range;

use super::places::TracksidePlaces;
use super::sections::{MetSection, Sections};
use crate::format::track::SignalKind;
use crate::track::{Path, Track};
use crate::train::{Train, is_same_place};

/// Routes are asked for this far ahead of a train, and for this many signals at least. A driver sees
/// two signals ahead, and each one depends on the next two.
const DISPATCH_DISTANCE: f64 = 5000.0;
const DISPATCH_SIGNAL_COUNT: usize = 4;

/// What a save holds of a followed train: the rest comes again from its path.
#[derive(Deserialize, Serialize)]
pub struct SavedFollowedTrain {
    path: Path,
    front_distance: f64,
    rear_distance: f64,
    rear_section: usize,
    front_section: usize,
    next_signal: usize,
    horizon: usize,
    routes: Vec<Route>,
    is_new: bool,
    may_depart: bool,
    has_driver: bool,
}

pub struct FollowedTrain {
    pub path: Path,
    /// Of its buffers, at the end of the last step.
    pub front_distance: f64,
    pub rear_distance: f64,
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
    /// False after a new trip, until its way to the first protected signal is free: it then only
    /// keeps what is under it.
    pub may_depart: bool,
    /// Without one, the train only keeps what is under it, for good.
    pub has_driver: bool,
}

#[derive(Clone, Copy)]
pub struct MetSignal {
    /// In the order of the track file.
    pub signal: usize,
    pub distance: f64,
    pub kind: SignalKind,
}

/// From a protected signal to the next protected stop, past the shunting signals in between.
#[derive(Clone, Deserialize, Serialize)]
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
        Self::from_path(train.travel_path().clone(), sections, signals, kind_of)
    }

    /// Of a train that is not on the track yet, or only as a plan.
    pub fn from_path(
        path: Path,
        sections: &Sections,
        signals: &TracksidePlaces<usize>,
        kind_of: impl Fn(usize) -> SignalKind,
    ) -> Self {
        let signals: Vec<MetSignal> = signals
            .between(&path, f64::NEG_INFINITY, path.length())
            .map(|(signal, distance)| MetSignal {
                signal,
                distance,
                kind: kind_of(signal),
            })
            .collect();
        let destination = path.destination.and_then(|end_distance| {
            signals
                .iter()
                .position(|met| met.is_protected() && met.distance > end_distance)
        });
        Self {
            sections: sections.along_path(&path),
            signals,
            destination,
            path,
            front_distance: 0.0,
            rear_distance: 0.0,
            rear_section: 0,
            front_section: 0,
            next_signal: 0,
            horizon: 0,
            routes: Vec::new(),
            is_new: true,
            may_depart: true,
            has_driver: true,
        }
    }

    pub fn save(&self) -> SavedFollowedTrain {
        SavedFollowedTrain {
            path: self.path.clone(),
            front_distance: self.front_distance,
            rear_distance: self.rear_distance,
            rear_section: self.rear_section,
            front_section: self.front_section,
            next_signal: self.next_signal,
            horizon: self.horizon,
            routes: self.routes.clone(),
            is_new: self.is_new,
            may_depart: self.may_depart,
            has_driver: self.has_driver,
        }
    }

    /// `rebuild` is `from_path` on the same track.
    pub fn from_saved(saved: SavedFollowedTrain, rebuild: impl Fn(Path) -> Self) -> Self {
        Self {
            front_distance: saved.front_distance,
            rear_distance: saved.rear_distance,
            rear_section: saved.rear_section,
            front_section: saved.front_section,
            next_signal: saved.next_signal,
            horizon: saved.horizon,
            routes: saved.routes,
            is_new: saved.is_new,
            may_depart: saved.may_depart,
            has_driver: saved.has_driver,
            ..rebuild(saved.path)
        }
    }

    /// False when the train was replaced, or moved from outside.
    pub fn is_same(&self, train: &Train) -> bool {
        self.front_distance == train.previous_front_distance()
            && self.path == *train.travel_path()
            && self.has_driver == train.has_driver()
    }

    /// Whether the train stayed in place and only its path changed, or its leading end.
    pub fn has_new_trip(&self, track: &Track, train: &Train) -> bool {
        let path = train.travel_path();
        let front_distance = train.previous_front_distance();
        *path != self.path
            && (is_same_place(
                track,
                (&self.path, self.front_distance),
                (path, front_distance),
            ) || self.has_turned_back(track, path, front_distance))
    }

    /// Its new front is where its rear was, facing the other way.
    fn has_turned_back(&self, track: &Track, path: &Path, front_distance: f64) -> bool {
        let (rear, rear_direction) = self.path.locate(track, self.rear_distance);
        let (front, front_direction) = path.locate(track, front_distance);
        rear.segment == front.segment
            && rear_direction == front_direction.opposite()
            && (rear.distance - front.distance).abs() <= 0.01
    }

    /// Of the same train before its new trip, after `advance`. Keeps the routes that go the same way.
    pub fn take_over(&mut self, previous: &FollowedTrain) {
        self.is_new = previous.is_new;
        self.may_depart = false;
        let way = |sections: &[MetSection]| {
            sections
                .iter()
                .map(|met| (met.section, met.branch, met.is_forward))
                .collect::<Vec<_>>()
        };
        let index_of = |index: usize| {
            let signal = previous.signals[index].signal;
            self.signals.iter().position(|met| met.signal == signal)
        };
        let routes = previous
            .routes
            .iter()
            .filter_map(|route| {
                let entry = index_of(route.entry)?;
                if self.destination.is_some_and(|last| entry >= last) {
                    return None;
                }
                let end = if route.end < previous.signals.len() {
                    index_of(route.end)?
                } else {
                    self.signals.len()
                };
                let entry_distance = self.signals[entry].distance;
                let start = self
                    .sections
                    .partition_point(|section| section.end_distance <= entry_distance);
                let sections = start..self.first_section_after(end);
                let is_same_way = way(self.sections.get(sections.clone())?)
                    == way(&previous.sections[route.sections.clone()]);
                is_same_way.then_some(Route {
                    entry,
                    end,
                    sections,
                    ..*route
                })
            })
            .collect();
        self.routes = routes;
    }

    /// Returns whether anything changed for the signals.
    pub fn advance(&mut self, train: &Train) -> bool {
        self.front_distance = train.front_distance();
        self.rear_distance = train.rear_distance();
        let first_axle = self.front_distance - train.front_overhang();
        let rear = self.rear_distance;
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
    /// nothing stops it before them. Only those under it while it may not depart.
    pub fn sections_without_route(&self) -> Range<usize> {
        let end = if self.may_depart {
            self.first_section_after_protected_signal()
        } else {
            self.front_section + 1
        };
        self.rear_section..end
    }

    pub fn first_section_after_protected_signal(&self) -> usize {
        let signal = (self.next_signal..self.signals.len())
            .find(|&index| self.signals[index].is_protected())
            .unwrap_or(self.signals.len());
        self.first_section_after(signal)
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
