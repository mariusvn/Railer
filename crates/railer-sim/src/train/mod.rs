//! Trains: vehicles in a row, all following the same path.

mod controls;
mod shape;

pub use controls::{BrakeHandle, DriverControls, Reverser};
pub use shape::{BodyShape, BogieShape, VehiclePlacement, VehicleShape};

use anyhow::ensure;

use crate::equipment::air_brake::RELEASED_PIPE_BAR;
use crate::equipment::{Equipment, EquipmentSettings, VehicleStatus};
use crate::format::vehicle::{CouplerSettings, RunningResistance, VehicleFile};
use crate::track::Path;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct TrainId(pub u32);

pub struct Train {
    pub path: Path,
    /// From the front of the train to its rear.
    pub vehicles: Vec<Vehicle>,
    pub controls: DriverControls,
    /// The pressure the driver's valve asks of the brake pipe.
    pub equalising_reservoir_bar: f64,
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
    /// Payload included.
    pub mass_kilograms: f64,
    pub rotating_mass_factor: f64,
    pub motor_axle_mass_share: f64,
    pub running_resistance: RunningResistance,
    pub coupler: CouplerSettings,
    pub equipment: Vec<Box<dyn Equipment>>,
    pub status: VehicleStatus,
    pub brake_pipe_bar: f64,
    /// Newtons, positive along the path: traction and gradient.
    pub driving_force: f64,
    /// Newtons, against the movement: brakes and resistances. Never negative.
    pub braking_force: f64,
    /// Newtons, with the vehicle behind. Positive when it pulls, negative when the buffers push.
    pub rear_coupler_force: f64,
}

impl Train {
    /// Standing still, buffers touching, brakes released.
    pub fn new(
        path: Path,
        front_distance: f64,
        vehicle_files: &[&VehicleFile],
    ) -> anyhow::Result<Self> {
        let length: f64 = vehicle_files.iter().map(|file| file.shape.length).sum();
        ensure!(
            front_distance <= path.length() && front_distance >= length,
            "a train of {length} m with its front at {front_distance} m does not fit on a path of {} m",
            path.length()
        );
        let mut vehicle_front = front_distance;
        let vehicles = vehicle_files
            .iter()
            .map(|file| {
                let vehicle = Vehicle::new(file, vehicle_front);
                vehicle_front -= file.shape.length;
                vehicle
            })
            .collect();
        Ok(Self {
            path,
            vehicles,
            controls: DriverControls::default(),
            equalising_reservoir_bar: RELEASED_PIPE_BAR,
        })
    }
}

impl Vehicle {
    fn new(file: &VehicleFile, front_distance: f64) -> Self {
        Self {
            shape: file.shape.clone(),
            front_distance,
            previous_front_distance: front_distance,
            speed: 0.0,
            mass_kilograms: file.empty_mass_kilograms + file.payload_kilograms,
            rotating_mass_factor: file.rotating_mass_factor,
            motor_axle_mass_share: file.motor_axle_mass_share,
            running_resistance: file.running_resistance.clone(),
            coupler: file.coupler.clone(),
            equipment: file
                .equipment
                .iter()
                .map(EquipmentSettings::build)
                .collect(),
            status: VehicleStatus::default(),
            brake_pipe_bar: RELEASED_PIPE_BAR,
            driving_force: 0.0,
            braking_force: 0.0,
            rear_coupler_force: 0.0,
        }
    }

    /// Kilograms to accelerate, rotating parts included.
    pub fn moving_mass(&self) -> f64 {
        self.mass_kilograms * self.rotating_mass_factor
    }

    /// `progress` goes from 0, the previous step, to 1, the current one.
    pub fn interpolated_front_distance(&self, progress: f64) -> f64 {
        self.previous_front_distance
            + (self.front_distance - self.previous_front_distance) * progress
    }
}
