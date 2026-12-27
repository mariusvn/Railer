//! Opens and closes the doors. `vehicle_forces` cuts the traction until they are all closed.

use crate::world::World;

pub fn step(world: &mut World) {
    for train in world.trains.values_mut() {
        for doors in train
            .vehicles
            .iter_mut()
            .filter_map(|vehicle| vehicle.doors.as_mut())
        {
            doors.step();
        }
    }
}
