//! The detailed Z 27500 in the game: start-up, air reserves, loss of the 72 V, and the ways out.

mod common;

use common::{flag, number, position, press, run, set, vehicle, world};
use railer_sim::train::StartState;
use railer_sim::world::World;

fn assert_in_service(world: &World) {
    for name in [
        "prepared_voltage",
        "line_breaker_closed",
        "converter_running",
        "emergency_loop_closed",
        "door_loop_closed",
        "brake_released",
    ] {
        assert!(flag(world, name), "{name}");
    }
    assert!(number(world, "main_reservoir_bar") > 7.5);
    assert!(number(world, "brake_pipe_bar") > 4.9);
    for breaker in ["breaker_prepare", "breaker_compressor", "breaker_converter"] {
        assert_eq!(position(world, breaker), 1.0, "{breaker}");
    }
}

#[test]
fn a_ready_train_is_stable_and_a_cold_start_by_hand_ends_in_the_same_state() {
    let mut ready = world(StartState::Ready, 0.0);
    assert_in_service(&ready);
    for _ in 0..120 {
        run(&mut ready, 1.0);
        assert_in_service(&ready);
        assert!(number(&ready, "motor_cylinder_bar") == 0.0);
    }

    let mut cold = world(StartState::Cold, 0.0);
    run(&mut cold, 2.0);
    assert!(!flag(&cold, "prepared_voltage"));
    assert!(flag(&cold, "parking_brake_applied"));
    press(&mut cold, "prepare", 0.5);
    assert!(flag(&cold, "prepared_voltage"));
    set(&mut cold, "pantograph", 1.0);
    run(&mut cold, 40.0);
    assert_eq!(number(&cold, "pantograph_height"), 1.0);
    set(&mut cold, "line_breaker", 1.0);
    run(&mut cold, 1.0);
    assert!(!flag(&cold, "line_breaker_closed"));
    press(&mut cold, "line_breaker_close", 1.5);
    assert!(flag(&cold, "line_breaker_closed"));
    run(&mut cold, 200.0);
    assert!(!flag(&cold, "parking_brake_applied"));
    assert_in_service(&cold);
}

#[test]
fn the_panel_tanks_give_three_emergency_brakings_without_the_main_pipe() {
    let mut world = world(StartState::Ready, 0.0);
    // Braking before the main pipe is empty would let it refill the tanks.
    set(&mut world, "fault_main_pipe", 1.0);
    run(&mut world, 60.0);
    set(&mut world, "air_brake", 3.0);
    run(&mut world, 10.0);
    for braking in 1..=4 {
        let cylinder_bar = number(&world, "trailer_cylinder_bar");
        assert_eq!(
            cylinder_bar > 3.4,
            braking <= 3,
            "braking {braking}: {cylinder_bar} bar"
        );
        for release in [1.0, 0.0] {
            for bogie in 1..=5 {
                set(&mut world, &format!("release_valve_{bogie}"), release);
            }
            run(&mut world, 1.0);
        }
        run(&mut world, 10.0);
    }
}

#[test]
fn losing_the_prepared_voltage_at_speed_opens_the_line_breaker_and_brakes() {
    let mut world = world(StartState::Ready, 30.0);
    run(&mut world, 2.0);
    assert_in_service(&world);
    set(&mut world, "breaker_prepare", 0.0);
    run(&mut world, 8.0);
    assert!(!flag(&world, "prepared_voltage"));
    assert!(!flag(&world, "line_breaker_closed"));
    assert!(!flag(&world, "emergency_loop_closed"));
    assert!(number(&world, "trailer_cylinder_bar") > 3.0);
    assert!(vehicle(&world).speed < 28.0);
}

#[test]
fn an_empty_pantograph_tank_and_a_flat_battery_have_their_ways_out() {
    let mut world = world(StartState::Cold, 0.0);
    press(&mut world, "prepare", 0.5);
    set(&mut world, "pantograph", 1.0);
    run(&mut world, 1.0);
    assert!(flag(&world, "auxiliary_compressor_running"));
    run(&mut world, 40.0);
    assert_eq!(number(&world, "pantograph_height"), 1.0);
    set(&mut world, "pantograph", 0.0);

    // Prepared and unfed, it lasts about an hour and a half.
    run(&mut world, 4800.0);
    assert!(flag(&world, "prepared_voltage"));
    run(&mut world, 900.0);
    assert!(!flag(&world, "prepared_voltage"));
    press(&mut world, "prepare", 0.5);
    assert!(flag(&world, "prepared_voltage"), "one more start");

    for _ in 0..20 {
        run(&mut world, 70.0);
        press(&mut world, "prepare", 0.5);
    }
    run(&mut world, 70.0);
    assert!(!flag(&world, "prepared_voltage"));
    press(&mut world, "depot_help", 0.5);
    press(&mut world, "prepare", 0.5);
    assert!(flag(&world, "prepared_voltage"));
}
