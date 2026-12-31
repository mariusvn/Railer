//! The sidings of the routes: a train with wagons can go from any of them to any other one.

use std::path::{Path as FilePath, PathBuf};

use railer_sim::format::read_file;
use railer_sim::format::track::TrackFile;
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::format::yard::{SidingId, YardFile};
use railer_sim::mission::{MissionBook, MissionKind};
use railer_sim::track::{Direction, Path, Track, TrackPosition};
use railer_sim::train::{DrivenBy, Handling, StartState, Train, TrainId, TrainStart};
use railer_sim::world::World;

const PLAYER: TrainId = TrainId(1);

fn content(path: &str) -> PathBuf {
    FilePath::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(path)
}

fn vehicle(name: &str) -> VehicleFile {
    read_file(&content(&format!("vehicles/{name}/vehicle.ron"))).unwrap()
}

fn read_route(route: &str) -> (TrackFile, YardFile) {
    let track: TrackFile = read_file(&content(&format!("routes/{route}/track.ron"))).unwrap();
    let yard: YardFile = read_file(&content(&format!("routes/{route}/yard.ron"))).unwrap();
    yard.validate_on(&track).unwrap();
    (track, yard)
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

#[test]
fn every_siding_leads_to_every_other_one() {
    let (locomotive, wagon) = (vehicle("bb26000"), vehicle("eaos_wagon"));
    let vehicles = [&locomotive, &wagon, &wagon, &wagon, &wagon];
    let length: f64 = vehicles.iter().map(|vehicle| vehicle.shape.length).sum();
    for route in ["test_yard", "avignon_narbonne"] {
        let (track, yard) = read_route(route);
        let mut world = World::new(Track::new(&track).unwrap());
        let mut ways: Vec<(SidingId, SidingId)> = Vec::new();
        for from in &yard.sidings {
            let front = TrackPosition {
                segment: from.segment,
                distance: (from.start_distance + from.end_distance + length) / 2.0,
            };
            let train = train_at(&world, front, &vehicles);
            world.trains.insert(PLAYER, train);
            for to in yard.sidings.iter().filter(|to| to.id != from.id) {
                if world.plan_shunting(PLAYER, &to.into(), 60.0).is_ok() {
                    ways.push((from.id, to.id));
                }
            }
        }
        for from in &yard.sidings {
            let mut reached = vec![from.id];
            let mut index = 0;
            while let Some(&present) = reached.get(index) {
                for &(_, to) in ways.iter().filter(|&&(start, _)| start == present) {
                    if !reached.contains(&to) {
                        reached.push(to);
                    }
                }
                index += 1;
            }
            assert_eq!(
                reached.len(),
                yard.sidings.len(),
                "{route}: from {} only {reached:?} are reached",
                from.name
            );
        }
    }
}

#[test]
fn wagons_are_moved_in_their_yard_and_along_the_line() {
    let (track, yard) = read_route("avignon_narbonne");
    let mut world = World::new(Track::new(&track).unwrap());
    let (locomotive, wagon) = (vehicle("bb26000"), vehicle("eaos_wagon"));
    for (number, entry) in (2..).zip(&yard.standing_trains) {
        let mut sidings = yard.sidings.iter();
        let siding = sidings.find(|siding| siding.id == entry.siding).unwrap();
        let end_distance = siding.start_distance + entry.distance + 4.0 * wagon.shape.length;
        assert!(end_distance <= siding.end_distance, "{}", siding.name);
        let front = TrackPosition {
            segment: siding.segment,
            distance: end_distance,
        };
        let wagons = train_at(&world, front, &[&wagon; 4]);
        world.add_standing_train(TrainId(number), wagons);
    }

    let mut platforms = track.platforms.iter();
    let nimes = platforms.find(|platform| platform.station == "Nîmes");
    let nimes = nimes.unwrap();
    let front = TrackPosition {
        segment: nimes.segment,
        distance: nimes.end_distance - 5.0,
    };
    let train = train_at(&world, front, &[&locomotive]);
    world.trains.insert(PLAYER, train);
    let offers = MissionBook::default().offers(&world, None, Some(&yard), Some(PLAYER), &[]);
    let titles: Vec<&str> = offers.iter().map(|offer| offer.title.as_str()).collect();
    assert!((4..=12).contains(&offers.len()), "{titles:?}");
    assert!(offers.is_sorted_by(|a, b| a.empty_metres <= b.empty_metres));
    assert!(
        offers[..2]
            .iter()
            .all(|offer| matches!(offer.kind, MissionKind::Wagons { from, .. } if from.0 <= 2))
    );
    assert!(offers[0].metres < 1000.0, "{titles:?}");
    assert!(offers[1].metres > 10_000.0, "{titles:?}");
}
