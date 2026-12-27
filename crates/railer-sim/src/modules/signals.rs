//! Routes, switches and aspects, after the trains have moved.

use crate::world::World;

pub fn step(world: &mut World) {
    let World {
        track,
        trains,
        signalling,
        events,
        ..
    } = world;
    signalling.step(track, trains, events);
}
