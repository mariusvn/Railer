//! Trains cut and joined, and those left without a driver.

mod common;

use std::path::Path as FilePath;

use glam::DVec3;
use railer_sim::format::read_file;
use railer_sim::format::track::SegmentId;
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::track::{Direction, Path, Track, TrackPosition};
use railer_sim::train::{DrivenBy, Handling, StartState, Train, TrainId, TrainStart};
use railer_sim::world::{STEP_SECONDS, World};

const TRAIN: TrainId = TrainId(1);
const WAGONS: TrainId = TrainId(2);
/// Where the front of the locomotive stands, along `yard_path`.
const JUNCTION: f64 = 1000.0;

fn yard() -> World {
    let content = FilePath::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let track_file = read_file(&content.join("routes/test_yard/track.ron")).unwrap();
    let rules = read_file(&content.join("signalling/france.ron")).unwrap();
    World::with_signalling(Track::new(&track_file).unwrap(), rules)
}

fn yard_path(world: &World) -> Path {
    let position = |distance| TrackPosition {
        segment: SegmentId(218),
        distance,
    };
    Path::find(
        &world.track,
        position(0.0),
        Direction::Forward,
        &[position(2500.0)],
    )
    .unwrap()
}

fn train(path: Path, front_distance: f64, vehicle_files: &[&VehicleFile]) -> Train {
    let start = TrainStart {
        driven_by: DrivenBy::Player,
        state: StartState::Ready,
        handling: Handling::Easy,
        speed: 0.0,
        is_service_brake_applied: true,
    };
    Train::new(path, front_distance, vehicle_files, &start).unwrap()
}

/// Of all the vehicles of the world.
fn middles(world: &World) -> Vec<DVec3> {
    world
        .trains
        .values()
        .flat_map(|train| {
            train.vehicles.iter().map(|vehicle| {
                let distance = vehicle.front_distance - vehicle.shape.length / 2.0;
                train.body_path().pose_at(&world.track, distance).position
            })
        })
        .collect()
}

fn assert_nothing_moved(before: &[DVec3], world: &World) {
    let after = middles(world);
    assert_eq!(before.len(), after.len());
    for place in before {
        assert!(after.iter().any(|other| other.distance(*place) < 0.05));
    }
}

fn run(world: &mut World, seconds: f64) {
    for _ in 0..(seconds / STEP_SECONDS) as u32 {
        world.step();
    }
}

#[test]
fn a_cut_then_joined_train_has_its_vehicles_at_the_same_places() {
    let mut world = yard();
    let locomotive = common::vehicle_file("bb26000");
    let wagon = common::vehicle_file("eaos_wagon");
    let path = yard_path(&world);
    let whole = train(path, JUNCTION, &[&locomotive, &wagon, &wagon]);
    world.trains.insert(TRAIN, whole);
    world.step();
    let before = middles(&world);

    world.uncouple(TRAIN, 0, WAGONS).unwrap();
    assert!(!world.trains[&WAGONS].has_driver());
    run(&mut world, 1.0);
    assert_eq!(world.coupling_candidate(TRAIN), Some(WAGONS));
    world.couple(TRAIN, WAGONS).unwrap();
    run(&mut world, 1.0);

    let joined = &world.trains[&TRAIN];
    assert_eq!(world.trains.len(), 1);
    assert_eq!(joined.vehicles.len(), 3);
    assert_eq!(joined.leading_vehicle_index(), 0);
    assert!(!joined.is_pushing());
    assert_nothing_moved(&before, &world);
}

#[test]
fn wagons_looking_the_other_way_are_coupled_without_moving() {
    let mut world = yard();
    let locomotive = common::vehicle_file("bb26000");
    let wagon = common::vehicle_file("eaos_wagon");
    let path = yard_path(&world);
    let turned_path = path.reversed();
    let turned_front = path.length() - JUNCTION;
    world
        .trains
        .insert(TRAIN, train(path, JUNCTION, &[&locomotive]));
    world.add_standing_train(WAGONS, train(turned_path, turned_front, &[&wagon, &wagon]));
    let before = middles(&world);

    world.couple(TRAIN, WAGONS).unwrap();
    assert_nothing_moved(&before, &world);
    run(&mut world, 1.0);
    assert_eq!(world.trains[&TRAIN].vehicles.len(), 3);
    // The wagons are ahead: the driver stays in the locomotive and pushes them.
    assert_eq!(world.trains[&TRAIN].leading_vehicle_index(), 2);
    assert!(world.trains[&TRAIN].is_pushing());
    assert_nothing_moved(&before, &world);
}

#[test]
fn a_cut_part_holds_on_a_gradient_while_the_locomotive_leaves() {
    let locomotive = common::vehicle_file("bb26000");
    let wagon = common::vehicle_file("eaos_wagon");
    // Steeper than anything of the test yard.
    let mut world = common::world_with_train(20.0, &[&locomotive, &wagon, &wagon]);
    world.uncouple(TRAIN, 0, WAGONS).unwrap();
    let wagons_front = world.trains[&WAGONS].vehicles[0].front_distance;
    let start = common::train(&world).vehicles[0].front_distance;

    for _ in 0..(60.0 / STEP_SECONDS) as u32 {
        common::train_mut(&mut world).vehicles[0].speed = 5.0;
        world.step();
    }
    let moved = world.trains[&WAGONS].vehicles[0].front_distance - wagons_front;
    assert!(moved.abs() < 0.1, "{moved}");
    assert!(common::train(&world).vehicles[0].front_distance > start + 100.0);
}

#[test]
fn a_train_without_a_driver_holds_nothing_ahead() {
    let mut world = yard();
    let wagon = common::vehicle_file("eaos_wagon");
    let path = yard_path(&world);
    world.add_standing_train(WAGONS, train(path, JUNCTION, &[&wagon]));
    run(&mut world, 1.0);
    assert!(!world.signalling.may_depart(WAGONS));
    assert!(world.signalling.routes().next().is_none());
}
