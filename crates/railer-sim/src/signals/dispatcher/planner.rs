//! The earliest run of one train around the slots of the others.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use super::slots::{HEADWAY_SECONDS, SectionQueues, Slot, is_before};
use crate::format::track::SignalKind;
use crate::signals::followed_train::FollowedTrain;
use crate::timetable::RunningProfile;
use crate::train::TrainId;

/// Between the front of a waiting train and the signal.
const SIGNAL_MARGIN: f64 = 4.0;
/// Past the end of a section, before the interlocking releases it.
const RELEASE_MARGIN: f64 = 8.0;
/// The switches move, then the driver sees the signal open. Estimated.
const LOCK_LEAD_SECONDS: f64 = 25.0;
/// For braking to a signal and starting again. Estimated.
const SIGNAL_STOP_SECONDS: f64 = 40.0;
const SHORTEST_WAIT_SECONDS: f64 = 0.5;
const LONGEST_WAIT_SECONDS: f64 = 6.0 * 3600.0;
const MOST_RAISES: usize = 20_000;
/// Through all the trains, while their times still move one another.
const MOST_PASSES: usize = 60;

#[derive(Clone, Deserialize, Serialize)]
pub struct PlannedStop {
    /// Where the front of the train stops, along the path.
    pub end_distance: f64,
    pub earliest_departure_seconds: Option<f64>,
    /// At the last stop, infinite where the train stays.
    pub dwell_seconds: f64,
}

#[derive(Clone, Copy)]
pub struct RunRequest<'a> {
    pub train: TrainId,
    /// Built from the path of the trip.
    pub way: &'a FollowedTrain,
    /// Built from `front_distance`.
    pub profile: &'a RunningProfile,
    pub front_distance: f64,
    pub rear_distance: f64,
    pub first_axle_distance: f64,
    /// In order.
    pub stops: &'a [PlannedStop],
    pub now_seconds: f64,
    /// In the sections of `way`: it already holds those before this one.
    pub held_end: usize,
}

#[derive(Clone)]
pub struct PlannedRun {
    /// When it leaves the place where it is.
    pub start_seconds: f64,
    /// Each slot with its section.
    pub slots: Vec<(usize, Slot)>,
    /// One per stop.
    pub arrival_seconds: Vec<f64>,
    /// One per stop, infinite for the last.
    pub departure_seconds: Vec<f64>,
}

/// Of a train that keeps its place in every queue.
pub struct ProjectedRun {
    /// One per stop of the request, infinite when it can never get there.
    pub arrival_seconds: Vec<f64>,
}

/// Where the train can wait: its start, a protected signal or an intermediate stop.
struct WaitingPlace {
    /// Of the front of the train.
    distance: f64,
    /// In `RunRequest::stops`.
    stop: Option<usize>,
}

/// A section the train needs.
struct Need {
    /// In `FollowedTrain::sections`.
    index: usize,
    /// In the waiting places. Missing under the train.
    place: Option<usize>,
    is_exclusive: bool,
    /// Only under the train: since when it has it.
    held_since_seconds: f64,
}

struct Run<'a> {
    request: &'a RunRequest<'a>,
    places: Vec<WaitingPlace>,
    /// When the train leaves each waiting place.
    leave_seconds: Vec<f64>,
}

impl Run<'_> {
    /// Pushes every departure late enough for the one before.
    fn settle(&mut self) {
        let profile = self.request.profile;
        for index in 1..self.places.len() {
            let place = &self.places[index];
            let stop = place.stop.map(|stop| &self.request.stops[stop]);
            let running_seconds = profile.seconds_at(place.distance)
                - profile.seconds_at(self.places[index - 1].distance);
            let earliest = (self.leave_seconds[index - 1]
                + running_seconds
                + stop.map_or(0.0, |stop| stop.dwell_seconds))
            .max(
                stop.and_then(|stop| stop.earliest_departure_seconds)
                    .unwrap_or(f64::NEG_INFINITY),
            );
            self.leave_seconds[index] = self.leave_seconds[index].max(earliest);
        }
    }

    /// When the front of the train is at this distance.
    fn front_seconds_at(&self, distance: f64) -> f64 {
        if let Some(last) = self.request.stops.last()
            && distance > last.end_distance
        {
            return self.front_seconds_at(last.end_distance) + last.dwell_seconds;
        }
        let place = self
            .places
            .partition_point(|place| place.distance < distance)
            .saturating_sub(1);
        let profile = self.request.profile;
        self.leave_seconds[place]
            + (profile.seconds_at(distance) - profile.seconds_at(self.places[place].distance))
                .max(0.0)
    }

    /// How much later a place must be left, for a train behind `ahead` on a section that both hold
    /// to leave it behind it too.
    fn missing_wait_behind(&self, index: usize, mine: &Slot, ahead: &Slot) -> Option<(usize, f64)> {
        let wait = ahead.release_seconds + HEADWAY_SECONDS - mine.release_seconds;
        if mine.release_seconds.is_infinite() || wait <= 0.0 {
            return None;
        }
        let clear_distance = self.clear_distance(index);
        let place = self
            .places
            .partition_point(|place| place.distance < clear_distance)
            .saturating_sub(1);
        // Nothing to add when it stays there for ever anyway.
        self.leave_seconds[place]
            .is_finite()
            .then_some((place, wait.max(SHORTEST_WAIT_SECONDS)))
    }

    /// Of the front, when the rear has left a section.
    fn clear_distance(&self, index: usize) -> f64 {
        let train_length = self.request.front_distance - self.request.rear_distance;
        self.request.way.sections[index].end_distance + train_length + RELEASE_MARGIN
    }

    fn slot(&self, need: &Need) -> (usize, Slot) {
        let met = &self.request.way.sections[need.index];
        let (lock_seconds, pass_seconds) = match need.place {
            Some(place) => (
                self.leave_seconds[place] - LOCK_LEAD_SECONDS,
                self.front_seconds_at(met.start_distance),
            ),
            None => (need.held_since_seconds, need.held_since_seconds),
        };
        let slot = Slot {
            train: self.request.train,
            index: need.index,
            branch: met.branch,
            is_forward: met.is_forward,
            is_exclusive: need.is_exclusive,
            lock_seconds,
            pass_seconds,
            release_seconds: self.front_seconds_at(self.clear_distance(need.index)),
            is_held: need.place.is_none(),
        };
        (met.section, slot)
    }
}

/// The waiting places along the path, and the sections that each one opens.
fn waiting_places(queues: &SectionQueues, request: &RunRequest) -> (Vec<WaitingPlace>, Vec<Need>) {
    let way = request.way;
    let sections = &way.sections;
    let front_section = sections
        .partition_point(|section| section.start_distance <= request.first_axle_distance)
        .saturating_sub(1);
    let rear_section = sections
        .partition_point(|section| section.end_distance <= request.rear_distance)
        .min(front_section);
    let next_signal = way
        .signals
        .partition_point(|signal| signal.distance <= request.first_axle_distance);
    let protected_signal = (next_signal..way.signals.len())
        .find(|&index| way.signals[index].is_protected())
        .unwrap_or(way.signals.len());
    // As the interlocking does: exclusive up to the first signal of any kind but shunting.
    let first_block_end = |first_signal: usize| {
        way.signals[first_signal..]
            .iter()
            .find(|signal| signal.kind != SignalKind::Shunting)
            .map_or(f64::INFINITY, |signal| signal.distance)
    };

    let held_end = request.held_end.max(front_section + 1).min(sections.len());
    let mut needs: Vec<Need> = (rear_section..held_end)
        .map(|index| {
            let met = &sections[index];
            let held_since_seconds = queues
                .queue(met.section)
                .iter()
                .filter(|slot| slot.train == request.train)
                .map(|slot| slot.lock_seconds)
                .fold(request.now_seconds, f64::min);
            Need {
                index,
                place: None,
                is_exclusive: false,
                held_since_seconds,
            }
        })
        .collect();
    let need_from = |needs: &mut Vec<Need>, indices: std::ops::Range<usize>, place, end| {
        needs.extend(
            indices
                .filter(|&index| index >= held_end)
                .map(|index| Need {
                    index,
                    place: Some(place),
                    is_exclusive: sections[index].start_distance < end,
                    held_since_seconds: 0.0,
                }),
        );
    };

    // Each place with the sections it opens, as the signal it is at, or the start.
    let mut places = vec![(request.front_distance, None, None)];
    let mut entry = protected_signal;
    while entry < way.destination.unwrap_or(way.signals.len()) && entry < way.signals.len() {
        let distance = (way.signals[entry].distance - SIGNAL_MARGIN).max(request.front_distance);
        places.push((distance, None, Some(entry)));
        entry = way.route_from(entry).end;
    }
    let intermediate_count = request.stops.len().saturating_sub(1);
    for (index, stop) in request.stops[..intermediate_count].iter().enumerate() {
        let distance = stop.end_distance.max(request.front_distance);
        places.push((distance, Some(index), None));
    }
    // A stop comes before a signal at the same place.
    places[1..].sort_by(|a, b| a.0.total_cmp(&b.0).then(b.1.is_some().cmp(&a.1.is_some())));

    let first_end = way
        .signals
        .get(protected_signal)
        .map_or(sections.len(), |signal| {
            sections.partition_point(|section| section.start_distance < signal.distance)
        });
    need_from(
        &mut needs,
        front_section + 1..first_end,
        0,
        first_block_end(next_signal),
    );
    for (place, &(_, _, signal)) in places.iter().enumerate() {
        if let Some(entry) = signal {
            let route = way.route_from(entry);
            need_from(
                &mut needs,
                route.sections,
                place,
                first_block_end(entry + 1),
            );
        }
    }
    let places = places
        .into_iter()
        .map(|(distance, stop, _)| WaitingPlace { distance, stop })
        .collect();
    (places, needs)
}

/// How much later the place of `mine` must be left, so that it comes after `other`.
fn wait_seconds(mine: &Slot, other: &Slot) -> f64 {
    if other.release_seconds.is_infinite() {
        return f64::INFINITY;
    }
    let is_following =
        !mine.is_exclusive && other.is_forward == mine.is_forward && other.branch == mine.branch;
    let wait = if is_following {
        // Lock, pass and release of `is_before`, the largest of what each one lacks.
        (other.lock_seconds - mine.lock_seconds)
            .max(other.pass_seconds + HEADWAY_SECONDS - mine.pass_seconds)
            .max(other.release_seconds + HEADWAY_SECONDS - mine.release_seconds)
    } else {
        other.release_seconds - mine.lock_seconds
    };
    wait.max(SHORTEST_WAIT_SECONDS)
}

/// Missing when no order lets the train through without moving the others.
pub fn plan_run(queues: &SectionQueues, request: &RunRequest) -> Option<PlannedRun> {
    let (places, needs) = waiting_places(queues, request);
    let mut leave_seconds = vec![f64::NEG_INFINITY; places.len()];
    leave_seconds[0] = request.now_seconds;
    let mut run = Run {
        request,
        places,
        leave_seconds,
    };
    run.settle();

    let mut has_waited = vec![false; run.places.len()];
    let mut raise_count = 0;
    let mut waited_seconds = 0.0;
    // Times only grow, so the first order that needs no more waiting is the earliest run.
    'pass: loop {
        for need in &needs {
            let (section, mine) = run.slot(need);
            let mut is_ahead = queues
                .queue(section)
                .iter()
                .any(|slot| slot.train == request.train && slot.index == need.index);
            for other in queues.queue(section) {
                if other.train == request.train {
                    is_ahead &= other.index != need.index;
                    continue;
                }
                if request.way.path.joins == Some(other.train) {
                    continue;
                }
                let Some(place) = need.place else {
                    // It holds it: it stays behind those ahead of it, and leaves before the others.
                    if is_ahead {
                        if let Some((place, wait)) =
                            run.missing_wait_behind(need.index, &mine, other)
                        {
                            raise_count += 1;
                            waited_seconds += wait;
                            if raise_count > MOST_RAISES || waited_seconds > LONGEST_WAIT_SECONDS {
                                return None;
                            }
                            run.leave_seconds[place] += wait;
                            run.settle();
                            continue 'pass;
                        }
                        continue;
                    }
                    if other.is_held || is_before(&mine, other) {
                        continue;
                    }
                    return None;
                };
                if is_before(other, &mine) || (!other.is_held && is_before(&mine, other)) {
                    continue;
                }
                let mut wait = wait_seconds(&mine, other);
                if run.places[place].stop.is_none() && place > 0 && !has_waited[place] {
                    has_waited[place] = true;
                    wait += SIGNAL_STOP_SECONDS;
                }
                raise_count += 1;
                waited_seconds += wait;
                if raise_count > MOST_RAISES || waited_seconds > LONGEST_WAIT_SECONDS {
                    return None;
                }
                run.leave_seconds[place] += wait;
                run.settle();
                continue 'pass;
            }
        }
        break;
    }

    let stop_count = request.stops.len();
    let departure_seconds = (0..stop_count)
        .map(|stop| {
            run.places
                .iter()
                .position(|place| place.stop == Some(stop))
                .map_or(f64::INFINITY, |place| run.leave_seconds[place])
        })
        .collect();
    Some(PlannedRun {
        start_seconds: run.leave_seconds[0],
        slots: needs.iter().map(|need| run.slot(need)).collect(),
        arrival_seconds: request
            .stops
            .iter()
            .map(|stop| run.front_seconds_at(stop.end_distance))
            .collect(),
        departure_seconds,
    })
}

/// Works out the times again from where the trains are, without changing any order.
pub fn project(
    queues: &mut SectionQueues,
    requests: &[RunRequest],
) -> BTreeMap<TrainId, ProjectedRun> {
    let mut runs: Vec<(Run, Vec<Need>)> = requests
        .iter()
        .map(|request| {
            let (places, needs) = waiting_places(queues, request);
            let mut leave_seconds = vec![f64::NEG_INFINITY; places.len()];
            leave_seconds[0] = request.now_seconds;
            let mut run = Run {
                request,
                places,
                leave_seconds,
            };
            run.settle();
            (run, needs)
        })
        .collect();
    for (run, needs) in &runs {
        for need in needs {
            let (section, slot) = run.slot(need);
            queues.retime(section, &slot);
        }
    }
    for _ in 0..MOST_PASSES {
        let mut has_moved = false;
        for (run, needs) in &mut runs {
            while let Some((place, wait)) = missing_wait(queues, run, needs) {
                let latest_seconds = run.request.now_seconds + LONGEST_WAIT_SECONDS;
                run.leave_seconds[place] += wait;
                if run.leave_seconds[place] > latest_seconds {
                    run.leave_seconds[place] = f64::INFINITY;
                }
                run.settle();
            }
            for need in needs.iter() {
                let (section, slot) = run.slot(need);
                has_moved |= queues.retime(section, &slot);
            }
        }
        if !has_moved {
            break;
        }
    }
    runs.iter()
        .map(|(run, _)| {
            let arrival_seconds = run
                .request
                .stops
                .iter()
                .map(|stop| run.front_seconds_at(stop.end_distance))
                .collect();
            (run.request.train, ProjectedRun { arrival_seconds })
        })
        .collect()
}

/// The first place that must be left later, for a train to come after those before it in a queue.
fn missing_wait(queues: &SectionQueues, run: &Run, needs: &[Need]) -> Option<(usize, f64)> {
    let id = run.request.train;
    needs.iter().find_map(|need| {
        let (section, mine) = run.slot(need);
        let mut ahead = queues
            .queue(section)
            .iter()
            .take_while(|other| other.train != id || other.index != need.index)
            .filter(|other| other.train != id && run.request.way.path.joins != Some(other.train));
        let Some(place) = need.place else {
            return ahead.find_map(|other| run.missing_wait_behind(need.index, &mine, other));
        };
        if run.leave_seconds[place].is_infinite() {
            return None;
        }
        ahead
            .find(|other| !is_before(other, &mine))
            .map(|other| (place, wait_seconds(&mine, other)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::parse;
    use crate::format::track::{PlatformId, SegmentId, Side, TrackFile};
    use crate::signals::Signalling;
    use crate::signals::sections::Sections;
    use crate::timetable::RunningSettings;
    use crate::track::{Direction, Path, PathPlatform, Track, TrackPosition};
    use crate::trip::Trip;

    /// A line going north, and a siding on its right after 4,200 m.
    const TRACK: &str = r#"(
        version: 1,
        segments: [
            (
                id: 1,
                start: (east: 0, north: 0, height: 0, heading_degrees: 0),
                layout: [Straight(length: 4200)],
                profile: [Gradient(length: 4200, per_mille: 0)],
            ),
            (
                id: 2,
                start: (east: 0, north: 4200, height: 0, heading_degrees: 0),
                layout: [Straight(length: 3000)],
                profile: [Gradient(length: 3000, per_mille: 0)],
            ),
            (
                id: 3,
                start: (east: 0, north: 4200, height: 0, heading_degrees: 0),
                layout: [
                    Arc(length: 40, radius: 500),
                    Straight(length: 20),
                    Arc(length: 40, radius: -500),
                    Straight(length: 400),
                ],
                profile: [Gradient(length: 500, per_mille: 0)],
            ),
        ],
        nodes: [
            (id: 1, kind: TrackEnd(Start(1))),
            (id: 2, kind: Switch(stem: End(1), through: Start(2), diverging: Start(3))),
            (id: 3, kind: TrackEnd(End(2))),
            (id: 4, kind: TrackEnd(End(3))),
        ],
        speed_limits: [],
        platforms: [],
        signals: [
            (id: 1, name: "S1", kind: Block, segment: 1, distance: 2000, direction: Forward, mount: Left),
            (id: 5, name: "C5", kind: ProtectedStop, segment: 1, distance: 4100, direction: Forward, mount: Left),
            (id: 4, name: "Cv4", kind: Shunting, segment: 3, distance: 150, direction: Backward, mount: Left),
        ],
    )"#;
    const TRAIN_LENGTH: f64 = 72.8;

    struct Train {
        way: FollowedTrain,
        profile: RunningProfile,
        front_distance: f64,
        stops: [PlannedStop; 1],
    }

    impl Train {
        fn plan(&self, queues: &SectionQueues, id: u32) -> Option<PlannedRun> {
            plan_run(
                queues,
                &RunRequest {
                    train: TrainId(id),
                    way: &self.way,
                    profile: &self.profile,
                    front_distance: self.front_distance,
                    rear_distance: self.front_distance - TRAIN_LENGTH,
                    first_axle_distance: self.front_distance - 2.0,
                    stops: &self.stops,
                    now_seconds: 0.0,
                    held_end: 0,
                },
            )
        }
    }

    fn train(
        track: &Track,
        (from, direction, to): (u32, Direction, u32),
        front_distance: f64,
        end_distance: f64,
    ) -> Train {
        let position = |segment| TrackPosition {
            segment: SegmentId(segment),
            distance: 0.0,
        };
        let path = Path::find(track, position(from), direction, &[position(to)]).unwrap();
        let signalling = Signalling::new(track, None);
        let way = FollowedTrain::from_path(
            path.clone(),
            &Sections::new(track),
            &signalling.signals,
            |signal| track.signals()[signal].kind,
        );
        let mut trip = Trip::along(track, path);
        trip.stops = vec![PathPlatform {
            platform: PlatformId(1),
            start_distance: end_distance - 200.0,
            end_distance,
            side: Side::Left,
        }];
        let settings = RunningSettings {
            maximum_speed_kilometres_per_hour: 160.0,
            train_length: TRAIN_LENGTH,
        };
        Train {
            way,
            profile: RunningProfile::new(&trip, front_distance, &settings),
            front_distance,
            stops: [PlannedStop {
                end_distance,
                earliest_departure_seconds: None,
                dwell_seconds: f64::INFINITY,
            }],
        }
    }

    #[test]
    fn a_train_waits_for_its_turn_and_never_passes_a_held_slot() {
        let track = Track::new(&parse::<TrackFile>(TRACK).unwrap()).unwrap();
        let section_count = Sections::new(&track).count;
        let northbound = train(&track, (1, Direction::Forward, 2), 3000.0, 6200.0);
        let southbound = train(&track, (3, Direction::Backward, 1), 340.0, 3500.0);
        let mut queues = SectionQueues::new(section_count);
        let alone = southbound.plan(&queues, 2).unwrap();

        queues.replace_train(TrainId(1), northbound.plan(&queues, 1).unwrap().slots);
        let after = southbound.plan(&queues, 2).unwrap();
        assert!(after.arrival_seconds[0] > alone.arrival_seconds[0] + 30.0);

        // Another train due much later on a section that the southbound one only passes.
        let &(section, slot) = alone
            .slots
            .iter()
            .find(|(_, slot)| !slot.is_held && slot.release_seconds.is_finite())
            .unwrap();
        let later = Slot {
            train: TrainId(3),
            is_forward: !slot.is_forward,
            is_exclusive: true,
            lock_seconds: 10_000.0,
            pass_seconds: 10_000.0,
            release_seconds: 10_100.0,
            ..slot
        };
        let arrival_around = |later: Slot| {
            let mut queues = SectionQueues::new(section_count);
            queues.replace_train(TrainId(3), vec![(section, later)]);
            southbound.plan(&queues, 2).unwrap().arrival_seconds[0]
        };
        assert_eq!(arrival_around(later), alone.arrival_seconds[0]);
        let held = Slot {
            is_held: true,
            ..later
        };
        assert!(arrival_around(held) > 10_000.0);
    }

    #[test]
    fn two_trains_cannot_both_stay_at_the_same_place() {
        let track = Track::new(&parse::<TrackFile>(TRACK).unwrap()).unwrap();
        let first = train(&track, (1, Direction::Forward, 2), 3000.0, 6200.0);
        let second = train(&track, (1, Direction::Forward, 2), 1000.0, 6200.0);
        let mut queues = SectionQueues::new(Sections::new(&track).count);
        queues.replace_train(TrainId(1), first.plan(&queues, 1).unwrap().slots);
        assert!(second.plan(&queues, 2).is_none());
    }
}
