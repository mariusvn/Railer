use std::path::Path as FilePath;

use railer_sim::format::track::{SegmentId, TrackFile};
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::format::{parse, read_file};
use railer_sim::track::{Direction, Path, Track, TrackPosition};
use railer_sim::train::{DrivenBy, Handling, StartState, Train, TrainId, TrainStart};
use railer_sim::world::World;

pub const START_DISTANCE: f64 = 20_000.0;

const TRAIN: TrainId = TrainId(1);

pub fn vehicle_file(name: &str) -> VehicleFile {
    let vehicles = FilePath::new(env!("CARGO_MANIFEST_DIR")).join("../../content/vehicles");
    read_file(&vehicles.join(name).join("vehicle.ron")).unwrap()
}

/// A single train standing still and switched off, in the middle of 40 km of straight track.
#[allow(dead_code)]
pub fn world_with_train(per_mille: f64, vehicle_files: &[&VehicleFile]) -> World {
    world_with_start(per_mille, vehicle_files, StartState::Cold, 0.0)
}

/// The same, with the speed in metres per second.
pub fn world_with_start(
    per_mille: f64,
    vehicle_files: &[&VehicleFile],
    state: StartState,
    speed: f64,
) -> World {
    let track_file: TrackFile = parse(&format!(
        "(
            version: 1,
            segments: [(
                id: 1,
                start: (east: 0, north: 0, height: 0, heading_degrees: 0),
                layout: [Straight(length: 40000)],
                profile: [Gradient(length: 40000, per_mille: {per_mille})],
            )],
            nodes: [(id: 1, kind: TrackEnd(Start(1))), (id: 2, kind: TrackEnd(End(1)))],
        )"
    ))
    .unwrap();
    let track = Track::new(&track_file).unwrap();
    let origin = TrackPosition {
        segment: SegmentId(1),
        distance: 0.0,
    };
    let path = Path::find(&track, origin, Direction::Forward, &[]).unwrap();
    // A cold train must not move anything by itself: the tests set its controls.
    let handling = if state == StartState::Cold {
        Handling::Manual
    } else {
        Handling::Easy
    };
    let start = TrainStart {
        driven_by: DrivenBy::Player,
        state,
        handling,
        speed,
        is_service_brake_applied: false,
    };
    let train = Train::new(path, START_DISTANCE, vehicle_files, &start).unwrap();
    let mut world = World::new(track);
    world.trains.insert(TRAIN, train);
    world
}

pub fn train(world: &World) -> &Train {
    &world.trains[&TRAIN]
}

pub fn train_mut(world: &mut World) -> &mut Train {
    world.trains.get_mut(&TRAIN).unwrap()
}
