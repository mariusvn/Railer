//! What stops a train whose driver does not obey, and leaves the others alone.

mod common;

use common::{START_DISTANCE, train, train_mut, vehicle_file, world_with_start};
use railer_sim::format::parse;
use railer_sim::format::signalling::StopRule;
use railer_sim::format::track::{SegmentId, TrackFile};
use railer_sim::track::{Direction, Path, Track, TrackPosition};
use railer_sim::train::{
    CabLamp, DrivenBy, DriverControls, Handling, Reverser, SafetyStop, StartState, Train, TrainId,
    TrainStart,
};
use railer_sim::world::{STEP_SECONDS, World};
use railer_train::names::{controls, values};
use railer_train::{SignalBalises, TracksideMessage};

const SIGN_DISTANCE: f64 = START_DISTANCE + 100.0;
const ZONE_START: f64 = SIGN_DISTANCE + 2000.0;
const ZONE_END: f64 = ZONE_START + 500.0;

fn run(world: &mut World, seconds: f64) {
    for _ in 0..(seconds / STEP_SECONDS).round() as u32 {
        world.step();
    }
}

fn send(world: &mut World, message: TracksideMessage) {
    train_mut(world).vehicles[0].systems.receive(&message);
}

fn world_at(kilometres_per_hour: f64) -> World {
    let speed = kilometres_per_hour / 3.6;
    world_with_start(0.0, &[&vehicle_file("z27500")], StartState::Ready, speed)
}

fn change_controls(world: &mut World, change: impl FnOnce(&mut DriverControls)) {
    let mut controls = train(world).controls();
    change(&mut controls);
    train_mut(world).set_controls(&controls).unwrap();
}

/// 160 km/h, then a zone of 90 km/h that a sign announces.
fn world_before_a_slow_zone() -> World {
    let track_file: TrackFile = parse(&format!(
        "(
            version: 1,
            segments: [(
                id: 1,
                start: (east: 0, north: 0, height: 0, heading_degrees: 0),
                layout: [Straight(length: 40000)],
                profile: [Gradient(length: 40000, per_mille: 0)],
            )],
            nodes: [(id: 1, kind: TrackEnd(Start(1))), (id: 2, kind: TrackEnd(End(1)))],
            speed_limits: [
                (segment: 1, start_distance: 0, end_distance: {ZONE_START:?}, kilometres_per_hour: 160),
                (segment: 1, start_distance: {ZONE_START:?}, end_distance: {ZONE_END:?}, kilometres_per_hour: 90),
                (segment: 1, start_distance: {ZONE_END:?}, end_distance: 40000, kilometres_per_hour: 160),
            ],
            signs: [(
                id: 1,
                kind: SpeedAnnounced(90),
                segment: 1,
                distance: {SIGN_DISTANCE:?},
                direction: Forward,
                mount: Left,
            )],
        )"
    ))
    .unwrap();
    let track = Track::new(&track_file).unwrap();
    let origin = TrackPosition {
        segment: SegmentId(1),
        distance: 0.0,
    };
    let path = Path::find(&track, origin, Direction::Forward, &[]).unwrap();
    let start = TrainStart {
        driven_by: DrivenBy::Player,
        state: StartState::Ready,
        handling: Handling::Easy,
        speed: 140.0 / 3.6,
        is_service_brake_applied: false,
    };
    let train = Train::new(path, START_DISTANCE, &[&vehicle_file("z27500")], &start).unwrap();
    let mut world = World::new(track);
    world.trains.insert(TrainId(1), train);
    world
}

/// So that only the speed control acts.
fn acknowledge(world: &mut World) {
    for is_held in [true, false] {
        change_controls(world, |controls| controls.acknowledge = is_held);
        run(world, 0.3);
    }
}

#[test]
fn a_closed_signal_that_is_not_acknowledged_stops_the_train() {
    let closed = TracksideMessage::Crocodile {
        is_signal_closed: true,
    };
    let mut world = world_at(100.0);
    send(&mut world, closed);
    run(&mut world, 2.0);
    acknowledge(&mut world);
    run(&mut world, 10.0);
    let state = train(&world).signal_repetition().unwrap();
    assert_eq!(state.lamp, CabLamp::Steady);
    assert!(!train(&world).is_stopped_by_safety_systems());
    assert_eq!(
        train(&world).vehicles[0].number(values::BRAKE_DEMAND),
        Some(0.0)
    );

    // Holding the button down is not enough, and traction does not help.
    change_controls(&mut world, |controls| {
        controls.acknowledge = true;
        controls.power = 1.0;
        controls.reverser = Reverser::Forward;
        controls.pantograph_raised = true;
        controls.line_breaker_closed = true;
    });
    send(&mut world, closed);
    run(&mut world, 3.5);
    assert!(!train(&world).is_stopped_by_safety_systems());
    run(&mut world, 40.0);
    assert!(train(&world).is_stopped_by_safety_systems());
    assert_eq!(train(&world).speed(), 0.0);

    change_controls(&mut world, |controls| controls.acknowledge = false);
    run(&mut world, 40.0);
    assert!(!train(&world).is_stopped_by_safety_systems());
    assert!(train(&world).speed() > 0.0);

    train_mut(&mut world)
        .move_control(controls::SAFETY_ISOLATION, 1.0)
        .unwrap();
    send(&mut world, closed);
    run(&mut world, 10.0);
    assert!(train(&world).signal_repetition().is_none());
    assert!(!train(&world).is_stopped_by_safety_systems());
}

#[test]
fn a_closed_signal_passed_stops_the_train_until_the_button_is_pressed() {
    let closed = TracksideMessage::SignalBalises(SignalBalises {
        stop: Some(StopRule::Absolute),
        ..Default::default()
    });
    let mut world = world_at(30.0);
    send(&mut world, closed);
    run(&mut world, 30.0);
    let state = train(&world).speed_control().unwrap();
    assert_eq!(
        train(&world).safety_stop(),
        Some(SafetyStop::ClosedSignalPassed)
    );
    assert_eq!(state.main_display.as_str(), "FU");
    assert_eq!(state.pass_button_lamp, CabLamp::Flashing);
    assert_eq!(train(&world).speed(), 0.0);

    change_controls(&mut world, |controls| controls.pass_closed_signal = true);
    run(&mut world, 0.5);
    change_controls(&mut world, |controls| controls.pass_closed_signal = false);
    run(&mut world, 30.0);
    assert!(!train(&world).is_stopped_by_safety_systems());

    // The button also lets the train pass the next closed signal, if it is near.
    train_mut(&mut world).vehicles[0].speed = 20.0 / 3.6;
    run(&mut world, 5.0);
    send(&mut world, closed);
    run(&mut world, 1.0);
    let state = train(&world).speed_control().unwrap();
    assert!(!state.is_emergency_braking);
    assert_eq!(state.main_display.as_str(), "00");
    assert_eq!(state.permitted_kilometres_per_hour, Some(30.0));
}

#[test]
fn a_train_that_does_not_slow_down_is_warned_then_stopped() {
    let mut world = world_before_a_slow_zone();
    run(&mut world, 4.0);
    acknowledge(&mut world);
    let mut has_heard_alarm = false;
    while !train(&world).is_stopped_by_safety_systems() {
        world.step();
        let state = train(&world).speed_control().unwrap();
        has_heard_alarm |= state.is_alarm_on && !state.is_emergency_braking;
        assert!(train(&world).front_distance() < ZONE_START, "{state:?}");
    }
    let state = train(&world).speed_control().unwrap();
    assert!(has_heard_alarm);
    assert!(state.is_emergency_braking);
    assert_eq!(
        train(&world).safety_stop(),
        Some(SafetyStop::BrakingTooWeak)
    );

    while train(&world).front_distance() < ZONE_START && train(&world).speed() > 0.0 {
        world.step();
    }
    assert!(train(&world).speed() * 3.6 < 95.0);
    run(&mut world, 60.0);
    assert_eq!(train(&world).speed(), 0.0);
    assert!(!train(&world).is_stopped_by_safety_systems());
}

#[test]
fn a_driver_who_respects_the_speeds_hears_nothing() {
    let mut world = world_before_a_slow_zone();
    assert_eq!(
        train(&world)
            .speed_control()
            .and_then(|state| state.permitted_kilometres_per_hour),
        None
    );
    run(&mut world, 4.0);
    acknowledge(&mut world);
    let target = train(&world).speed_control().unwrap().target.unwrap();
    let distance_left = ZONE_START - train(&world).front_distance();
    let limit_here = |world: &World| {
        train(world)
            .speed_control()
            .unwrap()
            .limit_kilometres_per_hour
    };
    assert_eq!(limit_here(&world), Some(160.0));
    assert_eq!(target.kilometres_per_hour, 90.0);
    assert!((target.distance - distance_left).abs() < 1.0);

    let train_length = train(&world).length();
    let mut permitted_in_zone = None;
    while train(&world).front_distance() < ZONE_END + train_length + 10.0 {
        let is_too_fast = train(&world).speed() * 3.6 > 88.0;
        change_controls(&mut world, |controls| {
            controls.power = if is_too_fast { -1.0 } else { 0.0 };
        });
        world.step();
        let state = train(&world).speed_control().unwrap();
        assert!(!state.is_alarm_on && !state.is_emergency_braking);
        if train(&world).rear_distance() < ZONE_END - 10.0
            && train(&world).front_distance() > ZONE_START + 10.0
        {
            permitted_in_zone = state.permitted_kilometres_per_hour;
            assert_eq!(permitted_in_zone, Some(90.0));
            assert_eq!(limit_here(&world), Some(90.0));
        }
    }
    assert!(permitted_in_zone.is_some());
    let state = train(&world).speed_control().unwrap();
    assert_eq!(state.permitted_kilometres_per_hour, Some(160.0));
}
