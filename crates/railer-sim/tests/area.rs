//! A train that runs along the line while the area follows it.

use std::collections::BTreeSet;
use std::path::{Path as FilePath, PathBuf};
use std::sync::Arc;

use railer_sim::area::Area;
use railer_sim::format::read_file;
use railer_sim::format::route_files::{parse_index, parse_route, parse_track, read_from};
use railer_sim::format::signalling::SignallingFile;
use railer_sim::format::squares::SquareId;
use railer_sim::format::track::SegmentId;
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::signals::SwitchPosition;
use railer_sim::track::{Direction, Path, Track, TrackPosition};
use railer_sim::train::{DrivenBy, Handling, StartState, Train, TrainId, TrainStart};
use railer_sim::world::{Event, STEP_SECONDS, World};

const LOCOMOTIVE: TrainId = TrainId(1);
const WAGON: TrainId = TrainId(2);
/// Metres per second: much faster than any train of the line, to go far in a short test.
const SPEED: f64 = 200.0;
/// From Lunel towards Narbonne.
const METRES: f64 = 105_000.0;
/// In the depot of Nîmes, which the area leaves behind.
const SIDING: (u32, f64) = (514, 100.0);

fn content(path: &str) -> PathBuf {
    FilePath::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(path)
}

fn train_at(
    track: &Track,
    segment: SegmentId,
    direction: Direction,
    distance: f64,
    vehicle: &str,
) -> Train {
    let length = track.segment(segment).unwrap().length();
    let (origin, front_distance) = match direction {
        Direction::Forward => (0.0, distance),
        Direction::Backward => (length, length - distance),
    };
    let position = |distance| TrackPosition { segment, distance };
    let path = Path::find(track, position(origin), direction, &[position(distance)]).unwrap();
    let file: VehicleFile =
        read_file(&content(&format!("vehicles/{vehicle}/vehicle.ron"))).unwrap();
    let start = TrainStart {
        driven_by: DrivenBy::Player,
        state: StartState::Ready,
        handling: Handling::Easy,
        speed: 0.0,
        is_service_brake_applied: false,
    };
    Train::new(path, front_distance, &[&file], &start).unwrap()
}

fn place_of(world: &World) -> [f64; 2] {
    let train = &world.trains[&LOCOMOTIVE];
    let pose = train
        .travel_path()
        .pose_at(&world.track, train.front_distance());
    [pose.position.x, -pose.position.z]
}

/// Everything that passed, until the end of the step.
fn step(world: &mut World) -> Vec<Event> {
    for vehicle in &mut world.trains.get_mut(&LOCOMOTIVE).unwrap().vehicles {
        vehicle.speed = SPEED;
    }
    world.step();
    world.events.clone()
}

#[test]
fn a_train_runs_the_same_when_the_area_follows_it() {
    let directory = content("routes/avignon_narbonne");
    let read = read_from(&directory, &directory);
    let route = parse_route(&read).unwrap();
    let index = parse_index(&read).unwrap();
    let rules: SignallingFile = read_file(&content("signalling/france.ron")).unwrap();
    let track_of = |squares: Option<&BTreeSet<SquareId>>| {
        let file = parse_track(&route, &read, squares).unwrap();
        Arc::new(Track::new(&file).unwrap())
    };

    let whole_track = track_of(None);
    let mut platforms = whole_track.platforms().iter();
    let start = platforms
        .find(|platform| platform.station == "Lunel" && platform.track == "1")
        .unwrap();
    let start_place = whole_track.segment(start.segment).unwrap();
    let start_place = start_place.pose_at(start.start_distance).position;
    let mut squares = index.around(&[[start_place.x, -start_place.z]], &BTreeSet::new());
    assert!(squares.len() < index.squares.len());

    let [mut whole, mut moving] =
        [Arc::clone(&whole_track), track_of(Some(&squares))].map(|track| {
            let mut world = World::with_signalling(Arc::clone(&track), rules.clone());
            let front = (
                start.segment,
                Direction::Backward,
                start.start_distance + 100.0,
            );
            let locomotive = train_at(&track, front.0, front.1, front.2, "bb26000");
            world.trains.insert(LOCOMOTIVE, locomotive);
            let segment = SegmentId(SIDING.0);
            let wagon = train_at(&track, segment, Direction::Forward, SIDING.1, "eaos_wagon");
            world.add_standing_train(WAGON, wagon);
            world.set_by_hand();
            world.step();
            world
        });
    // Near the wagon.
    let node = moving
        .track
        .switches()
        .iter()
        .map(|node| node.id)
        .find(|&node| {
            let place = moving.track.node(node).unwrap().position;
            let path = moving.trains[&WAGON].travel_path();
            let wagon = path.pose_at(&moving.track, 0.0).position;
            (50.0..1000.0).contains(&place.distance(wagon))
        })
        .unwrap();
    for world in [&mut whole, &mut moving] {
        world.throw_switch(node).unwrap();
    }

    let (mut change_count, mut has_slept) = (0, false);
    for number in 0..(METRES / SPEED / STEP_SECONDS) as u32 {
        let events = [step(&mut whole), step(&mut moving)];
        assert_eq!(events[0], events[1], "step {number}");
        if number % 50 != 0 {
            continue;
        }
        assert_eq!(place_of(&whole), place_of(&moving), "step {number}");
        let wanted = index.around(&[place_of(&moving)], &squares);
        if wanted != squares {
            let area = Area::new(
                track_of(Some(&wanted)),
                Some(rules.clone()),
                true,
                Vec::new(),
            );
            assert_same_signals(&whole, &moving);
            moving.change_area(area).unwrap();
            squares = wanted;
            change_count += 1;
            has_slept |= moving.sleeping_trains.contains_key(&WAGON);
            assert_same_signals(&whole, &moving);
        }
    }
    assert!(change_count > 1 && has_slept);
    assert!(moving.signalling.switch_position(node).is_none());

    // Back where the wagon stands.
    let area = Area::new(whole_track, Some(rules), true, Vec::new());
    moving.change_area(area).unwrap();
    assert!(moving.sleeping_trains.is_empty());
    for world in [&whole, &moving] {
        let state = world.signalling.switch_position(node).unwrap();
        assert_eq!(state.position, SwitchPosition::Diverging);
    }
    let fronts = [&whole, &moving].map(|world| world.trains[&WAGON].vehicles[0].front_distance);
    assert_eq!(fronts[0], fronts[1]);
    step(&mut whole);
    step(&mut moving);
    assert_same_signals(&whole, &moving);
}

/// Those that a train can see or depend on.
fn assert_same_signals(whole: &World, moving: &World) {
    let [east, north] = place_of(moving);
    let mut count = 0;
    for signal in moving.track.signals() {
        let segment = moving.track.segment(signal.segment).unwrap();
        let place = segment.pose_at(signal.distance).position;
        if (place.x - east).hypot(place.z + north) < 30_000.0 {
            let aspects = [whole, moving].map(|world| &world.signalling.aspect(signal.id).name);
            assert_eq!(aspects[0], aspects[1], "{:?}", signal.id);
            count += 1;
        }
    }
    assert!(count > 20);
}
