//! The trip a train takes on from where it stands, the way it looks or the other one.

use anyhow::{Context, ensure};

use crate::format::track::PlatformId;
use crate::planning::{PlannedTrain, TripRequest};
use crate::timetable::PlatformTime;
use crate::track::Path;
use crate::train::{Handling, Train, TrainId, is_same_place};
use crate::trip::{ShuntingEnd, ShuntingPlace, Trip, WayToPlace};
use crate::world::World;

/// Between the buffers and the end of a trip that goes to couple.
pub(crate) const COUPLING_GAP: f64 = 1.0;
/// Kilometres per hour, on sight, up to the end of a shunting trip.
const ON_SIGHT_SPEED: f64 = 30.0;
/// Metres before the end where this limit starts when no signal is left to obey.
const ON_SIGHT_LENGTH: f64 = 500.0;

pub struct PlannedTrip {
    pub trip: Trip,
    /// Of the front of the train, along the path of the trip.
    pub front_distance: f64,
    pub needs_cab_change: bool,
    pub times: Vec<PlatformTime>,
    pub(crate) maximum_speed_kilometres_per_hour: f64,
}

impl World {
    /// To the platform that can be reached first when the line has a dispatcher, to the nearest one
    /// otherwise.
    pub fn plan_next_trip(
        &self,
        id: TrainId,
        destinations: &[PlatformId],
        stations_between: &[&str],
        maximum_speed_kilometres_per_hour: f64,
    ) -> anyhow::Result<PlannedTrip> {
        let train = self.trains.get(&id).context("there is no such train")?;
        self.planning().next_trip(
            &PlannedTrain::of(id, train),
            &TripRequest {
                destinations: destinations.to_vec(),
                stations_between: stations_between
                    .iter()
                    .map(|&station| station.to_owned())
                    .collect(),
                maximum_speed_kilometres_per_hour,
                start_seconds: self.clock_seconds(),
            },
        )
    }

    /// To a place without a platform, up to the wagons that stand there if any. It may need the
    /// other cab, like `plan_next_trip`, and never turns back on the way.
    pub fn plan_shunting(
        &self,
        id: TrainId,
        place: &ShuntingPlace,
        maximum_speed_kilometres_per_hour: f64,
    ) -> anyhow::Result<PlannedTrip> {
        let train = self.trains.get(&id).context("there is no such train")?;
        let planned_train = PlannedTrain::of(id, train);
        let (way, needs_cab_change) = planned_train.either_way(
            |standing| Trip::way_to_place(&self.track, &standing, &[], place),
            |way| way.path.cost(&self.track),
        )?;
        let end = self.shunting_end(id, &way, planned_train.length())?;
        Ok(self.shunting_plan(
            way,
            end,
            needs_cab_change,
            maximum_speed_kilometres_per_hour,
        ))
    }

    pub(crate) fn shunting_plan(
        &self,
        way: WayToPlace,
        end: ShuntingEnd,
        needs_cab_change: bool,
        maximum_speed_kilometres_per_hour: f64,
    ) -> PlannedTrip {
        let mut trip = Trip::shunting_along(&self.track, way.path, end);

        let mut distance = way.front_distance;
        let mut last_signal = None;
        while let Some((_, metres)) = self.signalling.next_signal(&trip.path, distance)
            && distance + metres < end.end_distance
        {
            last_signal = Some(distance + metres);
            // Past it, whatever the rounding.
            distance += metres + 0.01;
        }
        let slow_from = last_signal.unwrap_or(end.end_distance - ON_SIGHT_LENGTH);
        trip.limit_from(slow_from, ON_SIGHT_SPEED);

        PlannedTrip {
            trip,
            front_distance: way.front_distance,
            needs_cab_change,
            times: Vec::new(),
            maximum_speed_kilometres_per_hour,
        }
    }

    fn shunting_end(
        &self,
        id: TrainId,
        way: &WayToPlace,
        train_length: f64,
    ) -> anyhow::Result<ShuntingEnd> {
        let mut nearest: Option<(f64, TrainId)> = None;
        for (distance, other_id, other) in self.trains_on_way(id, way) {
            ensure!(!other.has_driver(), "a train with a driver stands there");
            if nearest.is_none_or(|(known, _)| distance < known) {
                nearest = Some((distance, other_id));
            }
        }
        let end_distance = match nearest {
            Some((distance, _)) => distance - COUPLING_GAP,
            None => {
                ensure!(
                    train_length <= way.far_distance - way.near_distance,
                    "the train is longer than this siding"
                );
                way.far_distance
            }
        };
        ensure!(
            end_distance > way.front_distance + 1.0,
            "the train is there already"
        );
        Ok(ShuntingEnd {
            end_distance,
            joins: nearest.map(|(_, other)| other),
        })
    }

    /// The other trains that stand on the last segment of the way, ahead and before the far end of
    /// the place, each with the distance of its nearest point.
    pub(crate) fn trains_on_way<'a>(
        &'a self,
        id: TrainId,
        way: &'a WayToPlace,
    ) -> impl Iterator<Item = (f64, TrainId, &'a Train)> {
        let last_start = way
            .path
            .segments_between(way.path.length(), way.path.length())
            .last()
            .map_or(0.0, |(_, start_distance)| start_distance);
        let from_distance = way.front_distance.max(last_start);
        self.trains
            .iter()
            .filter(move |&(&other_id, _)| other_id != id)
            .filter_map(move |(&other_id, other)| {
                let distance =
                    self.distance_on_path(other, &way.path, from_distance, way.far_distance)?;
                Some((distance, other_id, other))
            })
    }

    /// Along the path, the nearest point of a train that has a part between these two distances.
    pub(crate) fn distance_on_path(
        &self,
        other: &Train,
        path: &Path,
        from_distance: f64,
        to_distance: f64,
    ) -> Option<f64> {
        let front = other.vehicles.first()?.front_distance;
        let last_vehicle = other.vehicles.last()?;
        let rear = last_vehicle.front_distance - last_vehicle.shape.length;
        path.segments_between(from_distance, to_distance)
            .flat_map(|(on_path, segment_start)| {
                other
                    .body_path()
                    .segments_between(rear, front)
                    .filter(move |(step, _)| step.segment == on_path.segment)
                    .filter_map(move |(step, start_distance)| {
                        let length = self.track.segment(step.segment)?.length();
                        let from = (rear - start_distance).clamp(0.0, length);
                        let to = (front - start_distance).clamp(0.0, length);
                        // From the entrance of the segment, as the path runs it.
                        let (near, far) = if step.direction == on_path.direction {
                            (from, to)
                        } else {
                            (length - to, length - from)
                        };
                        let (near, far) = (segment_start + near, segment_start + far);
                        (from < to && far > from_distance && near < to_distance).then_some(near)
                    })
            })
            .min_by(f64::total_cmp)
    }

    /// Changes the cab first when the trip needs it. Nothing changes when it is refused.
    pub fn start_next_trip(
        &mut self,
        id: TrainId,
        plan: PlannedTrip,
        handling: Handling,
    ) -> anyhow::Result<()> {
        let start_seconds = self.clock_seconds();
        self.start_next_trip_from(id, plan, handling, start_seconds)
    }

    /// The same, for a train that leaves later, in seconds of the clock.
    pub fn start_next_trip_from(
        &mut self,
        id: TrainId,
        plan: PlannedTrip,
        handling: Handling,
        start_seconds: f64,
    ) -> anyhow::Result<()> {
        let train = self.trains.get(&id).context("there is no such train")?;
        let path = train.travel_path();
        // Checked before the change of cab: afterwards it is too late to refuse.
        let is_in_place = if plan.needs_cab_change {
            is_same_place(
                &self.track,
                (&path.reversed(), path.length() - train.rear_distance()),
                (&plan.trip.path, plan.front_distance),
            )
        } else {
            is_same_place(
                &self.track,
                (path, train.front_distance()),
                (&plan.trip.path, plan.front_distance),
            )
        };
        ensure!(
            is_in_place,
            "the train has moved since this trip was planned"
        );
        // The other trains went on since it was planned.
        let found = if self.signalling.is_dispatching() {
            let train = PlannedTrain::of(id, train);
            let found = self.planning().run_of(&train, &plan, start_seconds);
            Some(found.context("other trains now hold the way or the platform")?)
        } else {
            None
        };
        if plan.needs_cab_change {
            self.change_cab(id, handling)?;
        }
        self.give_trip(id, plan.trip, plan.front_distance)?;
        if let Some(found) = found {
            self.give_run(id, found, Some(start_seconds));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path as FilePath;

    use super::*;
    use crate::format::read_file;
    use crate::format::vehicle::VehicleFile;
    use crate::track::Track;
    use crate::train::{DrivenBy, StartState, Train, TrainStart};
    use crate::trip::PlatformCall;

    #[test]
    fn the_way_back_needs_the_other_cab() {
        let content = FilePath::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let track_file = read_file(&content.join("routes/vic_mireval_sete/track.ron")).unwrap();
        let mut world = World::new(Track::new(&track_file).unwrap());
        let vehicle: VehicleFile = read_file(&content.join("vehicles/z27500/vehicle.ron")).unwrap();
        // From Vic-Mireval to Frontignan, to stand there.
        let trip = [3, 4]
            .into_iter()
            .find_map(|frontignan| {
                let calls = [2, frontignan].map(|platform| PlatformCall {
                    platform: PlatformId(platform),
                    is_stop: true,
                });
                Trip::find(&world.track, &calls, vehicle.shape.length).ok()
            })
            .unwrap();
        let start = TrainStart {
            driven_by: DrivenBy::Player,
            state: StartState::Ready,
            handling: Handling::Easy,
            speed: 0.0,
            is_service_brake_applied: true,
        };
        let front_distance = trip.stops.last().unwrap().end_distance - 2.0;
        let train = Train::new(trip.path.clone(), front_distance, &[&vehicle], &start).unwrap();
        world.trains.insert(TrainId(1), train);

        let plan_to = |destinations: &[u32]| {
            let destinations: Vec<_> = destinations.iter().copied().map(PlatformId).collect();
            world
                .plan_next_trip(TrainId(1), &destinations, &[], 160.0)
                .unwrap()
        };
        let (to_sete, to_vic_mireval) = (plan_to(&[5, 6, 7, 8]), plan_to(&[1, 2]));
        assert_ne!(to_sete.needs_cab_change, to_vic_mireval.needs_cab_change);
        for plan in [to_sete, to_vic_mireval] {
            assert!(!plan.times.is_empty());
            assert!(
                plan.times
                    .is_sorted_by(|a, b| a.arrival_seconds < b.arrival_seconds)
            );
        }
    }
}
