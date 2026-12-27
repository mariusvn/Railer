//! Moves vehicles along their path at their current speed.

use crate::world::{STEP_SECONDS, World};

pub fn step(world: &mut World) {
    for train in world.trains.values_mut() {
        for vehicle in &mut train.vehicles {
            vehicle.previous_front_distance = vehicle.front_distance;
            vehicle.front_distance += vehicle.speed * STEP_SECONDS;
        }
    }
}
