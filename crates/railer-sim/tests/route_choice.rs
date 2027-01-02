//! The point of a track a train is sent to, in one go.

use std::path::{Path as FilePath, PathBuf};

use railer_sim::format::read_file;
use railer_sim::format::route_files::read_track;
use railer_sim::format::track::SegmentId;
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::format::yard::{Siding, YardFile};
use railer_sim::route_choice::{RouteAnswer, RouteChoice};
use railer_sim::track::{Direction, Path, Track, TrackPosition};
use railer_sim::train::{DrivenBy, Handling, StartState, Train, TrainId, TrainStart};
use railer_sim::world::World;

const LOCOMOTIVE: TrainId = TrainId(1);
const WAGONS: TrainId = TrainId(2);
/// The main line along the depot, whose switches are at its end.
const MAIN_SEGMENT: SegmentId = SegmentId(238);
const MAXIMUM_SPEED: f64 = 60.0;

fn content(path: &str) -> PathBuf {
    FilePath::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(path)
}

fn vehicle(name: &str) -> VehicleFile {
    read_file(&content(&format!("vehicles/{name}/vehicle.ron"))).unwrap()
}

fn world_of(route: &str) -> (World, YardFile) {
    let track = read_track(&content(&format!("routes/{route}"))).unwrap();
    let rules = read_file(&content("signalling/france.ron")).unwrap();
    let world = World::with_signalling(Track::new(&track).unwrap(), rules);
    let yard = read_file(&content(&format!("routes/{route}/yard.ron"))).unwrap();
    (world, yard)
}

fn train_at(world: &World, front: TrackPosition, vehicles: &[&VehicleFile]) -> Train {
    let start = TrainStart {
        driven_by: DrivenBy::Player,
        state: StartState::Ready,
        handling: Handling::Easy,
        speed: 0.0,
        is_service_brake_applied: true,
    };
    let origin = TrackPosition {
        distance: 0.0,
        ..front
    };
    let path = Path::find(&world.track, origin, Direction::Forward, &[front]).unwrap();
    Train::new(path, front.distance, vehicles, &start).unwrap()
}

fn middle_of(siding: &Siding) -> TrackPosition {
    TrackPosition {
        segment: siding.segment,
        distance: (siding.start_distance + siding.end_distance) / 2.0,
    }
}

fn on_main(distance: f64) -> TrackPosition {
    TrackPosition {
        segment: MAIN_SEGMENT,
        distance,
    }
}

fn free(answer: RouteAnswer) -> RouteChoice {
    match answer {
        RouteAnswer::Free(choice) => choice,
        RouteAnswer::Held { by, .. } => panic!("held by {by:?}"),
        RouteAnswer::Impossible { reason } => panic!("{reason}"),
    }
}

#[test]
fn a_train_leaves_the_depot_for_a_point_of_the_main_line() {
    let (mut world, yard) = world_of("test_yard");
    let (locomotive, wagon) = (vehicle("bb26000"), vehicle("eaos_wagon"));
    let vehicles = [&locomotive, &wagon, &wagon, &wagon, &wagon];
    let length: f64 = vehicles.iter().map(|vehicle| vehicle.shape.length).sum();
    let siding = yard.sidings.iter().find(|siding| siding.name == "Depot A4");
    let siding = siding.unwrap();
    let front = TrackPosition {
        distance: (siding.start_distance + siding.end_distance + length) / 2.0,
        ..middle_of(siding)
    };
    let train = train_at(&world, front, &vehicles);
    world.trains.insert(LOCOMOTIVE, train);
    world.start_dispatching();
    world.step();

    // Just past the switch: the end moves on until the rear has cleared it.
    let segment_length = world.track.segment(MAIN_SEGMENT).unwrap().length();
    let near = on_main(segment_length - 20.0);
    let choice = free(world.route_to_point(LOCOMOTIVE, &[], near, MAXIMUM_SPEED));
    assert!(!choice.is_rear_on_switch);
    let (end, _) = choice
        .plan
        .trip
        .path
        .locate(&world.track, choice.end_distance);
    assert_eq!(end.segment, MAIN_SEGMENT);
    let expected = segment_length - 10.0 - length;
    assert!((end.distance - expected).abs() < 0.1, "{}", end.distance);

    let choice = free(world.route_to_point(LOCOMOTIVE, &[], on_main(1500.0), MAXIMUM_SPEED));
    assert!(!choice.is_rear_on_switch && choice.joins.is_none());
    assert!(choice.metres > 1000.0, "{}", choice.metres);
    world
        .start_next_trip(LOCOMOTIVE, choice.plan, Handling::Easy)
        .unwrap();
}

#[test]
fn a_point_on_standing_wagons_joins_them() {
    let (mut world, yard) = world_of("test_yard");
    let (locomotive, wagon) = (vehicle("bb26000"), vehicle("eaos_wagon"));
    let entry = &yard.standing_trains[0];
    let siding = yard.sidings.iter().find(|siding| siding.id == entry.siding);
    let siding = siding.unwrap();
    let rear_distance = siding.start_distance + entry.distance;
    let front = TrackPosition {
        segment: siding.segment,
        distance: rear_distance + 4.0 * wagon.shape.length,
    };
    let wagons = train_at(&world, front, &[&wagon; 4]);
    world.add_standing_train(WAGONS, wagons);
    let train = train_at(&world, on_main(700.0), &[&locomotive]);
    world.trains.insert(LOCOMOTIVE, train);
    world.start_dispatching();
    world.step();

    let on_wagons = TrackPosition {
        segment: siding.segment,
        distance: rear_distance + 2.0 * wagon.shape.length,
    };
    let choice = free(world.route_to_point(LOCOMOTIVE, &[], on_wagons, MAXIMUM_SPEED));
    assert_eq!(choice.joins, Some(WAGONS));
    assert_eq!(choice.plan.trip.shunting.unwrap().joins, Some(WAGONS));
}

#[test]
fn the_depot_needs_a_turn_back_from_the_station() {
    let (mut world, yard) = world_of("avignon_narbonne");
    let locomotive = vehicle("bb26000");
    let mut platforms = world.track.platforms().iter();
    let nimes = platforms.find(|platform| platform.station == "Nîmes");
    let nimes = nimes.unwrap();
    let front = TrackPosition {
        segment: nimes.segment,
        distance: nimes.end_distance - 5.0,
    };
    let train = train_at(&world, front, &[&locomotive]);
    world.trains.insert(LOCOMOTIVE, train);

    let target = middle_of(&yard.sidings[0]);
    match world.route_to_point(LOCOMOTIVE, &[], target, MAXIMUM_SPEED) {
        RouteAnswer::Impossible { reason } => {
            assert_eq!(reason, "Needs a turn back: go past the switches first");
        }
        _ => panic!("there is a way"),
    }
}

#[test]
fn a_waypoint_makes_the_way_go_through_another_platform() {
    let (mut world, yard) = world_of("avignon_narbonne");
    let locomotive = vehicle("bb26000");
    // On the line, just before Nîmes from the depot.
    let front = TrackPosition {
        segment: SegmentId(226),
        distance: 138.0,
    };
    let origin = TrackPosition {
        distance: world.track.segment(front.segment).unwrap().length(),
        ..front
    };
    let path = Path::find(&world.track, origin, Direction::Backward, &[front]).unwrap();
    let start = TrainStart {
        driven_by: DrivenBy::Player,
        state: StartState::Ready,
        handling: Handling::Easy,
        speed: 0.0,
        is_service_brake_applied: true,
    };
    let front_distance = origin.distance - front.distance;
    let train = Train::new(path, front_distance, &[&locomotive], &start).unwrap();
    world.trains.insert(LOCOMOTIVE, train);

    let target = middle_of(
        yard.sidings
            .iter()
            .find(|siding| siding.id.0 == 11)
            .unwrap(),
    );
    let segments = |waypoints: &[TrackPosition]| -> Vec<SegmentId> {
        let choice = free(world.route_to_point(LOCOMOTIVE, waypoints, target, MAXIMUM_SPEED));
        let steps = choice.plan.trip.path.segments();
        steps.map(|step| step.segment).collect()
    };
    let platform_of = |name: &str| {
        let mut platforms = world.track.platforms().iter();
        let platform =
            platforms.find(|platform| platform.station == "Nîmes" && platform.track == name);
        platform.unwrap()
    };
    let (usual, other) = (platform_of("B"), platform_of("A"));
    assert!(segments(&[]).contains(&usual.segment));
    let through = segments(&[TrackPosition {
        segment: other.segment,
        distance: other.start_distance,
    }]);
    assert!(through.contains(&other.segment) && !through.contains(&usual.segment));
}
