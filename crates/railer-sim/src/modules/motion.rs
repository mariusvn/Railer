//! Couplers, then speeds and positions. Speeds change first and positions follow the new speeds,
//! which keeps the coupler springs stable.

use crate::format::vehicle::CouplerSettings;
use crate::train::{Train, Vehicle};
use crate::world::{STEP_SECONDS, World};

/// Share of the damping that would stop a coupler from bouncing at all. Estimated.
const COUPLER_DAMPING_RATIO: f64 = 0.3;

pub fn step(world: &mut World) {
    for train in world.trains.values_mut() {
        let path_length = train.body_path().length();
        let Train { vehicles, .. } = train;
        for index in 1..vehicles.len() {
            let (ahead, behind) = vehicles.split_at_mut(index);
            let front_vehicle = &mut ahead[index - 1];
            front_vehicle.rear_coupler_force = coupler_force(front_vehicle, &behind[0]);
        }

        let mut pull_from_ahead = 0.0;
        for vehicle in vehicles {
            let moving_mass = vehicle.moving_mass();
            let net_force = vehicle.driving_force + pull_from_ahead - vehicle.rear_coupler_force;
            pull_from_ahead = vehicle.rear_coupler_force;
            let speed_without_brakes = vehicle.speed + net_force / moving_mass * STEP_SECONDS;
            // Brakes and resistances stop the vehicle and hold it, but never push it backwards.
            let largest_loss = vehicle.braking_force / moving_mass * STEP_SECONDS;
            vehicle.speed =
                speed_without_brakes - speed_without_brakes.clamp(-largest_loss, largest_loss);

            vehicle.previous_front_distance = vehicle.front_distance;
            let next_front_distance = vehicle.front_distance + vehicle.speed * STEP_SECONDS;
            vehicle.front_distance = next_front_distance.clamp(vehicle.shape.length, path_length);
            if vehicle.front_distance != next_front_distance {
                vehicle.speed = 0.0;
            }
        }
    }
}

/// In newtons, positive when the coupler pulls the two vehicles together.
fn coupler_force(front: &Vehicle, rear: &Vehicle) -> f64 {
    let gap = front.front_distance - front.shape.length - rear.front_distance;
    let slack = front.coupler.slack_metres + rear.coupler.slack_metres;
    let stretch_rate = front.speed - rear.speed;
    if gap < 0.0 {
        buffer_force(front, rear, gap, stretch_rate)
    } else if gap > slack {
        let draw = |coupler: &CouplerSettings| coupler.draw_stiffness;
        spring_force(front, rear, gap - slack, stretch_rate, draw).max(0.0)
    } else {
        0.0
    }
}

/// Never positive. `gap` is negative, and `gap_rate` is how fast it grows.
pub(super) fn buffer_force(first: &Vehicle, second: &Vehicle, gap: f64, gap_rate: f64) -> f64 {
    let buffers = |coupler: &CouplerSettings| coupler.buffer_stiffness;
    spring_force(first, second, gap, gap_rate, buffers).min(0.0)
}

fn spring_force(
    first: &Vehicle,
    second: &Vehicle,
    stretch: f64,
    stretch_rate: f64,
    stiffness: fn(&CouplerSettings) -> f64,
) -> f64 {
    let (first_stiffness, second_stiffness) =
        (stiffness(&first.coupler), stiffness(&second.coupler));
    let stiffness = first_stiffness * second_stiffness / (first_stiffness + second_stiffness);
    let (first_mass, second_mass) = (first.moving_mass(), second.moving_mass());
    let reduced_mass = first_mass * second_mass / (first_mass + second_mass);
    let damping = 2.0 * COUPLER_DAMPING_RATIO * (stiffness * reduced_mass).sqrt();
    stiffness * stretch + damping * stretch_rate
}
