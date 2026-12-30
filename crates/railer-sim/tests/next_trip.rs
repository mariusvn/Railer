//! Trips one after the other, by the same train, in a world that goes on.

use std::path::Path as FilePath;

use railer_sim::format::read_file;
use railer_sim::format::track::PlatformId;
use railer_sim::format::vehicle::{VehicleEnd, VehicleFile};
use railer_sim::track::Track;
use railer_sim::train::{
    BrakeHandle, DrivenBy, Handling, Reverser, StartState, Train, TrainId, TrainStart,
};
use railer_sim::trip::{PlatformCall, StandingTrain, Trip};
use railer_sim::world::{Event, STEP_SECONDS, World};
use railer_train::names::controls;

const TRAIN: TrainId = TrainId(1);
const VIC_MIREVAL: u32 = 2;
const FRONTIGNAN: [PlatformId; 2] = [PlatformId(3), PlatformId(4)];
const SETE: [PlatformId; 4] = [PlatformId(5), PlatformId(6), PlatformId(7), PlatformId(8)];

fn content(path: &str) -> std::path::PathBuf {
    FilePath::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(path)
}

/// Standing at Vic-Mireval, on a trip to Frontignan.
fn world() -> World {
    let track_file = read_file(&content("routes/vic_mireval_sete/track.ron")).unwrap();
    let rules = read_file(&content("signalling/france.ron")).unwrap();
    let mut world = World::with_signalling(Track::new(&track_file).unwrap(), rules);
    let vehicle: VehicleFile = read_file(&content("vehicles/z27500/vehicle.ron")).unwrap();
    let trip = FRONTIGNAN
        .iter()
        .find_map(|&frontignan| {
            let calls = [PlatformId(VIC_MIREVAL), frontignan].map(|platform| PlatformCall {
                platform,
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
    let front_distance = trip.start_distance().unwrap();
    let train = Train::new(trip.path.clone(), front_distance, &[&vehicle], &start).unwrap();
    world.trains.insert(TRAIN, train);
    world.trips.insert(TRAIN, trip);
    world
}

/// Moves the train to its next stop, and checks every signal it passes.
fn run_to_next_stop(world: &mut World) {
    let speed = 25.0;
    let target = {
        let front = world.trains[&TRAIN].front_distance();
        world.trips[&TRAIN].next_stop(front).unwrap().end_distance - 1.0
    };
    let latest_end = world.elapsed_seconds() + 3600.0;
    while world.trains[&TRAIN].front_distance() < target {
        assert!(world.elapsed_seconds() < latest_end, "it never arrives");
        set_speed(world, speed);
        world.step();
        for event in &world.events {
            if let Event::SignalPassed { signal, aspect, .. } = *event {
                let aspect = world.signalling.aspect_at(aspect);
                assert!(aspect.stop.is_none(), "{signal:?} shows {}", aspect.name);
            }
        }
    }
    set_speed(world, 0.0);
}

/// Nobody acknowledges the signals of these runs.
fn isolate_safety_systems(world: &mut World, is_isolated: bool) {
    let train = world.trains.get_mut(&TRAIN).unwrap();
    train
        .move_control(controls::SAFETY_ISOLATION, f64::from(is_isolated))
        .unwrap();
}

/// In the direction of travel.
fn set_speed(world: &mut World, speed: f64) {
    let train = world.trains.get_mut(&TRAIN).unwrap();
    let body_speed = match train.leading_end() {
        VehicleEnd::Front => speed,
        VehicleEnd::Rear => -speed,
    };
    for vehicle in &mut train.vehicles {
        vehicle.speed = body_speed;
    }
}

fn give_next_trip(world: &mut World, destinations: &[PlatformId], stations_between: &[&str]) {
    let train = &world.trains[&TRAIN];
    let standing = StandingTrain {
        path: train.travel_path(),
        rear_distance: train.rear_distance(),
        front_distance: train.front_distance(),
    };
    let next = Trip::find_onwards(&world.track, &standing, destinations, stations_between).unwrap();
    world
        .give_trip(TRAIN, next.trip, next.front_distance)
        .unwrap();
}

fn body_positions(world: &World) -> Vec<glam::DVec3> {
    let train = &world.trains[&TRAIN];
    let vehicle = &train.vehicles[0];
    let placement = vehicle
        .shape
        .place(&world.track, train.body_path(), vehicle.front_distance);
    placement.bodies.iter().map(|body| body.position).collect()
}

#[test]
fn a_train_goes_on_with_another_trip_without_moving_nor_losing_its_way() {
    let mut world = world();
    run_to_next_stop(&mut world);
    let (before, elapsed) = (body_positions(&world), world.elapsed_seconds());

    give_next_trip(&mut world, &SETE, &[]);
    for (old, new) in before.iter().zip(body_positions(&world)) {
        assert!(old.distance(new) < 1e-6);
    }
    world.step();
    assert!(world.signalling.may_depart(TRAIN));
    for _ in 0..(60.0 / STEP_SECONDS) as u32 {
        set_speed(&mut world, 0.0);
        world.step();
    }
    assert!(world.elapsed_seconds() > elapsed + 60.0);
    run_to_next_stop(&mut world);
    let last_stop = world.trips[&TRAIN].stops.last().unwrap();
    assert!(SETE.contains(&last_stop.platform));
}

/// With its own motors, once its way is free.
fn drive_away(world: &mut World) {
    for _ in 0..(20.0 / STEP_SECONDS) as u32 {
        world.step();
    }
    assert!(world.signalling.may_depart(TRAIN));
    let start = world.trains[&TRAIN].front_distance();
    let train = world.trains.get_mut(&TRAIN).unwrap();
    let mut orders = train.controls();
    orders.reverser = Reverser::Forward;
    orders.brake = BrakeHandle::Release;
    orders.power = 1.0;
    train.set_controls(&orders).unwrap();
    for _ in 0..(40.0 / STEP_SECONDS) as u32 {
        world.step();
    }
    let train = world.trains.get_mut(&TRAIN).unwrap();
    assert!(
        train.speed() > 5.0,
        "{} m/s, {:?}, {:?}",
        train.speed(),
        train.safety_stop(),
        train.blocked_by().collect::<Vec<_>>()
    );
    assert!(train.front_distance() > start + 50.0);
    assert!(train.safety_stop().is_none(), "{:?}", train.safety_stop());
    orders.power = 0.0;
    train.set_controls(&orders).unwrap();
}

#[test]
fn a_train_goes_there_and_back_by_changing_cab() {
    let mut world = world();
    isolate_safety_systems(&mut world, true);
    run_to_next_stop(&mut world);
    give_next_trip(&mut world, &SETE, &[]);
    drive_away(&mut world);
    isolate_safety_systems(&mut world, false);
    run_to_next_stop(&mut world);
    assert!(world.trains[&TRAIN].safety_stop().is_some());

    let before = body_positions(&world);
    let ends = |world: &World| {
        let train = &world.trains[&TRAIN];
        [train.front_distance(), train.rear_distance()].map(|distance| {
            let pose = train.travel_path().pose_at(&world.track, distance);
            pose.position
        })
    };
    let [front, rear] = ends(&world);
    world.change_cab(TRAIN, Handling::Easy).unwrap();
    let [new_front, new_rear] = ends(&world);
    assert!(front.distance(new_rear) < 1e-6 && rear.distance(new_front) < 1e-6);

    give_next_trip(
        &mut world,
        &[PlatformId(1), PlatformId(VIC_MIREVAL)],
        &["Frontignan"],
    );
    assert_eq!(world.trips[&TRAIN].stops.len(), 3);
    for (old, new) in before.iter().zip(body_positions(&world)) {
        assert!(old.distance(new) < 1e-6);
    }
    // The other cab knows nothing of what stopped the first one.
    drive_away(&mut world);
    isolate_safety_systems(&mut world, true);
    run_to_next_stop(&mut world);
    drive_away(&mut world);
    run_to_next_stop(&mut world);
    let platform = world.trips[&TRAIN].stops.last().unwrap().platform;
    assert_eq!(
        world.track.platform(platform).unwrap().station,
        "Vic-Mireval"
    );
}

#[test]
fn a_cancelled_trip_gives_back_its_way() {
    let mut world = world();
    isolate_safety_systems(&mut world, true);
    run_to_next_stop(&mut world);
    give_next_trip(&mut world, &SETE, &[]);
    world.step();
    assert!(world.signalling.routes().next().is_some());
    world.cancel_trip(TRAIN);
    world.step();
    assert!(world.signalling.routes().next().is_none());
    give_next_trip(&mut world, &SETE, &[]);
    drive_away(&mut world);
}
