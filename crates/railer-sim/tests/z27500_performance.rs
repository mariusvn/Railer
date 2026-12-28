//! The Z 27500 against section 8 of docs/vehicles/z27500.md. Row 15 is left out: it is another
//! train, with three cars.

mod common;

use common::{START_DISTANCE, train, train_mut, vehicle_file, world_with_start, world_with_train};
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::train::{BrakeHandle, DriverControls, StartState, Vehicle};
use railer_sim::world::{STEP_SECONDS, World};
use railer_train::names::values;
use railer_train_parts::simple::EquipmentSettings;
use railer_train_parts::simple::electric_traction::ElectricTractionSettings;

const DRY_RAILS: f64 = 0.33;
const WET_RAILS: f64 = 0.15;

#[derive(Default)]
struct Report {
    lines: Vec<String>,
    has_failure: bool,
}

impl Report {
    /// The tolerance is in the unit of the quantity.
    fn close(&mut self, quantity: &str, expected: f64, tolerance: f64, simulated: f64) {
        let is_accepted = (simulated - expected).abs() <= tolerance;
        let difference = (simulated / expected - 1.0) * 100.0;
        self.add(
            quantity,
            &format!("{expected}"),
            simulated,
            &format!("{difference:+.1}%"),
            is_accepted,
        );
    }

    fn at_most(&mut self, quantity: &str, limit: f64, simulated: f64) {
        self.add(
            quantity,
            &format!("<= {limit}"),
            simulated,
            "",
            simulated <= limit,
        );
    }

    fn add(
        &mut self,
        quantity: &str,
        expected: &str,
        simulated: f64,
        difference: &str,
        is_accepted: bool,
    ) {
        let verdict = if is_accepted { "" } else { "OUT OF TOLERANCE" };
        self.has_failure |= !is_accepted;
        self.lines.push(format!(
            "{quantity:<48} {expected:>8} {simulated:>9.2} {difference:>7} {verdict}"
        ));
    }
}

fn vehicle(world: &World) -> &Vehicle {
    &train(world).vehicles[0]
}

fn set_speed(world: &mut World, kilometres_per_hour: f64) {
    train_mut(world).vehicles[0].speed = kilometres_per_hour / 3.6;
}

fn change_controls(world: &mut World, change: impl FnOnce(&mut DriverControls)) {
    let mut controls = train(world).controls();
    change(&mut controls);
    train_mut(world).set_controls(&controls).unwrap();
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
fn world_at_full_power(file: &VehicleFile, per_mille: f64, held_kilometres_per_hour: f64) -> World {
    let speed = held_kilometres_per_hour / 3.6;
    let mut world = world_with_start(per_mille, &[file], StartState::Ready, speed);
    change_controls(&mut world, |controls| controls.power = 1.0);
    for _ in 0..300 {
        set_speed(&mut world, held_kilometres_per_hour);
        world.step();
    }
    set_speed(&mut world, held_kilometres_per_hour);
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
        set_speed(&mut world, speed);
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
fn stop(
    file: &VehicleFile,
    brake: BrakeHandle,
    initial_kilometres_per_hour: f64,
    rail_adhesion: f64,
) -> (f64, f64) {
    let speed = initial_kilometres_per_hour / 3.6;
    let mut world = world_with_start(0.0, &[file], StartState::Ready, speed);
    world.rail_adhesion = rail_adhesion;
    change_controls(&mut world, |controls| controls.brake = brake);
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

fn check_blending(report: &mut Report, file: &VehicleFile) {
    let mut world = world_with_start(0.0, &[file], StartState::Ready, 60.0 / 3.6);
    change_controls(&mut world, |controls| controls.brake = BrakeHandle::Apply);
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
    report.at_most(
        "23 electric effort below 15 km/h, N",
        0.0,
        largest_electric_effort,
    );
    report.at_most(
        "23 motor cylinders above 20 km/h, bar",
        0.0,
        largest_cylinder_pressure,
    );
    report.at_most("23 full service jerk, m/s3", 1.0, largest_jerk);
}

#[test]
fn performance_matches_the_data_sheet() {
    let file = vehicle_file("z27500");
    let mut report = Report::default();

    let mut world = world_at_full_power(&file, 0.0, 0.0);
    for _ in 0..100 {
        world.step();
    }
    let starting_acceleration = vehicle(&world).speed;
    report.close(
        "1 starting acceleration, m/s2",
        0.67,
        0.67 * 0.02,
        starting_acceleration,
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
        report.close(
            &format!("{quantity}, s"),
            expected_seconds,
            expected_seconds * 0.03,
            seconds,
        );
        report.close(
            &format!("{quantity}, m"),
            expected_metres,
            expected_metres * 0.03,
            metres,
        );
    }

    let mut empty_file = file.clone();
    empty_file.payload_kilograms = 0.0;
    let [to_100, to_160] = acceleration_runs(&empty_file, 0.0, [100.0, 160.0]);
    report.close("6 0-100 km/h empty, s", 60.3, 60.3 * 0.03, to_100.0);
    report.close("6 0-160 km/h empty, s", 180.0, 180.0 * 0.03, to_160.0);

    let powerful_file = with_traction(&file, |traction| traction.maximum_power_watts = 1.9e6);
    let [to_50, to_100, to_160] = acceleration_runs(&powerful_file, 0.0, [50.0, 100.0, 160.0]);
    report.close("7 0-50 km/h at 1,900 kW, s", 20.8, 20.8 * 0.03, to_50.0);
    report.close("7 0-100 km/h at 1,900 kW, s", 49.9, 49.9 * 0.03, to_100.0);
    report.close("7 0-160 km/h at 1,900 kW, s", 125.0, 125.0 * 0.03, to_160.0);

    for (row, per_mille, expected) in [
        (8, 0.0, 199.0),
        (9, 10.0, 150.0),
        (10, 20.0, 111.0),
        (11, 35.0, 74.5),
    ] {
        report.close(
            &format!("{row} balancing speed on {per_mille} per mille, km/h"),
            expected,
            expected * 0.02,
            balancing_speed(&file, per_mille),
        );
    }

    let [(seconds, metres)] = acceleration_runs(&file, 35.0, [30.0]);
    report.close(
        "12 0-30 km/h on 35 per mille, s",
        24.1,
        24.1 * 0.03,
        seconds,
    );
    report.close(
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
    report.close("13 steepest start, per mille", 72.0, 2.0, steepest_start);

    let mut world = world_with_train(0.0, &[&file]);
    set_speed(&mut world, 160.0);
    let seconds = seconds_until(&mut world, |world| kilometres_per_hour(world) <= 100.0);
    let metres = vehicle(&world).front_distance - START_DISTANCE;
    report.close("14 coasting 160-100 km/h, s", 244.0, 244.0 * 0.03, seconds);
    report.close(
        "14 coasting 160-100 km/h, m",
        8_600.0,
        8_600.0 * 0.03,
        metres,
    );

    for (quantity, brake, initial_speed, expected_metres, expected_seconds) in [
        ("16 emergency", BrakeHandle::Emergency, 160.0, 948.0, 40.6),
        ("17 emergency", BrakeHandle::Emergency, 100.0, 391.0, 26.2),
        ("18 emergency", BrakeHandle::Emergency, 50.0, 112.0, 14.1),
        ("19 full service", BrakeHandle::Apply, 160.0, 1_195.0, 50.8),
        ("20 full service", BrakeHandle::Apply, 100.0, 498.0, 32.9),
        ("21 full service", BrakeHandle::Apply, 50.0, 145.0, 17.9),
    ] {
        let (metres, seconds) = stop(&file, brake, initial_speed, DRY_RAILS);
        report.close(
            &format!("{quantity} stop from {initial_speed} km/h, m"),
            expected_metres,
            expected_metres * 0.05,
            metres,
        );
        report.close(
            &format!("{quantity} stop from {initial_speed} km/h, s"),
            expected_seconds,
            expected_seconds * 0.05,
            seconds,
        );
    }

    let without_electric_brake = with_traction(&file, |traction| traction.electric_brake = None);
    for (quantity, stopping_file, brake, limit) in [
        ("22 emergency, wet", &file, BrakeHandle::Emergency, 1_200.0),
        ("22 full service, wet", &file, BrakeHandle::Apply, 1_400.0),
        (
            "22 full service, wet, no electric brake",
            &without_electric_brake,
            BrakeHandle::Apply,
            1_400.0,
        ),
    ] {
        let (metres, _) = stop(stopping_file, brake, 160.0, WET_RAILS);
        report.at_most(&format!("{quantity}, m"), limit, metres);
    }

    check_blending(&mut report, &file);

    let table = report.lines.join("\n");
    println!("{table}");
    assert!(!report.has_failure, "out of tolerance:\n{table}");
}

/// The dry values themselves are checked above.
#[test]
fn wheels_only_slip_and_slide_on_wet_rails() {
    let file = vehicle_file("z27500");
    // At the start of the rain, see docs/vehicles/z27500.md.
    let greasy_rails = 0.1;
    let (dry_metres, _) = stop(&file, BrakeHandle::Apply, 160.0, DRY_RAILS);
    for (rail_adhesion, lengthening) in [(WET_RAILS, 1.01..1.10), (greasy_rails, 1.25..1.60)] {
        let (metres, _) = stop(&file, BrakeHandle::Apply, 160.0, rail_adhesion);
        assert!(
            lengthening.contains(&(metres / dry_metres)),
            "{metres:.0} m at {rail_adhesion}, {dry_metres:.0} m on dry rails"
        );
    }

    // Slip and speed after 20 seconds of full power from rest.
    let start = |rail_adhesion| {
        let mut world = world_at_full_power(&file, 0.0, 0.0);
        world.rail_adhesion = rail_adhesion;
        let mut largest_slip: f64 = 0.0;
        for _ in 0..2_000 {
            world.step();
            largest_slip =
                largest_slip.max(vehicle(&world).number(values::WHEEL_SLIP).unwrap_or(0.0));
        }
        (largest_slip, vehicle(&world).speed)
    };
    let (dry_slip, dry_speed) = start(DRY_RAILS);
    let (greasy_slip, greasy_speed) = start(greasy_rails);
    assert_eq!(dry_slip, 0.0);
    assert!((0.3..4.0).contains(&greasy_slip), "{greasy_slip} m/s");
    let speed_share = greasy_speed / dry_speed;
    assert!((0.35..0.65).contains(&speed_share), "{speed_share}");
}
