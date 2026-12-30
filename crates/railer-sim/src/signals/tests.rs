use std::path::Path as FilePath;

use super::*;
use crate::format::track::{PlatformId, SegmentId, TrackFile};
use crate::format::vehicle::VehicleFile;
use crate::format::{parse, read_file};
use crate::track::{Direction, TrackPosition};
use crate::train::{DrivenBy, Handling, StartState, TrainStart};
use crate::trip::{PlatformCall, Trip};
use crate::world::World;

/// A line going north, and a siding on its right after 4,200 m. Odd signals are for the trains going
/// north, the usual direction, and even ones for those going south.
const TRACK: &str = r#"(
    version: 1,
    segments: [
        (
            id: 1,
            start: (east: 0, north: 0, height: 0, heading_degrees: 0),
            layout: [Straight(length: 4200)],
            profile: [Gradient(length: 4200, per_mille: 0)],
        ),
        (
            id: 2,
            start: (east: 0, north: 4200, height: 0, heading_degrees: 0),
            layout: [Straight(length: 3000)],
            profile: [Gradient(length: 3000, per_mille: 0)],
        ),
        (
            id: 3,
            start: (east: 0, north: 4200, height: 0, heading_degrees: 0),
            layout: [
                Arc(length: 40, radius: 500),
                Straight(length: 20),
                Arc(length: 40, radius: -500),
                Straight(length: 400),
            ],
            profile: [Gradient(length: 500, per_mille: 0)],
        ),
    ],
    nodes: [
        (id: 1, kind: TrackEnd(Start(1))),
        (id: 2, kind: Switch(stem: End(1), through: Start(2), diverging: Start(3))),
        (id: 3, kind: TrackEnd(End(2))),
        (id: 4, kind: TrackEnd(End(3))),
    ],
    speed_limits: [
        (segment: 1, start_distance: 0, end_distance: 4200, kilometres_per_hour: 160),
        (segment: 2, start_distance: 0, end_distance: 3000, kilometres_per_hour: 160),
        (segment: 3, start_distance: 0, end_distance: 500, kilometres_per_hour: 40),
    ],
    platforms: [
        (
            id: 1, station: "South", track: "1", segment: 1,
            start_distance: 300, end_distance: 600, side: Left, height: 0.55,
        ),
        (
            id: 2, station: "North", track: "2", segment: 3,
            start_distance: 200, end_distance: 450, side: Right, height: 0.55,
        ),
    ],
    signals: [
        (id: 1, name: "S1", kind: Block, segment: 1, distance: 1000, direction: Forward, mount: Left),
        (id: 3, name: "S3", kind: Block, segment: 1, distance: 2500, direction: Forward, mount: Left, shows_reduced_speed: 30),
        (id: 5, name: "C5", kind: ProtectedStop, segment: 1, distance: 4100, direction: Forward, mount: Left, shows_reduced_speed: 30),
        (id: 7, name: "S7", kind: Block, segment: 2, distance: 1500, direction: Forward, mount: Left),
        (id: 9, name: "Cv9", kind: Shunting, segment: 3, distance: 480, direction: Forward, mount: Left),
        (id: 2, name: "S2", kind: Block, segment: 1, distance: 2400, direction: Backward, mount: Above),
        (id: 11, name: "Cv11", kind: Shunting, segment: 1, distance: 4185, direction: Forward, mount: Right),
        (id: 4, name: "Cv4", kind: Shunting, segment: 3, distance: 150, direction: Backward, mount: Left),
    ],
)"#;
const SWITCH: NodeId = NodeId(2);
const LINE: u32 = 2;
const SIDING: u32 = 3;
const NORTHBOUND: TrainId = TrainId(1);
const SOUTHBOUND: TrainId = TrainId(2);

fn content(path: &str) -> std::path::PathBuf {
    FilePath::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(path)
}

/// With the rules of the game.
fn world() -> World {
    let track = Track::new(&parse::<TrackFile>(TRACK).unwrap()).unwrap();
    World::with_signalling(track, read_file(&content("signalling/france.ron")).unwrap())
}

fn train(path: Path, front_distance: f64) -> Train {
    let vehicle: VehicleFile = read_file(&content("vehicles/z27500/vehicle.ron")).unwrap();
    let start = TrainStart {
        driven_by: DrivenBy::Player,
        state: StartState::Cold,
        handling: Handling::Manual,
        speed: 0.0,
        is_service_brake_applied: false,
    };
    Train::new(path, front_distance, &[&vehicle], &start).unwrap()
}

fn path(world: &World, from: u32, direction: Direction, to: u32) -> Path {
    let position = |segment| TrackPosition {
        segment: SegmentId(segment),
        distance: 0.0,
    };
    Path::find(&world.track, position(from), direction, &[position(to)]).unwrap()
}

/// Moves a train to a distance along its path, forwards or backwards, whatever the signals show.
fn drive_to(world: &mut World, id: TrainId, front_distance: f64) -> Vec<Event> {
    let is_forward = front_distance > world.trains[&id].front_distance();
    let mut events = Vec::new();
    while (world.trains[&id].front_distance() < front_distance) == is_forward {
        for vehicle in &mut world.trains.get_mut(&id).unwrap().vehicles {
            vehicle.speed = if is_forward { 50.0 } else { -50.0 };
        }
        world.step();
        events.append(&mut world.events);
    }
    for vehicle in &mut world.trains.get_mut(&id).unwrap().vehicles {
        vehicle.speed = 0.0;
    }
    events
}

fn aspects<const COUNT: usize>(world: &World, signals: [u32; COUNT]) -> [&str; COUNT] {
    signals.map(|signal| world.signalling.aspect(SignalId(signal)).name.as_str())
}

fn passed_aspects<'a>(world: &'a World, events: &[Event]) -> Vec<&'a str> {
    events
        .iter()
        .filter_map(|event| match *event {
            Event::SignalPassed { aspect, .. } => {
                Some(world.signalling.aspect_at(aspect).name.as_str())
            }
            _ => None,
        })
        .collect()
}

#[test]
fn signals_close_behind_a_train_and_open_one_block_later() {
    let mut world = world();
    let path = path(&world, 1, Direction::Forward, LINE);
    world.trains.insert(NORTHBOUND, train(path, 900.0));
    world.step();
    assert_eq!(aspects(&world, [1, 3, 5, 7]), ["Voie libre"; 4]);

    let events = drive_to(&mut world, NORTHBOUND, 1100.0);
    assert_eq!(passed_aspects(&world, &events), ["Voie libre"]);
    assert_eq!(aspects(&world, [1, 3]), ["Sémaphore", "Voie libre"]);

    drive_to(&mut world, NORTHBOUND, 2600.0);
    assert_eq!(aspects(&world, [1, 3]), ["Avertissement", "Sémaphore"]);
    drive_to(&mut world, NORTHBOUND, 4190.0);
    assert_eq!(
        aspects(&world, [1, 3, 5]),
        ["Voie libre", "Avertissement", "Carré"]
    );
    let train = &world.trains[&NORTHBOUND];
    let (signal, metres) = world
        .signalling
        .next_signal(train.travel_path(), train.front_distance())
        .unwrap();
    assert_eq!(signal, SignalId(7));
    assert!((metres + train.front_distance() - 5700.0).abs() < 1e-6);
}

#[test]
fn a_route_waits_until_the_switch_is_released_behind_the_other_train() {
    let mut world = world();
    let line = path(&world, 1, Direction::Forward, LINE);
    let from_siding = path(&world, SIDING, Direction::Backward, 1);
    world.trains.insert(NORTHBOUND, train(line, 3000.0));
    world.trains.insert(SOUTHBOUND, train(from_siding, 340.0));
    let switch = |world: &World| world.signalling.switch_position(SWITCH).unwrap();
    let is_kept_for_the_line = |world: &World| {
        let state = switch(world);
        state.position == SwitchPosition::Through && state.moved_share == 1.0 && state.is_locked
    };

    for _ in 0..1000 {
        world.step();
    }
    assert!(is_kept_for_the_line(&world));
    assert_eq!(
        aspects(&world, [5, 4, 2]),
        ["Voie libre", "Carré violet", "Sémaphore"]
    );
    // On the switch, with the rear still on it.
    drive_to(&mut world, NORTHBOUND, 4260.0);
    assert!(is_kept_for_the_line(&world));

    drive_to(&mut world, NORTHBOUND, 4500.0);
    world.step();
    let state = switch(&world);
    assert_eq!(state.position, SwitchPosition::Diverging);
    assert!(state.moved_share < 1.0 && !state.is_locked);
    assert_eq!(aspects(&world, [4]), ["Carré violet"]);

    let mut events = Vec::new();
    for _ in 0..500 {
        world.step();
        events.append(&mut world.events);
    }
    assert!(switch(&world).is_locked);
    assert!(events.contains(&Event::RouteSet {
        train: SOUTHBOUND,
        signal: SignalId(4),
    }));
    // The track now runs south: the signals of its usual direction are closed.
    assert_eq!(
        aspects(&world, [4, 2, 3, 5]),
        ["Manœuvre", "Voie libre", "Sémaphore", "Carré"]
    );
}

#[test]
fn a_trip_opens_its_way_up_to_its_last_platform() {
    let mut world = world();
    let calls = [1, 2].map(|platform| PlatformCall {
        platform: PlatformId(platform),
        is_stop: true,
    });
    let trip = Trip::find(&world.track, &calls, 72.8).unwrap();
    let start_distance = trip.start_distance().unwrap();
    world
        .trains
        .insert(NORTHBOUND, train(trip.path, start_distance));
    world.step();
    let way_to_siding = [
        "Voie libre",
        "Ralentissement 30",
        "Rappel 30 et avertissement",
        "Carré violet",
    ];
    assert_eq!(aspects(&world, [1, 3, 5, 9]), way_to_siding);

    // The shunting signal opens for the train, but is not for its driver.
    let mut events = drive_to(&mut world, NORTHBOUND, 4150.0);
    assert_eq!(
        aspects(&world, [5, 11, 9]),
        ["Carré", "Manœuvre", "Carré violet"]
    );
    let train = &world.trains[&NORTHBOUND];
    let next_signal = world
        .signalling
        .next_signal(train.travel_path(), train.front_distance());
    assert_eq!(next_signal.unwrap().0, SignalId(9));
    events.extend(drive_to(&mut world, NORTHBOUND, 4300.0));
    let passed = passed_aspects(&world, &events);
    assert_eq!(passed, way_to_siding[..3]);

    drive_to(&mut world, NORTHBOUND, 4640.0);
    assert_eq!(aspects(&world, [5, 9]), ["Carré", "Carré violet"]);
    // Back before the signal: its route is asked again.
    drive_to(&mut world, NORTHBOUND, 4000.0);
    assert_eq!(aspects(&world, [5, 9]), way_to_siding[2..]);
    // Too far: whatever happens, nothing opens past the end of the trip.
    drive_to(&mut world, NORTHBOUND, 4690.0);
    assert_eq!(aspects(&world, [9]), ["Carré violet"]);
}

#[test]
fn a_train_stops_before_the_signal_inside_its_platform() {
    let signals_of_platforms = r#"signals: [
        (id: 13, name: "C13", kind: ProtectedStop, segment: 1, distance: 560, direction: Forward, mount: Left),
        (id: 15, name: "C15", kind: ProtectedStop, segment: 3, distance: 400, direction: Forward, mount: Left),"#;
    let text = TRACK.replacen("signals: [", signals_of_platforms, 1);
    let mut world = World::with_signalling(
        Track::new(&parse::<TrackFile>(&text).unwrap()).unwrap(),
        read_file(&content("signalling/france.ron")).unwrap(),
    );
    let calls = [1, 2].map(|platform| PlatformCall {
        platform: PlatformId(platform),
        is_stop: true,
    });
    let trip = Trip::find(&world.track, &calls, 72.8).unwrap();
    let start_distance = trip.start_distance().unwrap();
    let end_distance = trip.stops[1].end_distance;
    assert!(start_distance < 560.0);
    assert_eq!(trip.platforms[1].end_distance, end_distance);

    world
        .trains
        .insert(NORTHBOUND, train(trip.path.clone(), start_distance));
    let events = drive_to(&mut world, NORTHBOUND, end_distance);
    assert_eq!(
        passed_aspects(&world, &events),
        [
            "Voie libre",
            "Voie libre",
            "Ralentissement 30",
            "Rappel 30 et avertissement"
        ]
    );
    assert_eq!(aspects(&world, [15, 9]), ["Carré", "Carré violet"]);
    let train = &world.trains[&NORTHBOUND];
    let assessment = trip
        .assess_stop(train.rear_distance(), train.front_distance())
        .unwrap();
    assert_eq!(assessment.stop_index, 1);
    assert!(assessment.distance_to_end.abs() < 1.0);

    // Too long to stand before the second signal: such a train uses the whole platform.
    let long_trip = Trip::find(&world.track, &calls, 240.0);
    assert!(long_trip.is_ok_and(|trip| trip.stops[1].end_distance == 4650.0));
}

fn give_trip(world: &mut World, id: TrainId, path: Path, front_distance: f64) {
    let trip = Trip::along(&world.track, path);
    world.give_trip(id, trip, front_distance).unwrap();
}

#[test]
fn a_new_trip_keeps_the_routes_of_the_same_way_and_moves_the_switches_at_their_speed() {
    let mut world = world();
    let line = path(&world, 1, Direction::Forward, LINE);
    world.trains.insert(NORTHBOUND, train(line.clone(), 3000.0));
    world.step();
    let route = RouteState {
        train: NORTHBOUND,
        entry: SignalId(5),
        exit: None,
        is_locked: true,
    };
    assert!(world.signalling.routes().eq([route]));

    let trip = Trip::along(&world.track, line.clone());
    assert!(world.give_trip(NORTHBOUND, trip, 3010.0).is_err());

    // The same way, to another destination.
    let mut same_way = line;
    same_way.destination = Some(4190.0);
    give_trip(&mut world, NORTHBOUND, same_way, 3000.0);
    world.step();
    assert!(world.signalling.routes().eq([route]));
    assert!(world.events.is_empty());

    let to_siding = path(&world, 1, Direction::Forward, SIDING);
    give_trip(&mut world, NORTHBOUND, to_siding, 3000.0);
    world.step();
    let state = world.signalling.switch_position(SWITCH).unwrap();
    assert_eq!(state.position, SwitchPosition::Diverging);
    assert!(state.moved_share < 1.0);
    for _ in 0..500 {
        world.step();
    }
    assert!(world.signalling.routes().eq([route]));
}

#[test]
fn a_new_trip_waits_for_its_way_before_departing() {
    let mut world = world();
    let short = path(&world, LINE, Direction::Backward, LINE);
    let south = path(&world, LINE, Direction::Backward, 1);
    let to_siding = path(&world, 1, Direction::Forward, SIDING);
    world.trains.insert(SOUTHBOUND, train(short, 1000.0));
    world.step();
    give_trip(&mut world, SOUTHBOUND, south, 1000.0);
    world.trains.insert(NORTHBOUND, train(to_siding, 3000.0));
    world.step();
    assert!(!world.signalling.may_depart(SOUTHBOUND));
    let state = world.signalling.switch_position(SWITCH).unwrap();
    assert_eq!(state.position, SwitchPosition::Diverging);

    drive_to(&mut world, NORTHBOUND, 4640.0);
    world.step();
    assert!(world.signalling.may_depart(SOUTHBOUND));
    let state = world.signalling.switch_position(SWITCH).unwrap();
    assert_eq!(state.position, SwitchPosition::Through);
}

#[test]
fn a_train_that_changes_cab_holds_nothing_ahead_until_it_gets_a_trip() {
    let mut world = world();
    let to_siding = path(&world, 1, Direction::Forward, SIDING);
    world.trains.insert(NORTHBOUND, train(to_siding, 3000.0));
    drive_to(&mut world, NORTHBOUND, 4600.0);
    world.change_cab(NORTHBOUND, Handling::Easy).unwrap();
    world.events.clear();
    for _ in 0..500 {
        world.step();
        assert!(
            !world
                .events
                .iter()
                .any(|event| matches!(event, Event::SwitchMoved { .. }))
        );
    }
    assert!(!world.signalling.may_depart(NORTHBOUND));
    assert!(world.signalling.routes().next().is_none());

    // Another train leaves the switch set for the line.
    let line = path(&world, 1, Direction::Forward, LINE);
    world.trains.insert(SOUTHBOUND, train(line, 3000.0));
    for _ in 0..500 {
        world.step();
    }
    world.remove_train(SOUTHBOUND);
    world.step();
    let state = world.signalling.switch_position(SWITCH).unwrap();
    assert_eq!(state.position, SwitchPosition::Through);

    let south = path(&world, SIDING, Direction::Backward, 1);
    let train = &world.trains[&NORTHBOUND];
    let (position, _) = train
        .travel_path()
        .locate(&world.track, train.front_distance());
    give_trip(&mut world, NORTHBOUND, south, 500.0 - position.distance);
    world.step();
    let state = world.signalling.switch_position(SWITCH).unwrap();
    assert_eq!(state.position, SwitchPosition::Diverging);
    assert!(state.moved_share < 1.0);
    for _ in 0..500 {
        world.step();
    }
    assert!(world.signalling.may_depart(NORTHBOUND));
    assert_eq!(
        aspects(&world, [4, 2, 3, 5]),
        ["Manœuvre", "Voie libre", "Sémaphore", "Carré"]
    );
}

fn assert_kept_blocks_are_right(world: &World) {
    let signalling = &world.signalling;
    signalling
        .interlocking
        .as_ref()
        .unwrap()
        .assert_matches_full_computation(&world.track, &signalling.signals);
}

/// One step at a time, checking after each of them.
fn drive_checked(world: &mut World, id: TrainId, front_distance: f64) {
    while world.trains[&id].front_distance() < front_distance {
        let next_distance = world.trains[&id].front_distance() + 0.01;
        drive_to(world, id, next_distance);
        assert_kept_blocks_are_right(world);
    }
}

#[test]
fn kept_blocks_match_a_full_computation_while_trains_cross_the_switch() {
    let mut world = world();
    let to_siding = path(&world, 1, Direction::Forward, SIDING);
    let south = path(&world, LINE, Direction::Backward, 1);
    world.trains.insert(NORTHBOUND, train(to_siding, 900.0));
    world.trains.insert(SOUTHBOUND, train(south, 100.0));
    world.step();
    assert_kept_blocks_are_right(&world);

    drive_checked(&mut world, NORTHBOUND, 4640.0);
    for _ in 0..500 {
        world.step();
        assert_kept_blocks_are_right(&world);
    }
    drive_checked(&mut world, SOUTHBOUND, 3500.0);
    world.remove_train(NORTHBOUND);
    world.step();
    assert_kept_blocks_are_right(&world);
}

/// Needs the signals of the real route.
#[test]
fn free_ways_of_the_real_route_never_slow_a_train() {
    let platforms = [
        ("Vic-Mireval 1 to Sète B", [2, 6], vec!["Avertissement"]),
        (
            "Vic-Mireval 1 to Sète A",
            [2, 5],
            vec!["Ralentissement 30", "Rappel 30 et avertissement"],
        ),
        ("Sète C to Vic-Mireval 2", [7, 1], vec![]),
    ];
    for (name, calls, last_aspects) in platforms {
        let file = read_file(&content("routes/vic_mireval_sete/track.ron")).unwrap();
        let mut world = World::with_signalling(
            Track::new(&file).unwrap(),
            read_file(&content("signalling/france.ron")).unwrap(),
        );
        let calls = calls.map(|platform| PlatformCall {
            platform: PlatformId(platform),
            is_stop: true,
        });
        let trip = Trip::find(&world.track, &calls, 72.8).unwrap();
        let start_distance = trip.start_distance().unwrap();
        let end_distance = trip.stops[1].end_distance - 2.0;
        world
            .trains
            .insert(NORTHBOUND, train(trip.path, start_distance));
        let events = drive_to(&mut world, NORTHBOUND, end_distance);
        let passed = passed_aspects(&world, &events);
        assert!(passed.len() >= 8, "{name}: {passed:?}");
        assert!(passed.ends_with(&last_aspects), "{name}: {passed:?}");
        let before = &passed[..passed.len() - last_aspects.len()];
        assert!(
            before
                .iter()
                .all(|aspect| ["Voie libre", "Jaune clignotant"].contains(aspect)),
            "{name}: {passed:?}"
        );
    }
}
