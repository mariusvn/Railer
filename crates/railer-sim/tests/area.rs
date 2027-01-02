//! A train that runs along the line while the area follows it.

use std::collections::BTreeSet;
use std::path::{Path as FilePath, PathBuf};
use std::sync::Arc;

use railer_sim::area::Area;
use railer_sim::contracts::ContractBook;
use railer_sim::format::read_file;
use railer_sim::format::route_files::{
    parse_index, parse_network, parse_route, parse_track, read_from,
};
use railer_sim::format::signalling::SignallingFile;
use railer_sim::format::squares::SquareId;
use railer_sim::format::track::{NodeId, SegmentId};
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::format::yard::YardFile;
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
            let area = Area::new(track_of(Some(&wanted)), Some(rules.clone()), true);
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
    let area = Area::new(whole_track, Some(rules), true);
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

#[test]
fn the_wagons_out_of_the_area_still_have_contracts() {
    let directory = content("routes/avignon_narbonne");
    let read = read_from(&directory, &directory);
    let route = parse_route(&read).unwrap();
    let rules: SignallingFile = read_file(&content("signalling/france.ron")).unwrap();
    let yard: YardFile = read_file(&directory.join("yard.ron")).unwrap();
    let track_of = |squares: Option<&BTreeSet<SquareId>>| {
        let file = parse_track(&route, &read, squares).unwrap();
        Arc::new(Track::new(&file).unwrap())
    };
    let network = Arc::new(parse_network(&read).unwrap());
    let whole = track_of(None);
    for (id, segment) in whole.segments() {
        let known = network.segment(id).unwrap();
        assert_eq!(known.length(), segment.length());
        let ends = [known, segment].map(|known| known.pose_at(known.length() * 0.7).position);
        assert!((ends[0].x - ends[1].x).hypot(ends[0].z - ends[1].z) < 1e-6);
    }

    // Around Perpignan, far from the depot of Nîmes.
    let index = parse_index(&read).unwrap();
    let squares = index.around(&[[-71_338.0, -84_512.0]], &BTreeSet::new());
    let mut worlds = [
        (Arc::clone(&whole), whole),
        (track_of(Some(&squares)), network),
    ]
    .map(|(track, network)| {
        let mut world = World::in_network(track, network, Some(rules.clone()));
        for (number, entry) in (10..).zip(&yard.standing_trains) {
            let siding = yard.sidings.iter().find(|siding| siding.id == entry.siding);
            let siding = siding.unwrap();
            let front = siding.start_distance + entry.distance + 20.0;
            let (segment, way) = (siding.segment, Direction::Forward);
            let wagon = train_at(&world.network, segment, way, front, "eaos_wagon");
            world.add_standing_train(TrainId(number), wagon);
        }
        world.set_by_hand();
        world
    });
    assert!(worlds[0].sleeping_trains.is_empty());
    assert!(!worlds[1].sleeping_trains.is_empty() && !worlds[1].trains.is_empty());

    let offers_of =
        |world: &World| ContractBook::default().offers(world, Some(&yard), None, None, None);
    let offers = [offers_of(&worlds[0]), offers_of(&worlds[1])];
    assert!(offers[0].len() > 5);
    for (first, second) in offers[0].iter().zip(&offers[1]) {
        assert_eq!((&first.kind, &first.to), (&second.kind, &second.to));
        assert!((first.metres - second.metres).abs() < 1.0);
    }

    // A far switch is thrown, and stays so once the area is there.
    let [whole_world, far_world] = &mut worlds;
    let near_wagon = |node: NodeId| {
        let place = far_world.network.node(node).unwrap().position;
        place.distance(
            far_world
                .network
                .segment(SegmentId(SIDING.0))
                .unwrap()
                .pose_at(0.0)
                .position,
        )
    };
    let mut switches: Vec<NodeId> = far_world
        .network
        .switches()
        .iter()
        .map(|it| it.id)
        .collect();
    switches.sort_by(|a, b| near_wagon(*a).total_cmp(&near_wagon(*b)));
    let node = switches[0];
    assert!(far_world.signalling.switch_position(node).is_none());
    assert_eq!(
        far_world.throw_switch(node).unwrap(),
        SwitchPosition::Diverging
    );
    assert_eq!(
        far_world.switch_setting(node),
        Some(SwitchPosition::Diverging)
    );
    far_world
        .change_area(Area::new(
            Arc::clone(&whole_world.track),
            Some(rules.clone()),
            true,
        ))
        .unwrap();
    let state = far_world.signalling.switch_position(node).unwrap();
    assert_eq!(state.position, SwitchPosition::Diverging);
    far_world
        .change_area(Area::new(
            track_of(Some(&squares)),
            Some(rules.clone()),
            true,
        ))
        .unwrap();
    assert_eq!(
        far_world.switch_setting(node),
        Some(SwitchPosition::Diverging)
    );

    // A far wagon can be moved by the game, as when its contract is given up.
    let sleeper = *worlds[1].sleeping_trains.keys().next().unwrap();
    for world in &mut worlds {
        let (siding, front) = world.free_place(&yard, 14.0, false).unwrap();
        world.relocate_train(sleeper, &siding, front).unwrap();
    }
    let places = worlds.each_ref().map(|world| {
        let train = world.train(sleeper).unwrap();
        train
            .body_path()
            .locate(&world.network, train.front_distance())
            .0
    });
    assert_eq!(places[0].segment, places[1].segment);
    assert_eq!(places[0].distance, places[1].distance);
}
