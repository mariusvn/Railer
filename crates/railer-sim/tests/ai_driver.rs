//! An AI train runs there and back on its own.

use std::path::Path as FilePath;

use railer_sim::ai_driver::AiDriver;
use railer_sim::format::read_file;
use railer_sim::format::track::PlatformId;
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::timetable::{PlatformTime, RunningSettings, plan};
use railer_sim::track::Track;
use railer_sim::train::{DoorState, DrivenBy, Handling, StartState, Train, TrainId, TrainStart};
use railer_sim::trip::{PlatformCall, Trip};
use railer_sim::world::{Event, World};

const TRAIN: TrainId = TrainId(1);
const MAXIMUM_SPEED: f64 = 160.0;

fn content(path: &str) -> std::path::PathBuf {
    FilePath::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(path)
}

fn status(world: &World) -> String {
    let train = &world.trains[&TRAIN];
    let signal = world
        .signalling
        .next_signal(train.travel_path(), train.front_distance())
        .map(|(signal, distance)| (signal, distance, &world.signalling.aspect(signal).name));
    format!(
        "{:?} at {:.1} m, {:.1} km/h, next signal {signal:?}, after {:.0} s, safety stop {:?}",
        world.ai_drivers[&TRAIN].state(),
        train.front_distance(),
        train.speed() * 3.6,
        world.elapsed_seconds(),
        train.safety_stop(),
    )
}

/// Until the driver has finished, with every check of the way.
fn run_trip(world: &mut World, times: &[PlatformTime]) {
    let departure_seconds = world.elapsed_seconds();
    let mut arrivals = Vec::new();
    let stops = world.trips[&TRAIN].stops.clone();
    let front = world.trains[&TRAIN].front_distance();
    let mut remaining = stops.iter().filter(|stop| stop.start_distance > front);
    let mut next = remaining.next();
    let mut opened_count = 0;
    // The driver only sees the new trip at its next decision.
    let mut has_started = false;
    while !(has_started && world.ai_drivers[&TRAIN].has_finished()) {
        assert!(world.elapsed_seconds() < 7200.0, "{}", status(world));
        world.step();
        has_started |= !world.ai_drivers[&TRAIN].has_finished();

        for event in &world.events {
            if let Event::SignalPassed { signal, aspect, .. } = *event {
                let aspect = world.signalling.aspect_at(aspect);
                assert!(aspect.stop.is_none(), "{signal:?}: {}", status(world));
            }
        }
        let train = &world.trains[&TRAIN];
        let (rear, front) = (train.rear_distance(), train.front_distance());
        if let Some(limit) = world.trips[&TRAIN].speed_limit(rear, front) {
            assert!(
                train.speed() * 3.6 <= limit + 3.0,
                "{limit}: {}",
                status(world)
            );
        }
        // Past the start of the platform, the doors of the previous stop have long closed.
        let Some(stop) = next.filter(|stop| front > stop.start_distance) else {
            continue;
        };
        // The doors start to open as soon as it has arrived.
        if arrivals.len() == opened_count && train.door_state(stop.side) != Some(DoorState::Closed)
        {
            arrivals.push(world.elapsed_seconds() - departure_seconds);
        }
        if train.door_state(stop.side) == Some(DoorState::Open) {
            assert!(
                (stop.end_distance - front).abs() <= 5.0,
                "{}",
                status(world)
            );
            assert!(stop.start_distance <= rear, "{}", status(world));
            opened_count += 1;
            next = remaining.next();
        }
    }
    assert!(next.is_none(), "doors never opened: {}", status(world));
    check_times(&arrivals, times);
}

/// Seconds from the departure to each arrival, and what the timetable gives.
fn check_times(arrivals: &[f64], times: &[PlatformTime]) {
    let expected: Vec<f64> = times
        .iter()
        .filter(|time| time.is_stop)
        .map(|time| time.arrival_seconds)
        .collect();
    assert_eq!(arrivals.len(), expected.len());
    for (arrival, expected) in arrivals.iter().zip(expected) {
        assert!(
            (arrival - expected).abs() <= expected * 0.05 + 20.0,
            "arrived after {arrival:.0} s instead of {expected:.0} s"
        );
    }
}

#[test]
fn an_ai_train_runs_there_and_back() {
    let track_file = read_file(&content("routes/vic_mireval_sete/track.ron")).unwrap();
    let rules = read_file(&content("signalling/france.ron")).unwrap();
    let mut world = World::with_signalling(Track::new(&track_file).unwrap(), rules);
    let vehicle: VehicleFile = read_file(&content("vehicles/z27500/vehicle.ron")).unwrap();
    let trip = [3, 4]
        .into_iter()
        .flat_map(|frontignan| [5, 6, 7, 8].map(|sete| [2, frontignan, sete]))
        .find_map(|platforms| {
            let calls = platforms.map(|platform| PlatformCall {
                platform: PlatformId(platform),
                is_stop: true,
            });
            Trip::find(&world.track, &calls, vehicle.shape.length).ok()
        })
        .unwrap();
    let start = TrainStart {
        driven_by: DrivenBy::Ai,
        state: StartState::Ready,
        handling: Handling::Easy,
        speed: 0.0,
        is_service_brake_applied: true,
    };
    let front_distance = trip.start_distance().unwrap();
    let train = Train::new(trip.path.clone(), front_distance, &[&vehicle], &start).unwrap();
    let settings = RunningSettings {
        maximum_speed_kilometres_per_hour: MAXIMUM_SPEED,
        train_length: train.length(),
    };
    let times = plan(&trip, front_distance, &settings);
    world.trains.insert(TRAIN, train);
    world.trips.insert(TRAIN, trip);
    world.ai_drivers.insert(TRAIN, AiDriver::new(MAXIMUM_SPEED));
    run_trip(&mut world, &times);

    let next = world
        .plan_next_trip(
            TRAIN,
            &[PlatformId(1), PlatformId(2)],
            &["Frontignan"],
            MAXIMUM_SPEED,
        )
        .unwrap();
    assert!(next.needs_cab_change);
    let times = next.times.clone();
    world.start_next_trip(TRAIN, next, Handling::Easy).unwrap();
    run_trip(&mut world, &times);
}
