//! Trains that share a line: each one runs at its turn, by the plan of the dispatcher.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use anyhow::Context;
use glam::DVec3;

use crate::format::track::PlatformId;
use crate::planning::{FoundRun, PlannedTrain, Planning, TripRequest};
use crate::planning_thread::{Answer, Job, PlanningThread};
use crate::signals::dispatcher::{Review, TrainPosition};
use crate::train::{Handling, TrainId};
use crate::world::{STANDSTILL_SPEED, World};

/// Between two looks at all the trains.
const REVIEW_STEPS: u64 = 3000;
/// Half a second: far more than any search takes.
const ANSWER_STEPS: u64 = 50;
/// Metres from the camera within which trains are left alone.
const SIGHT_DISTANCE: f64 = 4500.0;
/// Trains that wait for one another for this long will never leave.
const DEADLOCK_SECONDS: f64 = 300.0;

/// What the dispatcher tells about the trains.
#[derive(Default)]
pub struct Traffic {
    /// Never removed, such as that of the player. Set from outside.
    pub kept_trains: BTreeSet<TrainId>,
    /// Per train, when it should reach each of its last stops, in seconds of the clock. Infinite when
    /// it can never get there as things are.
    pub expected_arrivals: BTreeMap<TrainId, Vec<f64>>,
    /// Per train, what it was given when it got its trip: the late trains are late on these.
    pub timetables: BTreeMap<TrainId, Vec<StopTime>>,
    /// Of the camera. Trains neither appear nor vanish around it.
    pub viewer: Option<DVec3>,
    /// Each one is a fault of the dispatcher, to look into.
    pub removed_trains: Vec<RemovedTrain>,
    /// Trains that wait for one another, and since when.
    deadlocks: BTreeMap<Vec<TrainId>, f64>,
    planner: PlanningThread,
    answers: BTreeMap<TrainId, anyhow::Result<()>>,
}

impl Traffic {
    /// Of `World::request_next_trip`, once. Missing until it comes.
    pub fn take_answer(&mut self, id: TrainId) -> Option<anyhow::Result<()>> {
        self.answers.remove(&id)
    }
}

/// Seconds of the clock.
#[derive(Clone, Copy, Debug)]
pub struct StopTime {
    pub platform: PlatformId,
    pub arrival_seconds: f64,
    /// Missing where the trip ends.
    pub departure_seconds: Option<f64>,
}

pub struct RemovedTrain {
    pub train: TrainId,
    pub clock_seconds: f64,
    /// Who waited for whom, and near which station.
    pub report: String,
}

/// Why a train does not go on.
pub struct TrainWait {
    pub waits_for: TrainId,
    /// The station, and the name of the track, when it waits for a platform.
    pub platform: Option<(String, String)>,
}

impl World {
    /// From now on trains run at their turn. Those present stay where they are until they are given a
    /// trip, or keep theirs with `plan_current_trip`. Nothing happens on a line without signals.
    pub fn start_dispatching(&mut self) {
        let clock_seconds = self.clock_seconds();
        self.signalling.start_dispatching(clock_seconds);
    }

    /// Finds a run for the trip that the train already has.
    pub fn plan_current_trip(
        &mut self,
        id: TrainId,
        maximum_speed_kilometres_per_hour: f64,
    ) -> anyhow::Result<()> {
        if !self.signalling.is_dispatching() {
            return Ok(());
        }
        let trip = self.trips.get(&id).context("this train has no trip")?;
        let train = self.trains.get(&id).context("there is no such train")?;
        let position = TrainPosition {
            front_distance: train.front_distance(),
            rear_distance: train.rear_distance(),
            first_axle_distance: train.front_distance() - train.front_overhang(),
            is_standing: train.speed().abs() < STANDSTILL_SPEED,
        };
        let found = self
            .planning()
            .find_run(
                id,
                trip,
                &position,
                maximum_speed_kilometres_per_hour,
                self.clock_seconds(),
            )
            .context("no way is free for this trip")?;
        self.give_run(id, found, None);
        Ok(())
    }

    pub(crate) fn planning(&self) -> Planning {
        Planning {
            track: Arc::clone(&self.track),
            dispatch: self.signalling.snapshot(),
            clock_seconds: self.clock_seconds(),
        }
    }

    /// Looks for a next trip on another thread, and starts it when there is one. The result comes
    /// `ANSWER_STEPS` later, in `Traffic::take_answer`.
    pub fn request_next_trip(
        &mut self,
        id: TrainId,
        destinations: Vec<PlatformId>,
        stations_between: Vec<String>,
        maximum_speed_kilometres_per_hour: f64,
        start_seconds: f64,
    ) -> anyhow::Result<()> {
        let train = self.trains.get(&id).context("there is no such train")?;
        let job = Job::NextTrip {
            train: PlannedTrain::of(id, train),
            request: TripRequest {
                destinations,
                stations_between,
                maximum_speed_kilometres_per_hour,
                start_seconds,
            },
        };
        self.send_job(job);
        Ok(())
    }

    fn send_job(&mut self, job: Job) {
        let planning = self.planning();
        let due_step = self.step_count() + ANSWER_STEPS;
        self.traffic.planner.send(planning, job, due_step);
    }

    /// Once per step. Answers count from a step known in advance, however long they took, so that the
    /// same situation always gives the same result.
    pub(crate) fn step_traffic(&mut self) {
        let step_count = self.step_count();
        while let Some(answer) = self.traffic.planner.receive(step_count) {
            match answer {
                Answer::Review(review) => self.apply_review(review),
                Answer::NextTrip {
                    id,
                    start_seconds,
                    plan,
                } => {
                    let result = plan.and_then(|plan| {
                        self.start_next_trip_from(id, *plan, Handling::Easy, start_seconds)
                    });
                    self.traffic.answers.insert(id, result);
                }
            }
        }
        if step_count.is_multiple_of(REVIEW_STEPS) {
            let positions = self.signalling.positions(&self.trains);
            self.send_job(Job::Review { positions });
        }
    }

    /// The train must already have the trip of the run.
    /// `departure_seconds` is that of a train that waits at its origin.
    pub(crate) fn give_run(
        &mut self,
        id: TrainId,
        found: FoundRun,
        departure_seconds: Option<f64>,
    ) {
        if let (Some(driver), Some(trip)) = (self.ai_drivers.get_mut(&id), self.trips.get(&id)) {
            let passed_count = trip.stops.len() - found.run.stops.len();
            let ahead = found.planned.departure_seconds.iter();
            driver.departure_times = std::iter::repeat_n(departure_seconds, passed_count)
                .chain(ahead.map(|&seconds| seconds.is_finite().then_some(seconds)))
                .collect();
        }
        if let Some(trip) = self.trips.get(&id) {
            let times = found.planned.arrival_seconds.iter();
            let times = times.zip(&found.planned.departure_seconds);
            let first = trip.stops.len() - found.run.stops.len();
            let timetable = trip.stops[first..]
                .iter()
                .zip(times)
                .map(|(stop, (&arrival_seconds, &departure))| StopTime {
                    platform: stop.platform,
                    arrival_seconds,
                    departure_seconds: departure.is_finite().then_some(departure),
                })
                .collect();
            self.traffic.timetables.insert(id, timetable);
        }
        self.traffic
            .expected_arrivals
            .insert(id, found.planned.arrival_seconds.clone());
        if let Some(dispatcher) = self.signalling.change_order() {
            dispatcher.commit(id, found.run, &found.planned);
        }
    }

    /// The times of all the trains, worked out again a moment ago. The trains that would gain from
    /// another place in the order get it now, if that still holds.
    fn apply_review(&mut self, review: Review) {
        let clock_seconds = self.clock_seconds();
        let positions = self.signalling.positions(&self.trains);
        if let Some(dispatcher) = self.signalling.change_order() {
            dispatcher.apply(&review, &positions, clock_seconds);
        }
        let trains = &self.trains;
        // Those that came since the review keep the times of their plan.
        self.traffic
            .expected_arrivals
            .extend(review.expected_arrivals);
        self.traffic
            .expected_arrivals
            .retain(|id, _| trains.contains_key(id));
        self.solve_deadlocks(clock_seconds);
    }

    /// Whether the player could see something there.
    pub fn is_in_sight(&self, position: DVec3) -> bool {
        self.traffic
            .viewer
            .is_some_and(|viewer| viewer.distance(position) < SIGHT_DISTANCE)
    }

    pub fn is_in_sight_of_player(&self, id: TrainId) -> bool {
        self.traffic.kept_trains.contains(&id)
            || self.trains.get(&id).is_some_and(|train| {
                let pose = train
                    .travel_path()
                    .pose_at(&self.track, train.front_distance());
                self.is_in_sight(pose.position)
            })
    }

    /// Why a train that stands does not go on. Missing when nothing holds it.
    pub fn train_wait(&self, id: TrainId) -> Option<TrainWait> {
        let (waits_for, distance) = self.signalling.waits_for(id)?;
        let platform = self.trips.get(&id).and_then(|trip| {
            let met = trip.platforms.iter().find(|platform| {
                platform.start_distance <= distance + 1.0 && distance < platform.end_distance
            })?;
            let platform = self.track.platform(met.platform)?;
            Some((platform.station.clone(), platform.track.clone()))
        });
        Some(TrainWait {
            waits_for,
            platform,
        })
    }

    fn solve_deadlocks(&mut self, clock_seconds: f64) {
        let waits: BTreeMap<TrainId, TrainId> = self
            .trains
            .iter()
            .filter(|(_, train)| train.speed().abs() < STANDSTILL_SPEED)
            .filter_map(|(&id, _)| Some((id, self.signalling.waits_for(id)?.0)))
            .collect();
        let mut present = BTreeMap::new();
        for &start in waits.keys() {
            let mut chain = vec![start];
            while let Some(&next) = chain.last().and_then(|last| waits.get(last)) {
                if let Some(first) = chain.iter().position(|&id| id == next) {
                    let mut trains = chain.split_off(first);
                    trains.sort_unstable();
                    // A train alone in its circle has no place in the order: it waits for a trip.
                    if trains.len() > 1 {
                        let since = self.traffic.deadlocks.get(&trains);
                        present.insert(trains, since.copied().unwrap_or(clock_seconds));
                    }
                    break;
                }
                chain.push(next);
            }
        }
        self.traffic.deadlocks = present;
        let removable = self
            .traffic
            .deadlocks
            .iter()
            .filter(|&(_, &since)| clock_seconds - since >= DEADLOCK_SECONDS)
            .find_map(|(trains, _)| {
                let train = trains.iter().rev().find(|id| {
                    self.ai_drivers.contains_key(id) && !self.is_in_sight_of_player(**id)
                })?;
                Some((*train, trains.clone()))
            });
        let Some((train, trains)) = removable else {
            return;
        };
        let report = trains
            .iter()
            .map(|&id| self.describe_wait(id))
            .collect::<Vec<_>>()
            .join("; ");
        self.traffic.removed_trains.push(RemovedTrain {
            train,
            clock_seconds,
            report,
        });
        self.remove_train(train);
    }

    /// Such as `train 3 near Sète waits for train 7`.
    pub fn describe_wait(&self, id: TrainId) -> String {
        let station = self
            .stations_along_line(id)
            .into_iter()
            .min_by(|a, b| a.distance.abs().total_cmp(&b.distance.abs()))
            .map_or_else(|| "nowhere".to_owned(), |station| station.station);
        let waits_for = self.signalling.waits_for(id).map_or_else(
            || "nothing".to_owned(),
            |(other, _)| format!("train {}", other.0),
        );
        format!("train {} near {station} waits for {waits_for}", id.0)
    }
}
