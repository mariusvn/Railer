//! Routes, switches and aspects, after the trains have moved.

use crate::world::World;

pub fn step(world: &mut World) {
    let clock_seconds = world.clock_seconds();
    let World {
        track,
        trains,
        signalling,
        events,
        ..
    } = world;
    signalling.step(track, trains, clock_seconds, events);
}
