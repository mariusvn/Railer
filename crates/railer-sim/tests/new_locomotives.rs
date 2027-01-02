//! What the locomotives share with the train behind them: doors and brakes.

mod common;

use common::{train, train_mut, vehicle_file, world_with_start};
use railer_sim::format::track::Side;
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::train::{BrakeHandle, DoorState, StartState};
use railer_sim::world::{STEP_SECONDS, World};
use railer_train::names::{controls, values};

/// Bar, in the brake cylinders: enough to feel the brakes.
const BRAKING_CYLINDER_BAR: f64 = 0.38;

/// A locomotive and its train, ready and standing on level track.
fn world_with_ready_train(locomotive: &VehicleFile, hauled: &[VehicleFile]) -> World {
    let mut vehicle_files = vec![locomotive];
    vehicle_files.extend(hauled);
    world_with_start(0.0, &vehicle_files, StartState::Ready, 0.0)
}

fn run(world: &mut World, seconds: f64) {
    for _ in 0..(seconds / STEP_SECONDS) as u32 {
        world.step();
    }
}

fn apply_brake(world: &mut World, brake: BrakeHandle) {
    let mut driver_controls = train(world).controls();
    driver_controls.brake = brake;
    train_mut(world).set_controls(&driver_controls).unwrap();
}

/// Until `is_reached`, a minute at most.
fn seconds_until(world: &mut World, is_reached: impl Fn(&World) -> bool) -> f64 {
    for step in 1..=6_000 {
        world.step();
        if is_reached(world) {
            return f64::from(step) * STEP_SECONDS;
        }
    }
    panic!("not reached in a minute");
}

#[test]
fn a_locomotive_works_the_doors_of_its_coaches() {
    let locomotive = vehicle_file("bb26000");
    let alone = world_with_ready_train(&locomotive, &[]);
    assert_eq!(train(&alone).door_state(Side::Left), None);

    let coaches = [vehicle_file("corail_b11tu"), vehicle_file("corail_b11tu")];
    let mut world = world_with_ready_train(&locomotive, &coaches);
    for (position, expected) in [(1.0, DoorState::Open), (0.0, DoorState::Closed)] {
        train_mut(&mut world)
            .move_control(controls::DOORS_LEFT, position)
            .unwrap();
        run(&mut world, 10.0);
        assert_eq!(train(&world).door_state(Side::Left), Some(expected));
    }
}

#[test]
fn the_electropneumatic_brake_reaches_the_last_coach_sooner() {
    let locomotive = vehicle_file("bb26000");
    let coaches = vec![vehicle_file("corail_b11tu"); 7];
    let [with_it, without_it] = [1.0, 0.0].map(|position| {
        let mut world = world_with_ready_train(&locomotive, &coaches);
        train_mut(&mut world)
            .move_control(controls::ELECTROPNEUMATIC_BRAKE, position)
            .unwrap();
        run(&mut world, 1.0);
        apply_brake(&mut world, BrakeHandle::Apply);
        seconds_until(&mut world, |world| {
            train(world).vehicles[7].number(values::TRAILER_CYLINDER_BAR)
                >= Some(BRAKING_CYLINDER_BAR)
        })
    });
    assert!(with_it < without_it, "{with_it} s and {without_it} s");
}

#[test]
fn a_freight_train_brakes_in_the_freight_position() {
    let locomotive = vehicle_file("bb26000");
    let wagons = vec![vehicle_file("eaos_wagon"); 8];
    let mut world = world_with_ready_train(&locomotive, &wagons);
    assert_eq!(train(&world).position(controls::BRAKE_POSITION), Some(1.0));
    apply_brake(&mut world, BrakeHandle::Emergency);
    // Nearly the 3.8 bar of a full cylinder.
    let seconds = seconds_until(&mut world, |world| {
        train(world).vehicles[0].number(values::MOTOR_CYLINDER_BAR) >= Some(3.6)
    });
    assert!(seconds > 15.0, "{seconds} s");
}
