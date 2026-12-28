//! Moves the parts that only show: the doors and the pantograph follow what the vehicles publish, the
//! wipers belong to the game.

use crate::world::World;

pub fn step(world: &mut World) {
    for train in world.trains.values_mut() {
        let wipers = train.vehicles[0].systems.wiper_speed();
        for (index, vehicle) in train.vehicles.iter_mut().enumerate() {
            let published = vehicle.systems.published_parts();
            vehicle.moving_parts.step(published, wipers, index == 0);
        }
    }
}
