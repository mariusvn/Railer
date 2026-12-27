//! Trains: vehicles in a row, all following the same path.

mod shape;

pub use shape::{BodyShape, BogieShape, VehiclePlacement, VehicleShape};

use anyhow::ensure;

use crate::track::Path;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct TrainId(pub u32);

pub struct Train {
    pub path: Path,
    /// From the front of the train to its rear.
    pub vehicles: Vec<Vehicle>,
}

/// What moves as one block along the track: a wagon, or a whole articulated trainset.
pub struct Vehicle {
    pub shape: VehicleShape,
    /// Where its front stands along the path of the train, in metres.
    pub front_distance: f64,
    /// `front_distance` one step earlier: trackside events and smooth display need both.
    pub previous_front_distance: f64,
    /// Metres per second, positive along the path.
    pub speed: f64,
}

impl Train {
    /// Standing still, buffers touching.
    pub fn new(path: Path, front_distance: f64, shapes: Vec<VehicleShape>) -> anyhow::Result<Self> {
        let length: f64 = shapes.iter().map(|shape| shape.length).sum();
        ensure!(
            front_distance <= path.length() && front_distance >= length,
            "a train of {length} m with its front at {front_distance} m does not fit on a path of {} m",
            path.length()
        );
        let mut vehicle_front = front_distance;
        let vehicles = shapes
            .into_iter()
            .map(|shape| {
                let length = shape.length;
                let vehicle = Vehicle::new(shape, vehicle_front);
                vehicle_front -= length;
                vehicle
            })
            .collect();
        Ok(Self { path, vehicles })
    }
}

impl Vehicle {
    fn new(shape: VehicleShape, front_distance: f64) -> Self {
        Self {
            shape,
            front_distance,
            previous_front_distance: front_distance,
            speed: 0.0,
        }
    }

    /// `progress` goes from 0, the previous step, to 1, the current one.
    pub fn interpolated_front_distance(&self, progress: f64) -> f64 {
        self.previous_front_distance
            + (self.front_distance - self.previous_front_distance) * progress
    }
}
