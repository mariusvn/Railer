//! A company on the test yard: its locomotive, left and boarded again.

use std::path::{Path as FilePath, PathBuf};

use railer_sim::format::read_file;
use railer_sim::format::track::SegmentId;
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::format::yard::YardFile;
use railer_sim::track::{Direction, Path, Track, TrackPosition};
use railer_sim::train::{DrivenBy, Handling, StartState, Train, TrainId, TrainStart};
use railer_sim::trip::ShuntingPlace;
use railer_sim::world::{STEP_SECONDS, World};

const PLAYER: TrainId = TrainId(1);

fn content(path: &str) -> PathBuf {
    FilePath::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(path)
}

fn run(world: &mut World, seconds: f64) {
    for _ in 0..(seconds / STEP_SECONDS) as u32 {
        world.step();
    }
}

#[test]
fn a_locomotive_is_left_in_the_depot_and_boarded_again() {
    let track_file = read_file(&content("routes/test_yard/track.ron")).unwrap();
    let rules = read_file(&content("signalling/france.ron")).unwrap();
    let mut world = World::with_signalling(Track::new(&track_file).unwrap(), rules);
    let yard: YardFile = read_file(&content("routes/test_yard/yard.ron")).unwrap();
    let locomotive: VehicleFile = read_file(&content("vehicles/bb26000/vehicle.ron")).unwrap();
    let position = |distance| TrackPosition {
        segment: SegmentId(238),
        distance,
    };
    let path = Path::find(
        &world.track,
        position(0.0),
        Direction::Forward,
        &[position(700.0)],
    )
    .unwrap();
    let start = TrainStart {
        driven_by: DrivenBy::Player,
        state: StartState::Ready,
        handling: Handling::Easy,
        speed: 0.0,
        is_service_brake_applied: true,
    };
    let train = Train::new(path, 700.0, &[&locomotive], &start).unwrap();
    world.trains.insert(PLAYER, train);
    world.start_dispatching();
    run(&mut world, 1.0);

    let length = world.trains[&PLAYER].length();
    let (siding, front_distance) = world.free_place(&yard, length, true).unwrap();
    assert!(siding.is_depot);
    world
        .relocate_train(PLAYER, &siding, front_distance)
        .unwrap();
    world.leave_train(PLAYER).unwrap();
    run(&mut world, 5.0);
    assert!(!world.trains[&PLAYER].has_driver());
    world.board_train(PLAYER, Handling::Easy).unwrap();
    run(&mut world, 5.0);
    let exit: ShuntingPlace = yard
        .sidings
        .iter()
        .find(|siding| siding.name == "Depot exit")
        .unwrap()
        .into();
    let plan = world.plan_shunting(PLAYER, &exit, 60.0).unwrap();
    world.start_next_trip(PLAYER, plan, Handling::Easy).unwrap();
}
