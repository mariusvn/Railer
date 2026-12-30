//! Buffers of trains that are not coupled.

use std::path::Path as FilePath;

use railer_sim::format::read_file;
use railer_sim::format::track::SegmentId;
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::track::{Direction, Path, Track, TrackPosition};
use railer_sim::train::{DrivenBy, Handling, StartState, Train, TrainId, TrainStart};
use railer_sim::world::{Event, STEP_SECONDS, World};

const TRAIN: TrainId = TrainId(1);
const WAGONS: TrainId = TrainId(2);
/// Where the near buffers of the wagons stand, along `yard_path`.
const WAGONS_REAR: f64 = 1000.0;

fn vehicle_file(name: &str) -> VehicleFile {
    let content = FilePath::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    read_file(&content.join(format!("vehicles/{name}/vehicle.ron"))).unwrap()
}

fn yard() -> (World, Path) {
    let content = FilePath::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let track_file = read_file(&content.join("routes/test_yard/track.ron")).unwrap();
    let rules = read_file(&content.join("signalling/france.ron")).unwrap();
    let world = World::with_signalling(Track::new(&track_file).unwrap(), rules);
    let position = |distance| TrackPosition {
        segment: SegmentId(218),
        distance,
    };
    let path = Path::find(
        &world.track,
        position(0.0),
        Direction::Forward,
        &[position(2500.0)],
    )
    .unwrap();
    (world, path)
}

fn train(
    path: Path,
    front_distance: f64,
    vehicle_files: &[&VehicleFile],
    speed: f64,
    is_service_brake_applied: bool,
) -> Train {
    let start = TrainStart {
        driven_by: DrivenBy::Player,
        state: StartState::Ready,
        handling: Handling::Easy,
        speed,
        is_service_brake_applied,
    };
    Train::new(path, front_distance, vehicle_files, &start).unwrap()
}

/// Returns the closing speeds of the contacts of the locomotive, and the largest overlap.
fn run(world: &mut World, seconds: f64, is_turned: bool) -> (Vec<f64>, f64) {
    let mut contact_speeds = Vec::new();
    let mut largest_overlap = 0.0_f64;
    for _ in 0..(seconds / STEP_SECONDS) as u32 {
        world.step();
        for event in &world.events {
            if let Event::BuffersMet { train, speed, .. } = *event
                && train == TRAIN
            {
                contact_speeds.push(speed);
            }
        }
        let wagons = &world.trains[&WAGONS];
        let rear = if is_turned {
            wagons.body_path().length() - wagons.vehicles[0].front_distance
        } else {
            let last = &wagons.vehicles[wagons.vehicles.len() - 1];
            last.front_distance - last.shape.length
        };
        let locomotive = &world.trains[&TRAIN].vehicles[0];
        largest_overlap = largest_overlap.max(locomotive.front_distance - rear);
        for vehicle in world.trains.values().flat_map(|train| &train.vehicles) {
            assert!(vehicle.speed.is_finite());
        }
    }
    (contact_speeds, largest_overlap)
}

fn add_wagons(world: &mut World, path: &Path, is_turned: bool) {
    let wagon = vehicle_file("eaos_wagon");
    let files = [&wagon, &wagon];
    let wagons = if is_turned {
        train(
            path.reversed(),
            path.length() - WAGONS_REAR,
            &files,
            0.0,
            true,
        )
    } else {
        let front = WAGONS_REAR + 2.0 * wagon.shape.length;
        train(path.clone(), front, &files, 0.0, true)
    };
    world.add_standing_train(WAGONS, wagons);
}

#[test]
fn a_locomotive_pushes_standing_wagons_a_little() {
    for is_turned in [false, true] {
        let (mut world, path) = yard();
        let locomotive = vehicle_file("bb26000");
        add_wagons(&mut world, &path, is_turned);
        let approaching = train(path, WAGONS_REAR - 0.1, &[&locomotive], 1.0, true);
        world.trains.insert(TRAIN, approaching);
        let before = world.trains[&WAGONS].vehicles[0].front_distance;

        let (contact_speeds, _) = run(&mut world, 20.0, is_turned);

        assert_eq!(contact_speeds.len(), 1, "{contact_speeds:?}");
        let wagons = &world.trains[&WAGONS];
        let pushed = (wagons.vehicles[0].front_distance - before).abs();
        assert!(pushed > 0.001 && pushed < 1.0, "{pushed}");
        assert!(wagons.vehicles.iter().all(|vehicle| vehicle.speed == 0.0));
        assert_eq!(world.coupling_candidate(TRAIN), Some(WAGONS));
    }
}

#[test]
fn a_fast_train_does_not_go_through_standing_wagons() {
    let (mut world, path) = yard();
    let locomotive = vehicle_file("bb26000");
    add_wagons(&mut world, &path, false);
    let speed = 60.0 / 3.6;
    let approaching = train(path, WAGONS_REAR - 5.0, &[&locomotive], speed, false);
    world.trains.insert(TRAIN, approaching);

    let (contact_speeds, largest_overlap) = run(&mut world, 60.0, false);

    assert!(contact_speeds[0] > 1.5, "{contact_speeds:?}");
    assert!(largest_overlap < 1.0, "{largest_overlap}");
    let locomotive_speed = world.trains[&TRAIN].vehicles[0].speed;
    let wagon_speed = world.trains[&WAGONS].vehicles[1].speed;
    // The buffers throw the locomotive back a little: nothing brakes it.
    assert!(
        (-3.0..=wagon_speed + 0.1).contains(&locomotive_speed),
        "{locomotive_speed}"
    );
}
