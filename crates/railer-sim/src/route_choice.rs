//! Whether a train can go in one go to any point of a track, and by which trip.

use anyhow::{Context, anyhow, ensure};

use crate::format::track::SegmentId;
use crate::next_trip::{COUPLING_GAP, PlannedTrip};
use crate::planning::PlannedTrain;
use crate::track::{Direction, Path, TrackPosition};
use crate::train::{Train, TrainId};
use crate::trip::{ShuntingEnd, ShuntingPlace, Trip};
use crate::world::{STANDSTILL_SPEED, World};

/// Metres kept between a switch and the rear of a train that stops past it.
const SWITCH_CLEARANCE: f64 = 10.0;
/// Metres kept before the end of the track.
const END_OF_TRACK_MARGIN: f64 = 5.0;
/// A run that starts later than this, in seconds, is held by another train.
const LONGEST_FREE_WAIT_SECONDS: f64 = 30.0;

pub struct RouteChoice {
    pub plan: PlannedTrip,
    /// Along the path of the trip, where the front stops.
    pub end_distance: f64,
    /// From where the front is now (after the cab change, if one is needed).
    pub metres: f64,
    /// The rear would still stand on a switch at the end.
    pub is_rear_on_switch: bool,
    /// The train without a driver that it would come up to.
    pub joins: Option<TrainId>,
    /// As the other trains run now. Missing without a dispatcher, or when nobody knows.
    pub expected: Option<ExpectedRun>,
}

#[derive(Clone, Copy, Debug)]
pub struct ExpectedRun {
    /// Of the clock.
    pub arrival_seconds: f64,
    /// Lost behind other trains, at the start and on the way.
    pub wait_seconds: f64,
}

pub enum RouteAnswer {
    Free(RouteChoice),
    /// There is a way, but another train holds it for now. `free_at_seconds` is of the clock.
    Held {
        choice: RouteChoice,
        by: Option<TrainId>,
        free_at_seconds: Option<f64>,
    },
    /// The reason is for the player, one short sentence without a final period.
    Impossible {
        reason: String,
    },
}

impl World {
    /// Either way from where the train stands, through the waypoints in order, with a cab change if
    /// needed, never with a turn back.
    pub fn route_to_point(
        &self,
        id: TrainId,
        waypoints: &[TrackPosition],
        target: TrackPosition,
        maximum_speed_kilometres_per_hour: f64,
    ) -> RouteAnswer {
        self.choose_route(id, waypoints, target, maximum_speed_kilometres_per_hour)
            .unwrap_or_else(|error| {
                let mut reason = error.to_string();
                if let Some(first) = reason.get_mut(..1) {
                    first.make_ascii_uppercase();
                }
                RouteAnswer::Impossible { reason }
            })
    }

    fn choose_route(
        &self,
        id: TrainId,
        waypoints: &[TrackPosition],
        target: TrackPosition,
        maximum_speed_kilometres_per_hour: f64,
    ) -> anyhow::Result<RouteAnswer> {
        let train = self.trains.get(&id).context("there is no such train")?;
        ensure!(is_standing(train), "stop the train first");
        let segment_length = self
            .track
            .segment(target.segment)
            .context("there is no track there")?
            .length();
        let distance = target.distance.clamp(0.0, segment_length);
        ensure!(
            !is_under(train, target.segment, distance, segment_length),
            "the train is there already"
        );

        let planned_train = PlannedTrain::of(id, train);
        let place = ShuntingPlace {
            segment: target.segment,
            start_distance: distance,
            end_distance: distance,
        };
        let (way, needs_cab_change) = planned_train.either_way(
            |standing| {
                Trip::way_to_place(&self.track, &standing, waypoints, &place)
                    .map_err(|_| anyhow!("needs a turn back: go past the switches first"))
            },
            |way| way.path.cost(&self.track),
        )?;
        let front_distance = way.front_distance;
        let mut end_distance = way.far_distance;
        ensure!(
            end_distance - front_distance >= 1.0,
            "the train is there already"
        );
        let length = planned_train.length();
        // Past the end of the way, as far as the end may be moved.
        let mut path = way.path.clone();
        path.extend_ahead(&self.track, length + SWITCH_CLEARANCE + END_OF_TRACK_MARGIN);

        // A train with a driver that moves will be gone: the dispatcher knows when.
        let blocker = self
            .trains_on_way(id, &way)
            .filter(|(_, _, other)| !other.has_driver() || is_standing(other))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let (mut joins, mut holder) = (None, None);
        if let Some((distance, other_id, other)) = blocker {
            end_distance = distance - COUPLING_GAP;
            if other.has_driver() {
                holder = Some(other_id);
                ensure!(
                    end_distance - front_distance >= 1.0,
                    "another train stands there"
                );
            } else {
                joins = Some(other_id);
                ensure!(
                    end_distance - front_distance >= 1.0,
                    "the train is there already"
                );
            }
        } else {
            end_distance = end_distance.min(path.length() - END_OF_TRACK_MARGIN);
            if let Some(switch) = self
                .switch_distances(&path, end_distance - length, end_distance)
                .last()
            {
                let moved = switch + SWITCH_CLEARANCE + length;
                let is_clear = moved <= path.length() - END_OF_TRACK_MARGIN
                    && self
                        .switch_distances(&path, end_distance - 0.01, moved)
                        .next()
                        .is_none()
                    && self
                        .trains
                        .iter()
                        .filter(|&(&other_id, _)| other_id != id)
                        .all(|(_, other)| {
                            let to_distance = moved + COUPLING_GAP;
                            self.distance_on_path(other, &path, end_distance, to_distance)
                                .is_none()
                        });
                if is_clear {
                    end_distance = moved;
                }
            }
            ensure!(
                end_distance - front_distance >= 1.0,
                "the train is there already"
            );
        }
        let is_rear_on_switch = self
            .switch_distances(&path, end_distance - length, end_distance)
            .next()
            .is_some();

        let end = ShuntingEnd {
            end_distance,
            joins,
        };
        let plan = self.shunting_plan(
            way,
            end,
            needs_cab_change,
            maximum_speed_kilometres_per_hour,
        );
        let mut choice = RouteChoice {
            plan,
            end_distance,
            metres: end_distance - front_distance,
            is_rear_on_switch,
            joins,
            expected: None,
        };
        if holder.is_some() {
            return Ok(RouteAnswer::Held {
                choice,
                by: holder,
                free_at_seconds: None,
            });
        }
        let planning = self.planning();
        let Some(dispatch) = &planning.dispatch else {
            return Ok(RouteAnswer::Free(choice));
        };
        let now_seconds = self.clock_seconds();
        let found = planning.run_of(&planned_train, &choice.plan, now_seconds);
        choice.expected = found.as_ref().and_then(|found| {
            let arrival_seconds = *found.planned.arrival_seconds.last()?;
            let profile = &found.run.profile;
            let running_seconds =
                profile.seconds_at(end_distance) - profile.seconds_at(front_distance);
            Some(ExpectedRun {
                arrival_seconds,
                wait_seconds: arrival_seconds - now_seconds - running_seconds,
            })
        });
        let start_seconds = found.map(|found| found.planned.start_seconds);
        if start_seconds.is_some_and(|start| start <= now_seconds + LONGEST_FREE_WAIT_SECONDS) {
            return Ok(RouteAnswer::Free(choice));
        }
        let by = dispatch.dispatcher.first_other(
            id,
            joins,
            &dispatch.way_along(choice.plan.trip.path.clone()),
            front_distance,
            end_distance,
        );
        Ok(RouteAnswer::Held {
            choice,
            by,
            free_at_seconds: start_seconds,
        })
    }

    /// Of the switches of the path strictly between two distances, in order.
    fn switch_distances<'a>(
        &'a self,
        path: &'a Path,
        from_distance: f64,
        to_distance: f64,
    ) -> impl Iterator<Item = f64> + 'a {
        path.segments_between(from_distance, to_distance)
            .map(|(_, start_distance)| start_distance)
            .filter(move |&distance| distance > from_distance && distance < to_distance)
            .filter(move |&distance| {
                path.nodes_between(distance - 0.01, distance + 0.01)
                    .any(|node| self.track.node(node).is_some_and(|node| node.is_switch))
            })
    }
}

fn is_standing(train: &Train) -> bool {
    train
        .vehicles
        .iter()
        .all(|vehicle| vehicle.speed.abs() < STANDSTILL_SPEED)
}

fn is_under(train: &Train, segment: SegmentId, distance: f64, segment_length: f64) -> bool {
    let span = train.rear_distance()..=train.front_distance();
    train
        .travel_path()
        .segments_between(*span.start(), *span.end())
        .filter(|(step, _)| step.segment == segment)
        .any(|(step, start_distance)| {
            let travelled = match step.direction {
                Direction::Forward => distance,
                Direction::Backward => segment_length - distance,
            };
            span.contains(&(start_distance + travelled))
        })
}
