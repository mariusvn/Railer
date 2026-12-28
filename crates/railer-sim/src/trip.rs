//! A trip: from one platform to another, by way of chosen platforms.

use anyhow::{Context, ensure};

use crate::format::track::PlatformId;
use crate::track::{Direction, Path, PathPlatform, PathSection, Track, TrackPosition};

/// Between the front of the train and the end of the platform, when it starts.
const START_MARGIN: f64 = 2.0;
/// Between the front of a train and a stop signal inside the platform. Estimated.
const SIGNAL_MARGIN: f64 = 5.0;
/// Track kept past the last platform, for a train that stops too late.
const OVERRUN_LENGTH: f64 = 1000.0;

/// A platform the train goes along.
#[derive(Clone, Copy, Debug)]
pub struct PlatformCall {
    pub platform: PlatformId,
    pub is_stop: bool,
}

pub struct Trip {
    pub path: Path,
    /// The origin first, the destination last. Empty when the train only follows a path. A stop ends
    /// before a stop signal that stands inside its platform, when the train has room there.
    pub stops: Vec<PathPlatform>,
    /// All those along the path, stops or not. Stops end at the same place as in `stops`.
    pub platforms: Vec<PathPlatform>,
    pub speed_limits: Vec<PathSection<Option<f64>>>,
    pub gradients: Vec<PathSection<f64>>,
}

/// A lower limit further on.
#[derive(Clone, Copy, Debug)]
pub struct LowerLimit {
    pub start_distance: f64,
    pub kilometres_per_hour: f64,
}

/// Where a train stands along the platform of one of its stops.
#[derive(Clone, Copy, Debug)]
pub struct StopAssessment {
    /// In `Trip::stops`.
    pub stop_index: usize,
    /// Metres left between the front of the train and the end of the stop. Negative past it.
    pub distance_to_end: f64,
    pub is_whole_train_at_platform: bool,
}

impl Trip {
    /// Without any stop.
    pub fn along(track: &Track, path: Path) -> Self {
        Self {
            stops: Vec::new(),
            platforms: path.platforms(track),
            speed_limits: path.speed_limits(track),
            gradients: path.gradients(track),
            path,
        }
    }

    /// The shortest way along these platforms, in this order. The first and the last ones are stops.
    pub fn find(track: &Track, calls: &[PlatformCall], train_length: f64) -> anyhow::Result<Self> {
        ensure!(
            calls.len() >= 2,
            "expected an origin and a destination platform"
        );
        let positions = calls
            .iter()
            .map(|call| {
                let platform = track
                    .platform(call.platform)
                    .with_context(|| format!("platform {} does not exist", call.platform.0))?;
                Ok(TrackPosition {
                    segment: platform.segment,
                    distance: (platform.start_distance + platform.end_distance) / 2.0,
                })
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let find_path = |direction| Path::find(track, positions[0], direction, &positions[1..]);
        let mut path = match (
            find_path(Direction::Forward),
            find_path(Direction::Backward),
        ) {
            (Ok(forward), Ok(backward)) if backward.length() < forward.length() => backward,
            (Ok(path), _) | (Err(_), Ok(path)) => path,
            (Err(error), Err(_)) => return Err(error),
        };

        let mut met_platforms = path.platforms(track).into_iter();
        let mut stops = Vec::new();
        for (index, call) in calls.iter().enumerate() {
            let met = met_platforms
                .find(|met| met.platform == call.platform)
                .with_context(|| format!("platform {} is not on the way", call.platform.0))?;
            if call.is_stop || index == 0 || index == calls.len() - 1 {
                stops.push(met);
            }
        }

        let protected_stops = path.protected_stops(track);
        for stop in &mut stops {
            let first_place = stop.start_distance + train_length + SIGNAL_MARGIN;
            if let Some(signal_distance) = protected_stops
                .iter()
                .copied()
                .filter(|distance| (first_place..=stop.end_distance).contains(distance))
                .max_by(f64::total_cmp)
            {
                stop.end_distance = signal_distance - SIGNAL_MARGIN;
            }
        }

        let missing_length = train_length + START_MARGIN - stops[0].end_distance;
        let added_length = path.extend_behind(track, missing_length);
        path.extend_ahead(track, OVERRUN_LENGTH);
        for stop in &mut stops {
            stop.start_distance += added_length;
            stop.end_distance += added_length;
        }
        ensure!(
            added_length >= missing_length,
            "the train is {train_length:.0} m long, and only {:.0} m of track lead to the end of the first platform",
            stops[0].end_distance
        );
        path.destination = stops.last().map(|last| last.end_distance);
        let mut trip = Self::along(track, path);
        for stop in &stops {
            for platform in &mut trip.platforms {
                if platform.platform == stop.platform
                    && (platform.start_distance - stop.start_distance).abs() < 1.0
                {
                    platform.end_distance = stop.end_distance;
                }
            }
        }
        trip.stops = stops;
        Ok(trip)
    }

    /// Where the front of the train stands at the start.
    pub fn start_distance(&self) -> Option<f64> {
        self.stops
            .first()
            .map(|origin| origin.end_distance - START_MARGIN)
    }

    /// The lowest limit under a train: a higher one only counts once its rear has passed.
    pub fn speed_limit(&self, rear_distance: f64, front_distance: f64) -> Option<f64> {
        self.speed_limits
            .iter()
            .filter(|section| {
                section.start_distance <= front_distance && section.end_distance > rear_distance
            })
            .filter_map(|section| section.value)
            .min_by(f64::total_cmp)
    }

    /// The next limit below the given one.
    pub fn lower_limit_ahead(
        &self,
        front_distance: f64,
        kilometres_per_hour: f64,
    ) -> Option<LowerLimit> {
        self.speed_limits
            .iter()
            .filter(|section| section.start_distance > front_distance)
            .find_map(|section| {
                let limit = section.value.filter(|limit| *limit < kilometres_per_hour)?;
                Some(LowerLimit {
                    start_distance: section.start_distance,
                    kilometres_per_hour: limit,
                })
            })
    }

    /// The first stop after the origin whose end is still ahead.
    pub fn next_stop(&self, front_distance: f64) -> Option<&PathPlatform> {
        self.stops
            .iter()
            .skip(1)
            .find(|stop| stop.end_distance > front_distance)
    }

    /// For a train that stands still.
    pub fn assess_stop(&self, rear_distance: f64, front_distance: f64) -> Option<StopAssessment> {
        let (stop_index, stop) = self.stops.iter().enumerate().find(|(_, stop)| {
            stop.start_distance < front_distance && rear_distance < stop.end_distance
        })?;
        Some(StopAssessment {
            stop_index,
            distance_to_end: stop.end_distance - front_distance,
            is_whole_train_at_platform: stop.start_distance <= rear_distance
                && front_distance <= stop.end_distance,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path as FilePath;

    use super::*;
    use crate::format::read_file;
    use crate::format::track::{SegmentId, Side};
    use crate::format::vehicle::VehicleFile;
    use crate::train::{
        BrakeHandle, DoorState, DrivenBy, DriverControls, Handling, Reverser, StartState, Train,
        TrainId, TrainStart,
    };
    use crate::world::World;
    use railer_train::names::controls;

    const WEST_END: u32 = 1;
    const LOOP_TRACK_1: u32 = 2;
    const LOOP_TRACK_2: u32 = 3;
    const EAST_END: u32 = 4;
    const TRAIN_LENGTH: f64 = 72.8;

    fn content(path: &str) -> std::path::PathBuf {
        FilePath::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../content")
            .join(path)
    }

    fn test_track() -> Track {
        Track::new(&read_file(&content("routes/test_route/track.ron")).unwrap()).unwrap()
    }

    fn trip(track: &Track, platforms: &[u32], train_length: f64) -> anyhow::Result<Trip> {
        let calls: Vec<PlatformCall> = platforms
            .iter()
            .map(|&platform| PlatformCall {
                platform: PlatformId(platform),
                is_stop: true,
            })
            .collect();
        Trip::find(track, &calls, train_length)
    }

    #[test]
    fn a_trip_goes_through_the_chosen_branch() {
        let track = test_track();
        for (platforms, chosen_branch) in [
            ([WEST_END, LOOP_TRACK_1, EAST_END], 2),
            ([WEST_END, LOOP_TRACK_2, EAST_END], 3),
            ([EAST_END, LOOP_TRACK_2, WEST_END], 3),
        ] {
            let trip = trip(&track, &platforms, TRAIN_LENGTH).unwrap();
            let is_met = |segment| {
                trip.path
                    .segments()
                    .any(|step| step.segment == SegmentId(segment))
            };
            assert!(is_met(chosen_branch) && !is_met(5 - chosen_branch));
            assert_eq!(trip.stops.len(), 3);
            assert!(trip.stops.is_sorted_by_key(|stop| stop.end_distance));
            assert!(trip.start_distance().unwrap() >= TRAIN_LENGTH);
        }

        // The platform of track 1 stands on the left when going east, so on the right coming back.
        let side = |platforms: &[u32]| trip(&track, platforms, TRAIN_LENGTH).unwrap().stops[1].side;
        assert_eq!(side(&[WEST_END, LOOP_TRACK_1, EAST_END]), Side::Left);
        assert_eq!(side(&[EAST_END, LOOP_TRACK_1, WEST_END]), Side::Right);

        // A long train cannot leave from the end of the line, but the loop has enough track behind.
        assert!(trip(&track, &[WEST_END, EAST_END], 634.4).is_err());
        let long_trip = trip(&track, &[LOOP_TRACK_1, EAST_END], 634.4).unwrap();
        assert!(long_trip.start_distance().unwrap() >= 634.4);
    }

    #[test]
    fn a_higher_limit_waits_for_the_rear_of_the_train() {
        let track = test_track();
        let trip = trip(&track, &[WEST_END, LOOP_TRACK_2, EAST_END], TRAIN_LENGTH).unwrap();
        // 40 km/h in the diverging branch, from 300 to 700 m, then 100 km/h up to 1160 m.
        let limit = |front: f64| trip.speed_limit(front - TRAIN_LENGTH, front);
        assert_eq!(limit(299.0), None);
        assert_eq!(limit(301.0), Some(40.0));
        assert_eq!(limit(700.0 + TRAIN_LENGTH - 1.0), Some(40.0));
        assert_eq!(limit(700.0 + TRAIN_LENGTH + 1.0), Some(100.0));
        assert_eq!(limit(1160.0 + TRAIN_LENGTH + 1.0), None);
        let lower_limit = trip.lower_limit_ahead(200.0, 160.0).unwrap();
        assert_eq!(lower_limit.kilometres_per_hour, 40.0);
        assert!((lower_limit.start_distance - 300.0).abs() < 1e-6);
    }

    #[test]
    fn doors_refuse_to_open_at_speed_and_hold_the_train() {
        let track = test_track();
        let trip = trip(&track, &[WEST_END, EAST_END], TRAIN_LENGTH).unwrap();
        let vehicle: VehicleFile = read_file(&content("vehicles/z27500/vehicle.ron")).unwrap();
        let mut world = World::new(track);
        let id = TrainId(1);
        let mut train = Train::new(
            trip.path.clone(),
            trip.start_distance().unwrap(),
            &[&vehicle],
            &TrainStart {
                driven_by: DrivenBy::Player,
                state: StartState::Cold,
                handling: Handling::Manual,
                speed: 0.0,
                is_service_brake_applied: false,
            },
        )
        .unwrap();
        let driving = DriverControls {
            power: 1.0,
            brake: BrakeHandle::Release,
            reverser: Reverser::Forward,
            pantograph_raised: true,
            line_breaker_closed: true,
            ..Default::default()
        };
        train.set_controls(&driving).unwrap();
        train.move_control(controls::DOORS_LEFT, 1.0).unwrap();
        world.trains.insert(id, train);

        let run = |world: &mut World, seconds: u32| {
            for _ in 0..seconds * 100 {
                world.step();
            }
        };
        run(&mut world, 1);
        assert_eq!(
            world.trains[&id].door_state(Side::Left),
            Some(DoorState::Opening)
        );
        run(&mut world, 20);
        let train = world.trains.get_mut(&id).unwrap();
        assert_eq!(train.door_state(Side::Left), Some(DoorState::Open));
        assert_eq!(train.speed(), 0.0);
        let assessment = trip
            .assess_stop(train.rear_distance(), train.front_distance())
            .unwrap();
        assert_eq!(assessment.stop_index, 0);
        assert!((assessment.distance_to_end - START_MARGIN).abs() < 0.01);

        train.move_control(controls::DOORS_LEFT, 0.0).unwrap();
        run(&mut world, 30);
        let train = world.trains.get_mut(&id).unwrap();
        assert!(train.speed() > 5.0 / 3.6, "{}", train.speed());
        train.move_control(controls::DOORS_RIGHT, 1.0).unwrap();
        run(&mut world, 1);
        let train = world.trains.get_mut(&id).unwrap();
        assert_eq!(train.door_state(Side::Right), Some(DoorState::Closed));
        assert!(train.take_refusal().is_some());
    }
}
