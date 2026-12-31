//! With switches set by hand, the paths of the trains follow them. See `hand_path.rs`.

use crate::hand_path::{DRIVEN_REACH, STANDING_REACH, renewed_path};
use crate::trip::Trip;
use crate::world::World;

pub fn step(world: &mut World) {
    if !world.signalling.is_by_hand() {
        return;
    }
    let changes = world.signalling.switch_changes();
    let have_switches_moved = world.followed_switch_changes.replace(changes) != Some(changes);
    let World {
        track,
        trains,
        trips,
        signalling,
        ..
    } = world;
    for (&id, train) in trains {
        let reach = if train.has_driver() {
            DRIVEN_REACH
        } else {
            STANDING_REACH
        };
        if let Some((path, front_distance)) =
            renewed_path(track, signalling, train, reach, have_switches_moved)
        {
            train.replace_path(path, front_distance);
        }
        // So that the limits and the gradients follow. Also after a change of cab or a coupling.
        if train.has_driver()
            && trips
                .get(&id)
                .is_none_or(|trip| trip.path != *train.travel_path())
        {
            trips.insert(id, Trip::along(track, train.travel_path().clone()));
        }
    }
}
