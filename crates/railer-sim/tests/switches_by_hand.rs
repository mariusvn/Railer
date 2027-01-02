//! The switches of the test yard set by the player.

use std::path::{Path as FilePath, PathBuf};

use railer_sim::format::read_file;
use railer_sim::format::signalling::StopRule;
use railer_sim::format::track::{NodeId, NodeKind, SegmentEnd, SegmentId, SignalId, SignalKind};
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::signals::SwitchPosition;
use railer_sim::track::{Direction, Path, Track, TrackPosition};
use railer_sim::train::{DrivenBy, Handling, StartState, Train, TrainId, TrainStart};
use railer_sim::world::{Event, STEP_SECONDS, World};

const LOCOMOTIVE: TrainId = TrainId(1);
const WAGONS: TrainId = TrainId(2);

fn content(path: &str) -> PathBuf {
    FilePath::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(path)
}

fn yard_world() -> World {
    let track_file = read_file(&content("routes/test_yard/track.ron")).unwrap();
    let rules = read_file(&content("signalling/france.ron")).unwrap();
    World::with_signalling(Track::new(&track_file).unwrap(), rules)
}

/// Its front at this distance from the start of the segment, facing this way.
fn train_at(
    world: &World,
    segment: u32,
    direction: Direction,
    distance: f64,
    vehicle: &str,
    count: usize,
) -> Train {
    let segment = SegmentId(segment);
    let length = world.track.segment(segment).unwrap().length();
    let (origin, front_distance) = match direction {
        Direction::Forward => (0.0, distance),
        Direction::Backward => (length, length - distance),
    };
    let position = |distance| TrackPosition { segment, distance };
    let path = Path::find(
        &world.track,
        position(origin),
        direction,
        &[position(distance)],
    )
    .unwrap();
    let file: VehicleFile =
        read_file(&content(&format!("vehicles/{vehicle}/vehicle.ron"))).unwrap();
    let start = TrainStart {
        driven_by: DrivenBy::Player,
        state: StartState::Ready,
        handling: Handling::Easy,
        speed: 0.0,
        is_service_brake_applied: false,
    };
    Train::new(path, front_distance, &vec![&file; count], &start).unwrap()
}

fn switch_with_stem(world: &World, stem: SegmentEnd) -> NodeId {
    let mut switches = world.track.switches().iter();
    let found = switches
        .find(|node| matches!(node.kind, NodeKind::Switch { stem: end, .. } if end == stem));
    found.unwrap().id
}

/// The locomotive is moved at this speed, positive forward, whatever its controls say.
fn drive(world: &mut World, speed: f64, seconds: f64) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..(seconds / STEP_SECONDS) as u32 {
        for vehicle in &mut world.trains.get_mut(&LOCOMOTIVE).unwrap().vehicles {
            vehicle.speed = speed;
        }
        world.step();
        events.extend_from_slice(&world.events);
    }
    events
}

fn segment_at(world: &World, distance: f64) -> u32 {
    let path = world.trains[&LOCOMOTIVE].travel_path();
    path.locate(&world.track, distance).0.segment.0
}

fn front_segment(world: &World) -> u32 {
    segment_at(world, world.trains[&LOCOMOTIVE].front_distance())
}

fn rear_segment(world: &World) -> u32 {
    segment_at(world, world.trains[&LOCOMOTIVE].rear_distance())
}

fn goes_by(path: &Path, segment: u32) -> bool {
    path.segments().any(|run| run.segment.0 == segment)
}

fn locomotive_alone(segment: u32, direction: Direction, distance: f64) -> World {
    let mut world = yard_world();
    let train = train_at(&world, segment, direction, distance, "bb26000", 1);
    world.trains.insert(LOCOMOTIVE, train);
    world.set_by_hand();
    world.step();
    world
}

#[test]
fn the_train_goes_where_the_switches_are_set() {
    // Toward the switch at the end of segment 238, thrown while moving.
    let mut world = locomotive_alone(238, Direction::Forward, 2680.0);
    let node = switch_with_stem(&world, SegmentEnd::End(SegmentId(238)));
    assert!(goes_by(&world.present_ways(LOCOMOTIVE).unwrap()[0], 239));
    drive(&mut world, 5.0, 2.0);
    assert_eq!(world.throw_switch(node).unwrap(), SwitchPosition::Diverging);
    drive(&mut world, 5.0, 20.0);
    assert_eq!(front_segment(&world), 284);
    assert!(goes_by(&world.trips[&LOCOMOTIVE].path, 284));
    let refusal = world.throw_switch(node).unwrap_err().to_string();
    assert_eq!(refusal, "A vehicle stands on this switch");

    // Behind a train that is pushed back.
    let mut world = locomotive_alone(238, Direction::Backward, 2700.0);
    world.throw_switch(node).unwrap();
    world.step();
    assert!(goes_by(&world.present_ways(LOCOMOTIVE).unwrap()[1], 284));
    drive(&mut world, -5.0, 18.0);
    assert_eq!(rear_segment(&world), 284);

    // Met from its through branch while set for the other one: it moves by itself.
    let mut world = locomotive_alone(239, Direction::Backward, 100.0);
    world.throw_switch(node).unwrap();
    drive(&mut world, 5.0, 30.0);
    assert_eq!(front_segment(&world), 238);
    let state = world.signalling.switch_position(node).unwrap();
    assert_eq!(state.position, SwitchPosition::Through);
}

#[test]
fn wagons_are_reached_past_a_signal_and_the_end_of_the_track_is_hit_once() {
    let mut world = yard_world();
    let wagons = train_at(&world, 238, Direction::Forward, 300.0, "eaos_wagon", 2);
    world.add_standing_train(WAGONS, wagons);
    let locomotive = train_at(&world, 238, Direction::Backward, 480.0, "bb26000", 1);
    world.trains.insert(LOCOMOTIVE, locomotive);
    world.set_by_hand();
    world.step();
    let signal: SignalId = world
        .track
        .signals()
        .iter()
        .find(|signal| signal.name == "C8" && signal.segment == SegmentId(238))
        .unwrap()
        .id;
    assert_eq!(
        world.signalling.aspect(signal).stop,
        Some(StopRule::ThenOnSight)
    );

    let mut events = drive(&mut world, 5.0, 30.0);
    for _ in 0..200 {
        if world.coupling_candidate(LOCOMOTIVE).is_some() {
            break;
        }
        events.extend(drive(&mut world, 0.4, 0.5));
    }
    assert!(events.iter().any(|event| matches!(
        event,
        Event::SignalPassed { signal: passed, .. } if *passed == signal
    )));
    for event in &events {
        if let Event::SignalPassed { aspect, .. } = event {
            assert_ne!(
                world.signalling.aspect_at(*aspect).stop,
                Some(StopRule::Absolute)
            );
        }
    }
    world.couple(LOCOMOTIVE, WAGONS).unwrap();
    world.step();
    assert!(world.trips.contains_key(&LOCOMOTIVE));

    // The dead end of a track of the depot, 215 m long.
    let mut world = locomotive_alone(520, Direction::Forward, 200.0);
    let hits: Vec<f64> = drive(&mut world, 1.0, 25.0)
        .into_iter()
        .filter_map(|event| match event {
            Event::TrackEndHit { speed, .. } => Some(speed),
            _ => None,
        })
        .collect();
    assert_eq!(hits.len(), 1);
    assert!((0.5..1.1).contains(&hits[0]), "{}", hits[0]);
}

#[test]
fn a_shunting_train_at_21_kilometres_per_hour_is_not_stopped_before_an_open_signal() {
    const LOCOMOTIVE_LENGTH: f64 = 20.0;
    let mut reached_count = 0;
    for signal in yard_world().track.signals() {
        let direction = signal.direction.into();
        let track_length = yard_world().track.segment(signal.segment).unwrap().length();
        let (front, left_behind) = match direction {
            Direction::Forward => (signal.distance - 2.0, signal.distance - 2.0),
            Direction::Backward => {
                let front = signal.distance + 2.0;
                (front, track_length - front)
            }
        };
        if signal.kind != SignalKind::Shunting || left_behind < LOCOMOTIVE_LENGTH {
            continue;
        }
        let mut world = locomotive_alone(signal.segment.0, direction, front);
        let mut passed_count = 0;
        for _ in 0..60 {
            let events = drive(&mut world, 21.0 / 3.6, 1.0);
            let passed = |event: &&Event| matches!(event, Event::SignalPassed { .. });
            passed_count += events.iter().filter(passed).count();
            // The other systems brake too: nobody acknowledges the signals here.
            let state = world.trains[&LOCOMOTIVE].speed_control().unwrap();
            assert!(!state.is_emergency_braking, "{}: {state:?}", signal.name);
        }
        reached_count += u32::from(passed_count >= 2);
    }
    assert!(reached_count > 0);
}
