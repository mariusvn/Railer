//! A single Z 27500 with its detailed simulation on a straight track.

#![allow(dead_code)]

use std::path::Path as FilePath;

use railer_sim::format::track::{SegmentId, TrackFile};
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::format::{parse, read_file};
use railer_sim::track::{Direction, Path, Track, TrackPosition};
use railer_sim::train::{DrivenBy, Handling, StartState, Train, TrainId, TrainStart, Vehicle};
use railer_sim::world::{STEP_SECONDS, World};

pub const TRAIN: TrainId = TrainId(1);
pub const START_DISTANCE: f64 = 20_000.0;

pub fn vehicle_file() -> VehicleFile {
    read_file(
        &FilePath::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../content/vehicles/z27500/vehicle.ron"),
    )
    .unwrap()
}

/// Ready trains are in easy handling, cold ones in manual. The speed is in metres per second.
pub fn world_of(file: &VehicleFile, per_mille: f64, state: StartState, speed: f64) -> World {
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
    let start = TrainStart {
        driven_by: DrivenBy::Player,
        state,
        handling: if state == StartState::Cold {
            Handling::Manual
        } else {
            Handling::Easy
        },
        speed,
        is_service_brake_applied: false,
    };
    let train = Train::with_simulations(path, START_DISTANCE, &[file], &start, &|_, start| {
        Ok(railer_z27500::create(&file.simple_settings(), start))
    })
    .unwrap();
    let mut world = World::new(track);
    world.trains.insert(TRAIN, train);
    world
}

pub fn world(state: StartState, speed: f64) -> World {
    world_of(&vehicle_file(), 0.0, state, speed)
}

pub fn vehicle(world: &World) -> &Vehicle {
    &world.trains[&TRAIN].vehicles[0]
}

pub fn set(world: &mut World, control: &str, position: f64) {
    let train = world.trains.get_mut(&TRAIN).unwrap();
    train.move_control(control, position).unwrap();
}

pub fn set_speed(world: &mut World, metres_per_second: f64) {
    world.trains.get_mut(&TRAIN).unwrap().vehicles[0].speed = metres_per_second;
}

pub fn position(world: &World, control: &str) -> f64 {
    world.trains[&TRAIN].position(control).unwrap()
}

pub fn run(world: &mut World, seconds: f64) {
    for _ in 0..(seconds / STEP_SECONDS).round() as u32 {
        world.step();
    }
}

/// The same, with the speed held.
pub fn run_at(world: &mut World, speed: f64, seconds: f64) {
    for _ in 0..(seconds / STEP_SECONDS).round() as u32 {
        set_speed(world, speed);
        world.step();
    }
}

pub fn press(world: &mut World, button: &str, seconds: f64) {
    set(world, button, 1.0);
    run(world, seconds);
    set(world, button, 0.0);
    run(world, STEP_SECONDS);
}

pub fn number(world: &World, value: &str) -> f64 {
    vehicle(world).number(value).unwrap()
}

pub fn flag(world: &World, value: &str) -> bool {
    vehicle(world).flag(value)
}
