//! Opens and closes the doors, then moves the parts that only show. `vehicle_forces` cuts the
//! traction until all the doors are closed.

use crate::world::World;

pub fn step(world: &mut World) {
    for train in world.trains.values_mut() {
        for (index, vehicle) in train.vehicles.iter_mut().enumerate() {
            if let Some(doors) = &mut vehicle.doors {
                doors.step();
            }
            let doors = vehicle.doors.as_ref();
            vehicle
                .moving_parts
                .step(&train.controls, doors, index == 0);
        }
    }
}
