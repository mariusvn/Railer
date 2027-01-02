//! A saved world, restored, goes on exactly like the one it was saved from.

mod common;

use std::collections::BTreeMap;
use std::path::{Path as FilePath, PathBuf};

use common::{train, train_mut, vehicle_file, world_with_start};
use glam::DVec3;
use railer_sim::day_traffic::{ConsistSize, DayTraffic};
use railer_sim::format::read_file;
use railer_sim::format::route_files::read_track;
use railer_sim::format::services::{ServicesFile, TrafficLevel};
use railer_sim::format::signalling::SignallingFile;
use railer_sim::format::track::SegmentId;
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::format::yard::YardFile;
use railer_sim::goods::Goods;
use railer_sim::level_crossing::LevelCrossing;
use railer_sim::saved_world::SavedWorld;
use railer_sim::track::{Direction, Path, Track, TrackPosition};
use railer_sim::train::{
    BrakeHandle, DrivenBy, Handling, SavedTrain, StartState, Train, TrainId, TrainStart,
};
use railer_sim::world::{STEP_SECONDS, World};
use railer_train::Start;
use railer_train_parts::simple;

const PLAYER: TrainId = TrainId(1);
const WAGONS: [TrainId; 2] = [TrainId(2), TrainId(3)];
const WAGON_COUNT: usize = 4;
const CROSSING_SEGMENT: SegmentId = SegmentId(238);

fn content(path: &str) -> PathBuf {
    FilePath::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(path)
}

fn train_on(
    track: &Track,
    segment: SegmentId,
    front_distance: f64,
    vehicle_files: &[&VehicleFile],
) -> Train {
    let position = |distance| TrackPosition { segment, distance };
    let path = Path::find(
        track,
        position(0.0),
        Direction::Forward,
        &[position(front_distance)],
    )
    .unwrap();
    let start = TrainStart {
        driven_by: DrivenBy::Player,
        state: StartState::Ready,
        handling: Handling::Easy,
        speed: 0.0,
        is_service_brake_applied: true,
    };
    Train::new(path, front_distance, vehicle_files, &start).unwrap()
}

fn crossing(track: &Track) -> LevelCrossing {
    let pose = track.segment(CROSSING_SEGMENT).unwrap().pose_at(1500.0);
    let across = pose.orientation * DVec3::X * 10.0;
    LevelCrossing::new(1, track, [pose.position + across, pose.position - across])
}

/// Through bytes, as a file would.
fn through_bytes(saved: &SavedWorld) -> SavedWorld {
    postcard::from_bytes(&postcard::to_allocvec(saved).unwrap()).unwrap()
}

fn restore(
    world: &World,
    rules: Option<SignallingFile>,
    vehicle_files: &dyn Fn(TrainId) -> Vec<&'static VehicleFile>,
) -> World {
    let mut warnings = Vec::new();
    let mut restore_train = |id, saved: SavedTrain, warnings: &mut Vec<String>| {
        let files = vehicle_files(id);
        let create = |index: usize, start: &Start| {
            Ok(simple::create(&files[index].simple_settings(), start))
        };
        Train::from_saved(saved, &files, &create, warnings)
    };
    let restored = World::from_saved(
        (*world.track).clone(),
        rules,
        through_bytes(&world.save()),
        &mut restore_train,
        &mut warnings,
    )
    .unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    restored
}

/// What the player could tell apart, one line per thing. `{:?}` writes every bit of a number.
fn describe(world: &World) -> Vec<(String, String)> {
    let mut lines = Vec::new();
    for (id, train) in &world.trains {
        for (index, vehicle) in train.vehicles.iter().enumerate() {
            lines.push((
                format!("train {} vehicle {index}", id.0),
                format!(
                    "at {:?}, speed {:?}, pipes {:?}",
                    vehicle.front_distance, vehicle.speed, vehicle.pipes_bar
                ),
            ));
        }
        lines.push((
            format!("train {} controls", id.0),
            format!("{:?}", train.controls()),
        ));
    }
    for node in world.track.switches() {
        lines.push((
            format!("switch {}", node.id.0),
            format!("{:?}", world.signalling.switch_position(node.id)),
        ));
    }
    for signal in world.track.signals() {
        lines.push((
            format!("signal {}", signal.id.0),
            world.signalling.aspect(signal.id).name.clone(),
        ));
    }
    let routes: Vec<_> = world.signalling.routes().collect();
    lines.push(("routes".to_owned(), format!("{routes:?}")));
    lines.push((
        "timetables".to_owned(),
        format!("{:?}", world.traffic.timetables),
    ));
    let crossings: Vec<_> = world
        .level_crossings
        .iter()
        .map(|crossing| (crossing.state(), crossing.lowered_share(1.0)))
        .collect();
    lines.push(("level crossings".to_owned(), format!("{crossings:?}")));
    lines
}

fn assert_same(original: &World, restored: &World) {
    let (expected, found) = (describe(original), describe(restored));
    let seconds = original.clock_seconds();
    for ((what, expected), (other, found)) in expected.iter().zip(&found) {
        assert_eq!(
            (what, expected),
            (other, found),
            "first difference at {seconds} s"
        );
    }
    assert_eq!(expected.len(), found.len(), "at {seconds} s");
}

fn leak(name: &str) -> &'static VehicleFile {
    Box::leak(Box::new(vehicle_file(name)))
}

#[test]
fn a_day_of_traffic_goes_on_the_same() {
    let route = "routes/test_yard";
    let track_file = read_track(&content(route)).unwrap();
    let services: ServicesFile = read_file(&content(&format!("{route}/services.ron"))).unwrap();
    let yard: YardFile = read_file(&content(&format!("{route}/yard.ron"))).unwrap();
    let rules: SignallingFile = read_file(&content("signalling/france.ron")).unwrap();
    let z27500 = leak("z27500");
    let wagon = leak("eaos_wagon");
    let size = ConsistSize {
        length: z27500.shape.length,
        maximum_speed_kilometres_per_hour: 160.0,
    };
    let sizes: BTreeMap<String, ConsistSize> = [("z27500_4_cars".to_owned(), size)].into();
    let mut make_train = |_: TrainId, _: &str, path, front_distance, start: &_| {
        Train::new(path, front_distance, &[z27500], start)
    };

    let mut world = World::with_signalling(Track::new(&track_file).unwrap(), rules.clone());
    world.start_seconds = 7.0 * 3600.0;
    world.level_crossings = vec![crossing(&world.track)];
    for (id, entry) in WAGONS.into_iter().zip(&yard.standing_trains) {
        let siding = yard
            .sidings
            .iter()
            .find(|siding| siding.id == entry.siding)
            .unwrap();
        let front_distance =
            siding.start_distance + entry.distance + WAGON_COUNT as f64 * wagon.shape.length;
        let train = train_on(
            &world.track,
            siding.segment,
            front_distance,
            &[wagon; WAGON_COUNT],
        );
        world.add_standing_train(id, train);
    }
    let depot = &yard.sidings[2];
    let train = train_on(
        &world.track,
        depot.segment,
        depot.end_distance - 10.0,
        &[z27500],
    );
    world.trains.insert(PLAYER, train);
    world.traffic.kept_trains.insert(PLAYER);
    let mut day = DayTraffic::new(services, TrafficLevel::Heavy, sizes.clone(), &world.track);
    world.start_dispatching();
    day.start(&mut world, &mut make_train);

    while world.elapsed_seconds() < 1200.0 {
        world.step();
        day.step(&mut world, &mut make_train);
    }
    for _ in 0..(60.0 / STEP_SECONDS) as u32 {
        if world.pending_search_count() > 0 {
            break;
        }
        world.step();
        day.step(&mut world, &mut make_train);
    }
    assert!(world.pending_search_count() > 0, "no search to save");

    let vehicle_files = |id: TrainId| {
        if WAGONS.contains(&id) {
            vec![wagon; WAGON_COUNT]
        } else {
            vec![z27500]
        }
    };
    let mut restored = restore(&world, Some(rules), &vehicle_files);
    restored.level_crossings = vec![crossing(&restored.track)];
    restored.restore_level_crossings();
    let day_bytes = postcard::to_allocvec(&day.save()).unwrap();
    let mut restored_day = DayTraffic::from_saved(
        postcard::from_bytes(&day_bytes).unwrap(),
        sizes,
        &restored.track,
    );
    assert_same(&world, &restored);

    for step in 1..=(900.0 / STEP_SECONDS) as u32 {
        world.step();
        day.step(&mut world, &mut make_train);
        restored.step();
        restored_day.step(&mut restored, &mut make_train);
        if step % 1000 == 0 {
            assert_same(&world, &restored);
            assert!(
                postcard::to_allocvec(&day.save()).unwrap()
                    == postcard::to_allocvec(&restored_day.save()).unwrap(),
                "the departures of the day differ at {} s",
                world.clock_seconds()
            );
        }
    }
}

#[test]
fn coupled_wagons_saved_in_a_braking_stop_the_same() {
    let locomotive = leak("bb26000");
    let wagon = leak("eaos_wagon");
    let files = [locomotive, wagon, wagon, wagon, wagon];
    let mut world = world_with_start(0.0, &files, StartState::Ready, 20.0);
    train_mut(&mut world).vehicles[2]
        .set_goods(Some(Goods::Scrap))
        .unwrap();
    let mut orders = train(&world).controls();
    orders.brake = BrakeHandle::Apply;
    train_mut(&mut world).set_controls(&orders).unwrap();
    for _ in 0..(5.0 / STEP_SECONDS) as u32 {
        world.step();
    }
    assert!(train(&world).speed() > 1.0, "stopped before the save");

    let mut restored = restore(&world, None, &|_| files.to_vec());
    for step in 1..=(30.0 / STEP_SECONDS) as u32 {
        world.step();
        restored.step();
        if step % 100 == 0 {
            assert_same(&world, &restored);
        }
    }
}
