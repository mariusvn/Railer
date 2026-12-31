//! Couplers, then speeds and positions. Speeds change first and positions follow the new speeds,
//! which keeps the coupler springs stable.

use crate::format::vehicle::CouplerSettings;
use crate::train::{Train, Vehicle};
use crate::world::{Event, STEP_SECONDS, World};

/// Share of the damping that would stop a coupler from bouncing at all. Estimated.
const COUPLER_DAMPING_RATIO: f64 = 0.3;
/// Metres per second, below which reaching the end of the track is not told.
const SLOWEST_HIT: f64 = 0.1;
/// Metres away from the end of the track, after which it may be hit again.
const HIT_RELEASE_GAP: f64 = 0.5;

pub fn step(world: &mut World) {
    let is_by_hand = world.signalling.is_by_hand();
    let World {
        trains,
        events,
        trains_at_track_end,
        ..
    } = world;
    for (&id, train) in trains {
        let path_length = train.body_path().length();
        let Train { vehicles, .. } = train;
        for index in 1..vehicles.len() {
            let (ahead, behind) = vehicles.split_at_mut(index);
            let front_vehicle = &mut ahead[index - 1];
            front_vehicle.rear_coupler_force = coupler_force(front_vehicle, &behind[0]);
        }

        let mut pull_from_ahead = 0.0;
        let mut hit_speed: Option<f64> = None;
        for vehicle in vehicles.iter_mut() {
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
                hit_speed = Some(vehicle.speed.abs().max(hit_speed.unwrap_or(0.0)));
                vehicle.speed = 0.0;
            }
        }

        if !is_by_hand {
            continue;
        }
        // By hand, a path only ends where the track does.
        let is_at_end = vehicles
            .first()
            .is_some_and(|first| first.front_distance > path_length - HIT_RELEASE_GAP)
            || vehicles
                .last()
                .is_some_and(|last| last.front_distance - last.shape.length < HIT_RELEASE_GAP);
        if !is_at_end {
            trains_at_track_end.remove(&id);
        } else if let Some(speed) = hit_speed
            && speed > SLOWEST_HIT
            && trains_at_track_end.insert(id)
        {
            events.push(Event::TrackEndHit { train: id, speed });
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
