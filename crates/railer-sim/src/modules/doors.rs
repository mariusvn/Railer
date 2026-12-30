//! Moves the parts that only show: the doors and the pantograph follow what the vehicles publish, the
//! wipers belong to the game.

use crate::format::vehicle::VehicleEnd;
use crate::world::World;

pub fn step(world: &mut World) {
    for train in world.trains.values_mut() {
        let wipers = train.leading_vehicle().systems.wiper_speed();
        let leading_index = train.leading_vehicle_index();
        let has_driver = train.has_driver();
        let is_led_by_rear = train.leading_end() == VehicleEnd::Rear;
        for (index, vehicle) in train.vehicles.iter_mut().enumerate() {
            let mut published = vehicle.systems.published_parts();
            // Published as the driver sees them, moved as the body has them.
            if is_led_by_rear {
                std::mem::swap(&mut published.left_doors, &mut published.right_doors);
            }
            vehicle.moving_parts.is_rear_cab_active = is_led_by_rear;
            vehicle
                .moving_parts
                .step(published, wipers, has_driver && index == leading_index);
        }
    }
}
