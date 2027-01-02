//! What the passengers see of the world, copied from it: they live on another thread.

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::DVec3;
use railer_sim::format::track::Side;
use railer_sim::format::vehicle::Saloon;
use railer_sim::track::TrackPose;
use railer_sim::train::{DoorState, Train, TrainId};
use railer_sim::world::World;

use super::{TRAIN_RANGE, nearest_of_train, plan};

/// Metres around the viewer where a moving train is watched, by those who see it.
const WATCHED_TRAIN_RANGE: f64 = 300.0;
/// Metres per second.
const WATCHED_SPEED: f64 = 0.5;

pub struct Surroundings {
    pub(super) viewer: DVec3,
    pub(super) clock_seconds: f64,
    /// Those near the viewer.
    pub(super) trains: BTreeMap<TrainId, SeenTrain>,
}

pub(super) struct SeenTrain {
    /// Of each vehicle.
    pub saloons: Vec<Arc<[Saloon]>>,
    /// Metres from the viewer to its middle, seen from above.
    pub distance: f64,
    pub carries_passengers: bool,
    pub is_standing: bool,
    open_sides: [bool; 2],
    /// The train goes no farther.
    pub is_at_last_stop: bool,
    /// Of each vehicle. Only for a train that stands and carries passengers.
    pub bodies: Vec<Vec<TrackPose>>,
    /// Both ends, above the rails, when the train moves near the viewer.
    pub moving_ends: Option<[DVec3; 2]>,
}

impl Surroundings {
    /// `carries_passengers` tells whether people ride in a train: not in one that only goes back to its
    /// depot.
    pub fn of(world: &World, viewer: DVec3, carries_passengers: impl Fn(&Train) -> bool) -> Self {
        let trains = world.trains.iter();
        Self {
            viewer,
            clock_seconds: world.clock_seconds(),
            trains: trains
                .filter_map(|(id, train)| {
                    let seen = see_train(world, viewer, *id, train, carries_passengers(train))?;
                    Some((*id, seen))
                })
                .collect(),
        }
    }
}

impl SeenTrain {
    pub fn has_saloons(&self) -> bool {
        self.saloons.iter().any(|saloons| !saloons.is_empty())
    }

    pub fn are_doors_open(&self, side: Side) -> bool {
        self.open_sides[side as usize]
    }
}

/// Nothing for a train too far to matter.
fn see_train(
    world: &World,
    viewer: DVec3,
    id: TrainId,
    train: &Train,
    carries_passengers: bool,
) -> Option<SeenTrain> {
    let position_at = |distance| {
        let pose = train.body_path().pose_at(&world.track, distance);
        pose.position
    };
    let middle = position_at(train.vehicles[train.vehicles.len() / 2].front_distance);
    let distance = plan(middle).distance(plan(viewer));
    if distance >= TRAIN_RANGE[1] {
        return None;
    }
    let is_standing = train.speed() == 0.0;
    let bodies = if is_standing && carries_passengers {
        let vehicles = train.vehicles.iter();
        vehicles
            .map(|vehicle| {
                let front = vehicle.front_distance;
                let shape = &vehicle.shape;
                shape.place(&world.track, train.body_path(), front).bodies
            })
            .collect()
    } else {
        Vec::new()
    };
    let moving_ends = (train.speed().abs() > WATCHED_SPEED)
        .then(|| {
            let (first, last) = (train.vehicles.first()?, train.vehicles.last()?);
            let rear = last.front_distance - last.shape.length;
            Some([first.front_distance, rear].map(position_at))
        })
        .flatten()
        .filter(|ends| nearest_of_train(viewer, *ends).distance(viewer) < WATCHED_TRAIN_RANGE);
    Some(SeenTrain {
        saloons: train
            .vehicles
            .iter()
            .map(|vehicle| Arc::clone(&vehicle.saloons))
            .collect(),
        distance,
        carries_passengers,
        is_standing,
        open_sides: [Side::Left, Side::Right]
            .map(|side| train.door_state(side) == Some(DoorState::Open)),
        is_at_last_stop: world.trips.get(&id).is_some_and(|trip| {
            !trip.stops.is_empty() && trip.stops_ahead(train.front_distance()).is_empty()
        }),
        bodies,
        moving_ends,
    })
}
