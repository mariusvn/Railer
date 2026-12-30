//! Gives the trains what the dispatcher worked out.

use crate::world::World;

pub fn step(world: &mut World) {
    if world.signalling.is_dispatching() {
        world.step_traffic();
    }
}
