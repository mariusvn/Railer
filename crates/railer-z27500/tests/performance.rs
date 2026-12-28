//! The detailed Z 27500 against section 8 of docs/vehicles/z27500.md, the rows and methods of
//! railer-sim/tests/z27500_performance.rs.

mod common;

use common::{START_DISTANCE, TRAIN, run, set, set_speed, vehicle, vehicle_file, world_of};
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::train::StartState;
use railer_sim::world::{STEP_SECONDS, World};
use railer_train::names::values;
use railer_train_parts::simple::EquipmentSettings;
use railer_train_parts::simple::electric_traction::ElectricTractionSettings;

const DRY_RAILS: f64 = 0.33;
const WET_RAILS: f64 = 0.15;
// Positions of the brake handle.
const APPLY: f64 = 2.0;
const EMERGENCY: f64 = 3.0;

#[derive(Default)]
struct Failures(Vec<String>);

impl Failures {
    /// The tolerance is in the unit of the quantity.
    fn close(&mut self, quantity: &str, expected: f64, tolerance: f64, simulated: f64) {
        println!("{quantity:<48} {expected:>8} {simulated:>9.2}");
        if (simulated - expected).abs() > tolerance {
            self.0
                .push(format!("{quantity}: {simulated:.2} instead of {expected}"));
        }
    }

    fn at_most(&mut self, quantity: &str, limit: f64, simulated: f64) {
        println!("{quantity:<48} <= {limit:>5} {simulated:>9.2}");
        if simulated > limit {
            self.0
                .push(format!("{quantity}: {simulated:.2} above {limit}"));
        }
    }
}

fn kilometres_per_hour(world: &World) -> f64 {
    vehicle(world).speed * 3.6
}

fn seconds_until(world: &mut World, is_reached: impl Fn(&World) -> bool) -> f64 {
    let mut steps = 0_u32;
    while !is_reached(world) {
        world.step();
        steps += 1;
        assert!(steps < 60_000, "not reached after 10 minutes");
    }
    f64::from(steps) * STEP_SECONDS
}

/// Held at a speed until the traction effort is established.
fn world_at_full_power(file: &VehicleFile, per_mille: f64, held: f64) -> World {
    let mut world = world_of(file, per_mille, StartState::Ready, held / 3.6);
    set(&mut world, "power", 1.0);
    common::run_at(&mut world, held / 3.6, 3.0);
    set_speed(&mut world, held / 3.6);
    world
}

/// Seconds and metres from rest to each speed.
fn acceleration_runs<const COUNT: usize>(
    file: &VehicleFile,
    per_mille: f64,
    target_speeds: [f64; COUNT],
) -> [(f64, f64); COUNT] {
    let mut world = world_at_full_power(file, per_mille, 0.0);
    let start_distance = vehicle(&world).front_distance;
    let mut seconds = 0.0;
    target_speeds.map(|target_speed| {
        seconds += seconds_until(&mut world, |world| {
            kilometres_per_hour(world) >= target_speed
        });
        (seconds, vehicle(&world).front_distance - start_distance)
    })
}

/// The first speed that full power no longer increases.
fn balancing_speed(file: &VehicleFile, per_mille: f64) -> f64 {
    let mut speed = 50.0;
    let mut world = world_at_full_power(file, per_mille, speed);
    loop {
        set_speed(&mut world, speed / 3.6);
        world.step();
        if kilometres_per_hour(&world) <= speed {
            return speed;
        }
        speed += 0.02;
    }
}

fn starts_on(file: &VehicleFile, per_mille: f64) -> bool {
    let mut world = world_at_full_power(file, per_mille, 0.0);
    world.step();
    vehicle(&world).speed > 0.0
}

/// Metres and seconds to a standstill.
fn stop(file: &VehicleFile, handle: f64, initial: f64, rail_adhesion: f64) -> (f64, f64) {
    let mut world = world_of(file, 0.0, StartState::Ready, initial / 3.6);
    world.rail_adhesion = rail_adhesion;
    set(&mut world, "air_brake", handle);
    let seconds = seconds_until(&mut world, |world| vehicle(world).speed == 0.0);
    (vehicle(&world).front_distance - START_DISTANCE, seconds)
}

fn with_traction(
    file: &VehicleFile,
    change: impl Fn(&mut ElectricTractionSettings),
) -> VehicleFile {
    let mut changed_file = file.clone();
    for equipment in &mut changed_file.equipment {
        if let EquipmentSettings::ElectricTraction(settings) = equipment {
            change(settings);
        }
    }
    changed_file
}

fn check_blending(failures: &mut Failures, file: &VehicleFile) {
    let mut world = world_of(file, 0.0, StartState::Ready, 60.0 / 3.6);
    set(&mut world, "air_brake", APPLY);
    let mut largest_electric_effort: f64 = 0.0;
    let mut largest_cylinder_pressure: f64 = 0.0;
    let mut largest_jerk: f64 = 0.0;
    let mut previous_acceleration = None;
    loop {
        let speed = vehicle(&world).speed;
        world.step();
        let vehicle = vehicle(&world);
        if speed * 3.6 < 15.0 {
            largest_electric_effort = largest_electric_effort.max(
                vehicle
                    .number(values::ELECTRIC_BRAKE_EFFORT_NEWTONS)
                    .unwrap_or(0.0),
            );
        } else if speed * 3.6 > 20.0 {
            largest_cylinder_pressure = largest_cylinder_pressure
                .max(vehicle.number(values::MOTOR_CYLINDER_BAR).unwrap_or(0.0));
        }
        if vehicle.speed == 0.0 {
            break;
        }
        let acceleration = (vehicle.speed - speed) / STEP_SECONDS;
        if let Some(previous_acceleration) = previous_acceleration.replace(acceleration) {
            let jerk: f64 = (acceleration - previous_acceleration) / STEP_SECONDS;
            largest_jerk = largest_jerk.max(jerk.abs());
        }
    }
    failures.at_most(
        "23 electric effort below 15 km/h, N",
        0.0,
        largest_electric_effort,
    );
    failures.at_most(
        "23 motor cylinders above 20 km/h, bar",
        0.0,
        largest_cylinder_pressure,
    );
    failures.at_most("23 full service jerk, m/s3", 1.0, largest_jerk);
}

#[test]
fn performance_matches_the_data_sheet() {
    let file = vehicle_file();
    let mut failures = Failures::default();

    let mut world = world_at_full_power(&file, 0.0, 0.0);
    run(&mut world, 1.0);
    failures.close(
        "1 starting acceleration, m/s2",
        0.67,
        0.67 * 0.02,
        vehicle(&world).speed,
    );

    let runs = acceleration_runs(&file, 0.0, [50.0, 100.0, 140.0, 160.0]);
    for ((quantity, expected_seconds, expected_metres), (seconds, metres)) in [
        ("2 0-50 km/h", 21.5, 154.0),
        ("3 0-100 km/h", 65.5, 1_111.0),
        ("4 0-140 km/h", 136.0, 3_520.0),
        ("5 0-160 km/h", 198.0, 6_080.0),
    ]
    .into_iter()
    .zip(runs)
    {
        failures.close(quantity, expected_seconds, expected_seconds * 0.03, seconds);
        failures.close(quantity, expected_metres, expected_metres * 0.03, metres);
    }

    for (row, per_mille, expected) in [
        (8, 0.0, 199.0),
        (9, 10.0, 150.0),
        (10, 20.0, 111.0),
        (11, 35.0, 74.5),
    ] {
        failures.close(
            &format!("{row} balancing speed on {per_mille} per mille, km/h"),
            expected,
            expected * 0.02,
            balancing_speed(&file, per_mille),
        );
    }

    let [(seconds, metres)] = acceleration_runs(&file, 35.0, [30.0]);
    failures.close(
        "12 0-30 km/h on 35 per mille, s",
        24.1,
        24.1 * 0.03,
        seconds,
    );
    failures.close(
        "12 0-30 km/h on 35 per mille, m",
        101.0,
        101.0 * 0.03,
        metres,
    );

    let steepest_start = (60..=80_i32)
        .rev()
        .map(f64::from)
        .find(|&per_mille| starts_on(&file, per_mille))
        .unwrap_or(0.0);
    failures.close("13 steepest start, per mille", 72.0, 2.0, steepest_start);

    let mut world = world_of(&file, 0.0, StartState::Ready, 160.0 / 3.6);
    let seconds = seconds_until(&mut world, |world| kilometres_per_hour(world) <= 100.0);
    let metres = world.trains[&TRAIN].front_distance() - START_DISTANCE;
    failures.close("14 coasting 160-100 km/h, s", 244.0, 244.0 * 0.03, seconds);
    failures.close(
        "14 coasting 160-100 km/h, m",
        8_600.0,
        8_600.0 * 0.03,
        metres,
    );

    for (quantity, handle, initial_speed, expected_metres, expected_seconds) in [
        ("16 emergency", EMERGENCY, 160.0, 948.0, 40.6),
        ("17 emergency", EMERGENCY, 100.0, 391.0, 26.2),
        ("18 emergency", EMERGENCY, 50.0, 112.0, 14.1),
        ("19 full service", APPLY, 160.0, 1_195.0, 50.8),
        ("20 full service", APPLY, 100.0, 498.0, 32.9),
        ("21 full service", APPLY, 50.0, 145.0, 17.9),
    ] {
        let (metres, seconds) = stop(&file, handle, initial_speed, DRY_RAILS);
        failures.close(quantity, expected_metres, expected_metres * 0.05, metres);
        failures.close(quantity, expected_seconds, expected_seconds * 0.05, seconds);
    }

    let without_electric_brake = with_traction(&file, |traction| traction.electric_brake = None);
    for (quantity, stopping_file, handle, limit) in [
        ("22 emergency, wet", &file, EMERGENCY, 1_200.0),
        ("22 full service, wet", &file, APPLY, 1_400.0),
        (
            "22 full service, wet, no electric brake",
            &without_electric_brake,
            APPLY,
            1_400.0,
        ),
    ] {
        let (metres, _) = stop(stopping_file, handle, 160.0, WET_RAILS);
        failures.at_most(quantity, limit, metres);
    }

    check_blending(&mut failures, &file);

    assert!(failures.0.is_empty(), "{}", failures.0.join("\n"));
}
