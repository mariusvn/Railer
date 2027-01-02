//! The sidings of the routes: a train with wagons can go from any of them to any other one.

use std::path::{Path as FilePath, PathBuf};

use railer_sim::format::read_file;
use railer_sim::format::route_files::read_track;
use railer_sim::format::track::TrackFile;
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::format::yard::{SidingId, YardFile};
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
    let track: TrackFile = read_track(&content(&format!("routes/{route}"))).unwrap();
    let yard: YardFile = read_file(&content(&format!("routes/{route}/yard.ron"))).unwrap();
    yard.validate_on(&Track::new(&track).unwrap()).unwrap();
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
