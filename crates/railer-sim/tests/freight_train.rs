//! Forty empty wagons behind a Z 27500: no real train looks like this, but it is long enough to
//! show unstable couplers and the slow pressure wave of the brakes.

mod common;

use common::{train, train_mut, vehicle_file, world_with_start, world_with_train};
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::train::{BrakeHandle, DriverControls, Reverser, StartState};
use railer_sim::world::{STEP_SECONDS, World};
use railer_train::names::values;

const WAGON_COUNT: usize = 40;
const PRESSURE_WAVE_SPEED: f64 = 250.0;
/// Newtons. Screw couplings break at about 850 kN.
const LARGEST_COUPLER_FORCE: f64 = 400_000.0;
/// Bar, in the brake cylinders: enough to feel the brakes.
const BRAKING_CYLINDER_BAR: f64 = 0.38;

fn step_and_check(world: &mut World) {
    world.step();
    for (index, vehicle) in train(world).vehicles.iter().enumerate() {
        assert!(vehicle.speed.is_finite(), "vehicle {index}");
        assert!(
            vehicle.rear_coupler_force.abs() < LARGEST_COUPLER_FORCE,
            "vehicle {index}: {} N in its rear coupler",
            vehicle.rear_coupler_force
        );
    }
}

fn brake_to_a_standstill(world: &mut World, brake: BrakeHandle) {
    let mut controls = train(world).controls();
    controls.power = 0.0;
    controls.brake = brake;
    train_mut(world).set_controls(&controls).unwrap();
    let mut braking_starts = [None; WAGON_COUNT];
    for step in 0..6_000 {
        step_and_check(world);
        for (start, wagon) in braking_starts.iter_mut().zip(&train(world).vehicles[1..]) {
            if start.is_none()
                && wagon.number(values::TRAILER_CYLINDER_BAR) >= Some(BRAKING_CYLINDER_BAR)
            {
                *start = Some(f64::from(step) * STEP_SECONDS);
            }
        }
    }

    let braking_starts = braking_starts.map(|start| start.expect("a wagon never braked"));
    assert!(braking_starts.is_sorted(), "{braking_starts:?}");
    let delay = braking_starts[WAGON_COUNT - 1] - braking_starts[0];
    let wagon_length = train(world).vehicles[1].shape.length;
    let expected_delay = (WAGON_COUNT - 1) as f64 * wagon_length / PRESSURE_WAVE_SPEED;
    assert!(
        (0.65..=1.1).contains(&(delay / expected_delay)),
        "{brake:?}: the rear brakes {delay:.2} s after the front, expected about {expected_delay:.2} s"
    );

    let resting_distances = front_distances(world);
    for _ in 0..500 {
        step_and_check(world);
    }
    assert_eq!(front_distances(world), resting_distances, "still moving");
}

fn front_distances(world: &World) -> Vec<f64> {
    let vehicles = &train(world).vehicles;
    vehicles
        .iter()
        .map(|vehicle| vehicle.front_distance)
        .collect()
}

#[test]
fn a_long_freight_train_stays_stable_and_brakes_later_at_the_rear() {
    let locomotive = vehicle_file("z27500");
    let wagon = vehicle_file("eaos_wagon");
    let mut vehicle_files: Vec<&VehicleFile> = vec![&wagon; WAGON_COUNT + 1];
    vehicle_files[0] = &locomotive;

    let mut world = world_with_train(0.0, &vehicle_files);
    let full_power = DriverControls {
        power: 1.0,
        reverser: Reverser::Forward,
        pantograph_raised: true,
        line_breaker_closed: true,
        ..Default::default()
    };
    train_mut(&mut world).set_controls(&full_power).unwrap();
    let target_speed = 30.0 / 3.6;
    for _ in 0..12_000 {
        step_and_check(&mut world);
        if train(&world).vehicles[WAGON_COUNT].speed >= target_speed {
            break;
        }
    }
    assert!(train(&world).vehicles[WAGON_COUNT].speed >= target_speed);
    brake_to_a_standstill(&mut world, BrakeHandle::Apply);

    let mut world = world_with_start(0.0, &vehicle_files, StartState::Ready, 80.0 / 3.6);
    brake_to_a_standstill(&mut world, BrakeHandle::Emergency);
}
