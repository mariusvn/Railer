//! The report of a clean trip, and of one with faults.

use std::path::Path as FilePath;

use railer_sim::ai_driver::AiDriver;
use railer_sim::format::read_file;
use railer_sim::format::track::{PlatformId, Side};
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::track::Track;
use railer_sim::train::{DrivenBy, Handling, StartState, Train, TrainId, TrainStart};
use railer_sim::trip::{PlatformCall, Trip};
use railer_sim::trip_report::{EmergencyCause, TripWatch, mark};
use railer_sim::world::World;
use railer_train::names::controls;

const TRAIN: TrainId = TrainId(1);
const MAXIMUM_SPEED: f64 = 160.0;

fn content(path: &str) -> std::path::PathBuf {
    FilePath::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(path)
}

/// A train on its way from Vic-Mireval to Sète by Frontignan, its front at `front_distance` of
/// the trip when given, at its origin otherwise. `speed` is in metres per second.
fn world_with_train(front_distance: Option<fn(&Trip) -> f64>, speed: f64) -> World {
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
        // The simple version of a train only has a speed control for a player.
        driven_by: if speed > 0.0 {
            DrivenBy::Player
        } else {
            DrivenBy::Ai
        },
        state: StartState::Ready,
        handling: Handling::Easy,
        speed,
        is_service_brake_applied: speed == 0.0,
    };
    let front_distance =
        front_distance.map_or_else(|| trip.start_distance().unwrap(), |at| at(&trip));
    let train = Train::new(trip.path.clone(), front_distance, &[&vehicle], &start).unwrap();
    world.trains.insert(TRAIN, train);
    world.trips.insert(TRAIN, trip);
    world
}

fn watch(world: &World) -> TripWatch {
    let times = TripWatch::times_of(world, TRAIN, MAXIMUM_SPEED);
    TripWatch::new(world, TRAIN, times).unwrap()
}

fn run(world: &mut World, watch: &mut TripWatch, seconds: u32) {
    for _ in 0..seconds * 100 {
        world.step();
        assert!(watch.follow(world).is_none());
    }
}

#[test]
fn a_trip_of_the_ai_driver_is_clean() {
    let mut world = world_with_train(None, 0.0);
    world.ai_drivers.insert(TRAIN, AiDriver::new(MAXIMUM_SPEED));
    let mut watch = watch(&world);
    let report = loop {
        assert!(world.elapsed_seconds() < 3600.0);
        world.step();
        if let Some(report) = watch.follow(&world) {
            break report;
        }
    };

    assert_eq!(
        (report.origin.as_str(), report.destination.as_str()),
        ("Vic-Mireval", "Sète")
    );
    assert_eq!(report.stops.len(), 2);
    for stop in &report.stops {
        assert!(stop.arrival_seconds.is_some() && stop.planned_arrival_seconds.is_some());
        assert!(stop.doors.is_right_side_opened && !stop.doors.is_wrong_side_opened);
    }
    assert!(report.stops[0].departure_seconds.is_some());
    assert!(report.emergency_brakings.is_empty());
    assert_eq!(report.closed_signals_passed, 0);
    assert!(report.metres_run > 10_000.0 && report.energy_used_kilowatt_hours > 0.0);
    let mark = mark(&report);
    assert!(mark.points > 90, "{mark:?}");
}

#[test]
fn each_fault_is_counted_once() {
    // At 180 km/h on a line at 160: the speed control brakes down to a stand.
    let mut world = world_with_train(None, 50.0);
    let mut over_speed = watch(&world);
    run(&mut world, &mut over_speed, 90);
    let report = over_speed.give_up(&world);
    assert!(report.is_given_up);
    assert_eq!(
        report.emergency_brakings.len(),
        1,
        "{:?}",
        report.emergency_brakings
    );
    assert_eq!(report.emergency_brakings[0].cause, EmergencyCause::TooFast);
    assert!(report.seconds_above_limit > 0.0);
    assert!(report.largest_excess_kilometres_per_hour > 10.0);

    // At a stand at Frontignan: the doors of the wrong side, then Sète never reached.
    let mut world = world_with_train(Some(|trip| trip.stops[1].end_distance - 2.0), 0.0);
    let mut wrong_doors = watch(&world);
    let doors = match world.trips[&TRAIN].stops[1].side {
        Side::Left => controls::DOORS_RIGHT,
        Side::Right => controls::DOORS_LEFT,
    };
    for position in [1.0, 0.0] {
        world
            .trains
            .get_mut(&TRAIN)
            .unwrap()
            .move_control(doors, position)
            .unwrap();
        run(&mut world, &mut wrong_doors, 10);
    }
    let report = wrong_doors.give_up(&world);
    assert!(report.stops[0].doors.is_wrong_side_opened);
    assert!(!report.stops[0].doors.is_right_side_opened);
    assert!(report.stops[1].arrival_seconds.is_none());
    let reasons: Vec<String> = mark(&report)
        .losses
        .into_iter()
        .map(|loss| loss.reason)
        .collect();
    assert_eq!(
        reasons,
        ["Stop missed at Sète", "Wrong doors opened at Frontignan"]
    );
}
