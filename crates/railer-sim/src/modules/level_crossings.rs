//! The arms and the lights of the level crossings, after the trains have moved.

use crate::world::World;

pub fn step(world: &mut World) {
    for crossing in &mut world.level_crossings {
        crossing.step(&world.track, world.trains.values());
    }
}
