//! Looks for trips and runs on a copy of what the world knows, so that any thread can do it.

use serde::{Deserialize, Serialize};
use std::sync::Arc;

use anyhow::ensure;

use crate::format::track::PlatformId;
use crate::next_trip::PlannedTrip;
use crate::signals::DispatchSnapshot;
use crate::signals::dispatcher::planner::{PlannedRun, PlannedStop};
use crate::signals::dispatcher::{TrainPosition, TrainRun};
use crate::timetable::{DWELL_SECONDS, RunningProfile, RunningSettings, plan};
use crate::track::{Path, Track};
use crate::train::{Train, TrainId};
use crate::trip::{StandingTrain, Trip};

/// At the end of a shunting trip, as far as the others know until the train is there: it goes on soon,
/// so those due there later do not forbid it.
const SHUNTING_STAY_SECONDS: f64 = 180.0;

pub(crate) struct Planning {
    pub track: Arc<Track>,
    /// Missing on a line where trains do not wait for their turn.
    pub dispatch: Option<DispatchSnapshot>,
    pub clock_seconds: f64,
}

/// What a trip needs to know of a train that stands.
#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct PlannedTrain {
    pub id: TrainId,
    travel_path: Path,
    front_distance: f64,
    rear_distance: f64,
    /// From the buffers to the nearest axle, at the leading end and at the other one.
    overhangs: [f64; 2],
    has_other_cab: bool,
}

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct TripRequest {
    /// Platforms, any of which will do.
    pub destinations: Vec<PlatformId>,
    pub stations_between: Vec<String>,
    pub maximum_speed_kilometres_per_hour: f64,
    /// Seconds of the clock, before which the train does not leave.
    pub start_seconds: f64,
}

/// A run found for a trip, not yet given to the train.
pub(crate) struct FoundRun {
    pub run: TrainRun,
    pub planned: PlannedRun,
}

impl PlannedTrain {
    pub fn of(id: TrainId, train: &Train) -> Self {
        let [first_axle, last_axle] = train.axle_ends();
        Self {
            id,
            travel_path: train.travel_path().clone(),
            front_distance: train.front_distance(),
            rear_distance: train.rear_distance(),
            overhangs: [
                train.front_distance() - first_axle,
                last_axle - train.rear_distance(),
            ],
            has_other_cab: train.has_other_cab(),
        }
    }

    pub fn length(&self) -> f64 {
        self.front_distance - self.rear_distance
    }

    /// Looks both ways from where the train stands and takes the cheaper one; the present direction
    /// when they are equal. Also tells whether the driver has to change cab for it.
    pub fn either_way<T>(
        &self,
        find: impl Fn(StandingTrain) -> anyhow::Result<T>,
        cost: impl Fn(&T) -> u64,
    ) -> anyhow::Result<(T, bool)> {
        let path = &self.travel_path;
        let reversed = path.reversed();
        let ahead = find(StandingTrain {
            path,
            rear_distance: self.rear_distance,
            front_distance: self.front_distance,
        });
        let back = find(StandingTrain {
            path: &reversed,
            rear_distance: path.length() - self.front_distance,
            front_distance: path.length() - self.rear_distance,
        });
        Ok(match (ahead, back) {
            (Ok(ahead), Ok(back)) if self.has_other_cab && cost(&back) < cost(&ahead) => {
                (back, true)
            }
            (Ok(ahead), _) => (ahead, false),
            (Err(_), Ok(back)) => {
                ensure!(self.has_other_cab, "this train has no cab at its other end");
                (back, true)
            }
            (Err(error), Err(_)) => return Err(error),
        })
    }
}

impl Planning {
    /// To the platform that can be reached first when the line has a dispatcher, to the nearest one
    /// otherwise.
    pub fn next_trip(
        &self,
        train: &PlannedTrain,
        request: &TripRequest,
    ) -> anyhow::Result<PlannedTrip> {
        if self.dispatch.is_none() {
            return self.shortest_trip(train, request, &request.destinations);
        }
        let mut best: Option<(f64, PlannedTrip)> = None;
        let mut failure = None;
        for &destination in &request.destinations {
            let mut plan = match self.shortest_trip(train, request, &[destination]) {
                Ok(plan) => plan,
                Err(error) => {
                    failure = Some(error);
                    continue;
                }
            };
            let Some(found) = self.run_of(train, &plan, request.start_seconds) else {
                continue;
            };
            let arrival = found.planned.arrival_seconds.last().copied();
            let arrival = arrival.unwrap_or(f64::INFINITY);
            if best
                .as_ref()
                .is_none_or(|(earliest, _)| arrival < *earliest)
            {
                delay(&mut plan, &found, self.clock_seconds);
                best = Some((arrival, plan));
            }
        }
        best.map(|(_, plan)| plan).ok_or_else(|| {
            failure.unwrap_or_else(|| {
                anyhow::anyhow!("other trains hold the way or every platform there")
            })
        })
    }

    /// For a trip found from where the train stands.
    pub fn run_of(
        &self,
        train: &PlannedTrain,
        plan: &PlannedTrip,
        start_seconds: f64,
    ) -> Option<FoundRun> {
        let position = TrainPosition {
            front_distance: plan.front_distance,
            rear_distance: plan.front_distance - train.length(),
            first_axle_distance: plan.front_distance
                - train.overhangs[usize::from(plan.needs_cab_change)],
            is_standing: true,
        };
        self.find_run(
            train.id,
            &plan.trip,
            &position,
            plan.maximum_speed_kilometres_per_hour,
            start_seconds,
        )
    }

    /// Whether no other train holds the track under a train there, nor at this distance around.
    pub fn is_free_around(
        &self,
        path: &Path,
        position: &TrainPosition,
        clear_distance: f64,
    ) -> bool {
        self.dispatch.as_ref().is_some_and(|dispatch| {
            let way = dispatch.way_along(path.clone());
            dispatch.dispatcher.is_free(
                &way,
                position.rear_distance - clear_distance,
                position.front_distance + clear_distance,
            )
        })
    }

    /// Around the runs of the other trains. Missing when there is none.
    pub fn find_run(
        &self,
        id: TrainId,
        trip: &Trip,
        position: &TrainPosition,
        maximum_speed_kilometres_per_hour: f64,
        start_seconds: f64,
    ) -> Option<FoundRun> {
        let dispatch = self.dispatch.as_ref()?;
        let shunting_trip = trip.with_stop_at_shunting_end();
        let trip = shunting_trip.as_ref().unwrap_or(trip);
        let settings = RunningSettings {
            maximum_speed_kilometres_per_hour,
            train_length: position.front_distance - position.rear_distance,
        };
        let mut stops: Vec<PlannedStop> = trip
            .stops_ahead(position.front_distance)
            .iter()
            .map(|stop| PlannedStop {
                end_distance: stop.end_distance,
                earliest_departure_seconds: None,
                dwell_seconds: DWELL_SECONDS,
            })
            .collect();
        if let Some(last) = stops.last_mut() {
            last.dwell_seconds = if shunting_trip.is_some() {
                SHUNTING_STAY_SECONDS
            } else {
                f64::INFINITY
            };
        }
        let mut run = TrainRun {
            way: Arc::new(dispatch.way_along(trip.path.clone())),
            profile: Arc::new(RunningProfile::new(
                trip,
                position.front_distance,
                &settings,
            )),
            stops: Arc::new(stops),
        };
        let planned = dispatch
            .dispatcher
            .plan(id, &run, position, start_seconds)?;
        // From now on this is its timetable.
        run.stops = Arc::new(
            run.stops
                .iter()
                .zip(&planned.departure_seconds)
                .map(|(stop, &seconds)| PlannedStop {
                    earliest_departure_seconds: seconds.is_finite().then_some(seconds),
                    ..stop.clone()
                })
                .collect(),
        );
        Some(FoundRun { run, planned })
    }

    /// The cheaper of both ways, see `PlannedTrain::either_way`.
    fn shortest_trip(
        &self,
        train: &PlannedTrain,
        request: &TripRequest,
        destinations: &[PlatformId],
    ) -> anyhow::Result<PlannedTrip> {
        let between: Vec<&str> = request
            .stations_between
            .iter()
            .map(String::as_str)
            .collect();
        let (next, needs_cab_change) = train.either_way(
            |standing| Trip::find_onwards(&self.track, &standing, destinations, &between),
            |next| next.trip.path.cost(&self.track),
        )?;
        let settings = RunningSettings {
            maximum_speed_kilometres_per_hour: request.maximum_speed_kilometres_per_hour,
            train_length: train.length(),
        };
        let times = plan(&next.trip, next.front_distance, &settings);
        Ok(PlannedTrip {
            trip: next.trip,
            front_distance: next.front_distance,
            needs_cab_change,
            times,
            maximum_speed_kilometres_per_hour: request.maximum_speed_kilometres_per_hour,
        })
    }
}

/// Moves the times of a trip alone on the line to those of its run among the others.
fn delay(plan: &mut PlannedTrip, found: &FoundRun, clock_seconds: f64) {
    let run_times = found
        .planned
        .arrival_seconds
        .iter()
        .zip(&found.planned.departure_seconds);
    let mut runs =
        run_times.map(|(arrival, departure)| (arrival - clock_seconds, *departure - clock_seconds));
    let mut late_seconds = 0.0;
    for time in &mut plan.times {
        if time.is_stop
            && let Some((arrival, departure)) = runs.next()
        {
            time.arrival_seconds = arrival;
            late_seconds = departure - time.departure_seconds;
            if departure.is_finite() {
                time.departure_seconds = departure;
            } else {
                time.departure_seconds = arrival;
            }
        } else {
            time.arrival_seconds += late_seconds;
            time.departure_seconds += late_seconds;
        }
    }
}
