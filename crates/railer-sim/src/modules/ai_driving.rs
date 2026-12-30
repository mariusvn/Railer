//! The drivers of the AI trains move their controls, before anything else happens.

use crate::world::World;

pub fn step(world: &mut World) {
    let clock_seconds = world.clock_seconds();
    let World {
        trains,
        trips,
        signalling,
        ai_drivers,
        ..
    } = world;
    for (&id, driver) in ai_drivers {
        if let Some(train) = trains.get_mut(&id) {
            driver.step(id, train, trips.get(&id), signalling, clock_seconds);
        }
    }
}
