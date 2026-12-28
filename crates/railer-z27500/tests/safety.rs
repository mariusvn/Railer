//! Traction by bogie and the safety loops of the detailed Z 27500.

mod common;

use common::{
    START_DISTANCE, TRAIN, flag, number, run, run_at, set, set_speed, vehicle, vehicle_file, world,
    world_of,
};
use railer_sim::train::{CabLamp, SafetyStop, StartState};
use railer_sim::world::World;

fn safety_stop(world: &World) -> Option<SafetyStop> {
    world.trains[&TRAIN].safety_stop()
}

#[test]
fn one_inverter_cut_halves_the_effort_and_air_makes_up_the_braking() {
    let effort_and_stop = |breaker_position| {
        let mut pulling = world(StartState::Ready, 10.0);
        set(&mut pulling, "breaker_inverter_2", breaker_position);
        set(&mut pulling, "power", 1.0);
        run_at(&mut pulling, 10.0, 5.0);
        let effort = number(&pulling, "traction_effort_newtons");

        let mut braking = world(StartState::Ready, 160.0 / 3.6);
        set(&mut braking, "breaker_inverter_2", breaker_position);
        set(&mut braking, "air_brake", 2.0);
        for _ in 0..200 {
            run(&mut braking, 1.0);
            if vehicle(&braking).speed == 0.0 {
                break;
            }
        }
        assert_eq!(vehicle(&braking).speed, 0.0);
        (effort, vehicle(&braking).front_distance - START_DISTANCE)
    };
    let (full_effort, full_stop) = effort_and_stop(1.0);
    let (half_effort, longer_stop) = effort_and_stop(0.0);
    assert!(
        (half_effort / full_effort - 0.5).abs() < 0.01,
        "{half_effort} of {full_effort} N"
    );
    assert!(
        (longer_stop / full_stop - 1.0).abs() < 0.05,
        "{longer_stop} m instead of {full_stop} m"
    );
}

/// The accident of 2015: the preparation line shorted, the main pipe crushed, then the release
/// valves opened by the shock.
#[test]
fn without_supply_and_with_the_release_valves_open_the_train_runs_away() {
    let mut world = world(StartState::Ready, 138.0 / 3.6);
    set(&mut world, "breaker_prepare", 0.0);
    set(&mut world, "fault_main_pipe", 1.0);
    for _ in 0..10 {
        run(&mut world, 1.0);
        assert!(!flag(&world, "track_brake_down"));
    }
    assert_eq!(safety_stop(&world), Some(SafetyStop::PowerLost));
    assert!(number(&world, "trailer_cylinder_bar") > 3.0);
    for bogie in 1..=5 {
        set(&mut world, &format!("release_valve_{bogie}"), 1.0);
        run(&mut world, 1.0);
    }
    let speed = vehicle(&world).speed;
    for _ in 0..60 {
        run(&mut world, 1.0);
        assert!(!flag(&world, "track_brake_down"));
    }
    // Only the running resistance is left.
    assert!(speed - vehicle(&world).speed < 60.0 * 0.15);
    for name in [
        "brake_applied",
        "parking_brake_applied",
        "line_breaker_closed",
        "headlights_lit",
        "saloon_lit",
    ] {
        assert!(!flag(&world, name), "{name}");
    }
    assert_eq!(number(&world, "traction_effort_newtons"), 0.0);
}

/// Mérens, 2013: the train slides back down, and the track brakes come down and lift by turns.
#[test]
fn a_train_that_cannot_hold_slides_back_with_its_track_brakes_going_up_and_down() {
    let mut world = world_of(&vehicle_file(), 40.0, StartState::Ready, 0.0);
    // Between about 0.03 and 0.044, the wheels hold less than the slope without the track brakes,
    // and more with them.
    world.rail_adhesion = 0.035;
    set(&mut world, "fault_sand_empty", 1.0);
    set(&mut world, "air_brake", 3.0);
    // Already sliding: at a stand, the wheels would hold.
    set_speed(&mut world, -25.0 / 3.6);
    run(&mut world, 200.0);
    let mut slowest: f64 = f64::INFINITY;
    let mut fastest: f64 = 0.0;
    let mut lowerings = 0;
    let mut was_down = flag(&world, "track_brake_down");
    for _ in 0..2_000 {
        run(&mut world, 0.1);
        let backwards = -vehicle(&world).speed * 3.6;
        slowest = slowest.min(backwards);
        fastest = fastest.max(backwards);
        let is_down = flag(&world, "track_brake_down");
        lowerings += u32::from(is_down && !was_down);
        was_down = is_down;
    }
    assert!((10.0..16.0).contains(&slowest), "slowest {slowest} km/h");
    assert!((17.0..23.0).contains(&fastest), "fastest {fastest} km/h");
    assert!(lowerings >= 3, "{lowerings} lowerings");
}

#[test]
fn a_safety_system_without_supply_brakes_until_isolated() {
    for (breaker, isolating) in [
        ("breaker_speed_control", "isolate_speed_control"),
        ("breaker_signal_repetition", "isolate_signal_repetition"),
        ("breaker_vigilance", "isolate_vigilance"),
    ] {
        let mut world = world(StartState::Ready, 0.0);
        set(&mut world, "isolate_vigilance", 0.0);
        run(&mut world, 1.0);
        assert!(flag(&world, "emergency_loop_closed"));
        set(&mut world, breaker, 0.0);
        run(&mut world, 1.0);
        assert!(!flag(&world, "emergency_loop_closed"), "{breaker}");
        assert_eq!(safety_stop(&world), Some(SafetyStop::PowerLost));
        set(&mut world, isolating, 1.0);
        run(&mut world, 1.0);
        assert!(flag(&world, "emergency_loop_closed"), "{isolating}");
        assert_eq!(safety_stop(&world), None);
    }
}

#[test]
fn the_vigilance_device_wants_its_pedal_pressed_and_released() {
    let tone = |world: &World| vehicle(world).lamp("vigilance_alarm");
    let mut world = world(StartState::Ready, 0.0);
    // Isolated at start.
    run_at(&mut world, 10.0, 10.0);
    assert_eq!(safety_stop(&world), None);
    set(&mut world, "isolate_vigilance", 0.0);
    // Under 3 km/h.
    run_at(&mut world, 0.5, 20.0);
    assert_eq!((tone(&world), safety_stop(&world)), (CabLamp::Off, None));

    for (held, silent, warned, stopped) in [(1.0, 54.0, 57.0, 61.0), (0.0, 2.0, 3.5, 5.5)] {
        set_speed(&mut world, 0.0);
        run(&mut world, 0.1);
        set(&mut world, "vigilance", held);
        run_at(&mut world, 10.0, silent);
        assert_eq!((tone(&world), safety_stop(&world)), (CabLamp::Off, None));
        run_at(&mut world, 10.0, warned - silent);
        assert_eq!(
            (tone(&world), safety_stop(&world)),
            (CabLamp::Flashing, None)
        );
        run_at(&mut world, 10.0, stopped - warned);
        assert_eq!(safety_stop(&world), Some(SafetyStop::Vigilance));

        // Reset at a stand by pressing again.
        set_speed(&mut world, 0.0);
        set(&mut world, "vigilance", 0.0);
        run(&mut world, 0.1);
        assert_eq!(safety_stop(&world), Some(SafetyStop::Vigilance));
        set(&mut world, "vigilance", 1.0);
        run(&mut world, 0.1);
        assert_eq!(safety_stop(&world), None);
        set(&mut world, "vigilance", 0.0);
        run(&mut world, 0.1);
    }
}
