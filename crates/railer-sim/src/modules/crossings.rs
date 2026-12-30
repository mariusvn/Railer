//! Reports what each axle went past, between its previous and its current position. At high speed
//! an axle never stands exactly on a point, so testing its position would miss some.

use crate::world::{Event, World};

pub fn step(world: &mut World) {
    let World {
        trains,
        events,
        signalling,
        ..
    } = world;
    for (&train_id, train) in trains.iter() {
        let mut first_axle = 0;
        for vehicle in &train.vehicles {
            for (axle_index, axle_distance) in vehicle.shape.axle_distances().enumerate() {
                let crossed_nodes = train.body_path().nodes_between(
                    vehicle.previous_front_distance - axle_distance,
                    vehicle.front_distance - axle_distance,
                );
                events.extend(crossed_nodes.map(|node| Event::AxleCrossedNode {
                    train: train_id,
                    axle: first_axle + axle_index,
                    node,
                }));
            }
            first_axle += vehicle.shape.bogies.len() * 2;
        }
        signalling.report_passed(train_id, train, events);
    }
}
