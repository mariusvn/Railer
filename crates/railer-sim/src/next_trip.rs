//! The trip a train takes on from where it stands, the way it looks or the other one.

use anyhow::{Context, ensure};

use crate::format::track::PlatformId;
use crate::timetable::{PlatformTime, RunningSettings, plan};
use crate::train::{Handling, TrainId, is_same_place};
use crate::trip::{StandingTrain, Trip};
use crate::world::World;

pub struct PlannedTrip {
    pub trip: Trip,
    /// Of the front of the train, along the path of the trip.
    pub front_distance: f64,
    pub needs_cab_change: bool,
    pub times: Vec<PlatformTime>,
}

impl World {
    /// Looks both ways from where the train stands and takes the cheaper one; the present direction
    /// when they are equal.
    pub fn plan_next_trip(
        &self,
        id: TrainId,
        destinations: &[PlatformId],
        stations_between: &[&str],
        maximum_speed_kilometres_per_hour: f64,
    ) -> anyhow::Result<PlannedTrip> {
        let train = self.trains.get(&id).context("there is no such train")?;
        let path = train.travel_path();
        let (front_distance, rear_distance) = (train.front_distance(), train.rear_distance());
        let reversed = path.reversed();
        let find =
            |standing| Trip::find_onwards(&self.track, &standing, destinations, stations_between);
        let ahead = find(StandingTrain {
            path,
            rear_distance,
            front_distance,
        });
        let back = find(StandingTrain {
            path: &reversed,
            rear_distance: path.length() - front_distance,
            front_distance: path.length() - rear_distance,
        });
        let has_other_cab = train.has_other_cab();
        let (next, needs_cab_change) = match (ahead, back) {
            (Ok(ahead), Ok(back))
                if has_other_cab
                    && back.trip.path.cost(&self.track) < ahead.trip.path.cost(&self.track) =>
            {
                (back, true)
            }
            (Ok(ahead), _) => (ahead, false),
            (Err(_), Ok(back)) => {
                ensure!(has_other_cab, "this train has no cab at its other end");
                (back, true)
            }
            (Err(error), Err(_)) => return Err(error),
        };
        let settings = RunningSettings {
            maximum_speed_kilometres_per_hour,
            train_length: train.length(),
        };
        let times = plan(&next.trip, next.front_distance, &settings);
        Ok(PlannedTrip {
            trip: next.trip,
            front_distance: next.front_distance,
            needs_cab_change,
            times,
        })
    }

    /// Changes the cab first when the trip needs it. Nothing changes when it is refused.
    pub fn start_next_trip(
        &mut self,
        id: TrainId,
        plan: PlannedTrip,
        handling: Handling,
    ) -> anyhow::Result<()> {
        if plan.needs_cab_change {
            // Checked before the change: afterwards it is too late to refuse.
            let train = self.trains.get(&id).context("there is no such train")?;
            let path = train.travel_path();
            ensure!(
                is_same_place(
                    &self.track,
                    (&path.reversed(), path.length() - train.rear_distance()),
                    (&plan.trip.path, plan.front_distance)
                ),
                "the train has moved since this trip was planned"
            );
            self.change_cab(id, handling)?;
        }
        self.give_trip(id, plan.trip, plan.front_distance)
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
