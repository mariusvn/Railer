//! Trains: vehicles in a row, all following the same path.

mod controls;
mod doors;
mod moving_parts;
mod shape;

pub use controls::{BrakeHandle, DriverControls, HornTone, Reverser, WiperSpeed};
pub use doors::{DoorSettings, DoorState, Doors};
pub use moving_parts::{MovingParts, PartPositions, WIPER_PLACE_COUNT};
pub use shape::{BodyShape, BogieShape, VehiclePlacement, VehicleShape};

use anyhow::ensure;
use serde::Serialize;

use crate::equipment::air_brake::{FULL_SERVICE_PIPE_BAR, RELEASED_PIPE_BAR};
use crate::equipment::signal_repetition::SignalRepetitionState;
use crate::equipment::speed_control::SpeedControlState;
use crate::equipment::{Equipment, EquipmentSettings, VehicleStatus};
use crate::format::track::Side;
use crate::format::vehicle::{CouplerSettings, RunningResistance, VehicleFile};
use crate::track::Path;

/// Metres per second. Doors stay shut above this speed.
const FASTEST_DOOR_OPENING: f64 = 5.0 / 3.6;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct TrainId(pub u32);

pub struct Train {
    pub path: Path,
    /// From the front of the train to its rear.
    pub vehicles: Vec<Vehicle>,
    pub controls: DriverControls,
    /// The pressure the driver's valve asks of the brake pipe.
    pub equalising_reservoir_bar: f64,
    /// Turns off the signal repetition and the speed control.
    pub are_safety_systems_isolated: bool,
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
    /// Missing on a vehicle without passenger doors.
    pub doors: Option<Doors>,
    pub moving_parts: MovingParts,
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
            are_safety_systems_isolated: false,
        })
    }

    pub fn length(&self) -> f64 {
        self.vehicles
            .iter()
            .map(|vehicle| vehicle.shape.length)
            .sum()
    }

    /// Along the path.
    pub fn front_distance(&self) -> f64 {
        self.vehicles[0].front_distance
    }

    pub fn rear_distance(&self) -> f64 {
        let last_vehicle = &self.vehicles[self.vehicles.len() - 1];
        last_vehicle.front_distance - last_vehicle.shape.length
    }

    /// Metres per second, positive along the path.
    pub fn speed(&self) -> f64 {
        self.vehicles[0].speed
    }

    /// Of the leading cab. Missing when it has none, or when it is isolated.
    pub fn signal_repetition(&self) -> Option<&SignalRepetitionState> {
        self.vehicles[0].status.signal_repetition.as_ref()
    }

    /// Of the leading cab. Missing when it has none, or when it is isolated.
    pub fn speed_control(&self) -> Option<&SpeedControlState> {
        self.vehicles[0].status.speed_control.as_ref()
    }

    /// They then brake as in an emergency and cut the traction, whatever the driver does.
    pub fn is_stopped_by_safety_systems(&self) -> bool {
        self.signal_repetition()
            .is_some_and(|state| state.is_emergency_braking)
            || self
                .speed_control()
                .is_some_and(|state| state.emergency_cause.is_some())
    }

    /// As if the driver had held a full service braking for a while. The cylinders still have to
    /// fill.
    pub fn apply_service_brake(&mut self) {
        self.controls.brake = BrakeHandle::Hold;
        self.equalising_reservoir_bar = FULL_SERVICE_PIPE_BAR;
        for vehicle in &mut self.vehicles {
            vehicle.brake_pipe_bar = FULL_SERVICE_PIPE_BAR;
        }
    }

    /// Puts the parts that only show where the controls lead, without waiting for them to move.
    pub fn settle_moving_parts(&mut self) {
        for vehicle in &mut self.vehicles {
            vehicle.moving_parts.settle(&self.controls);
        }
    }

    /// Of the whole train: its doors move together. Missing when it has none.
    pub fn door_state(&self, side: Side) -> Option<DoorState> {
        self.vehicles
            .iter()
            .find_map(|vehicle| vehicle.doors.as_ref())
            .map(|doors| doors.state(side))
    }

    pub fn are_doors_closed(&self) -> bool {
        self.vehicles
            .iter()
            .filter_map(|vehicle| vehicle.doors.as_ref())
            .all(|doors| {
                [Side::Left, Side::Right]
                    .into_iter()
                    .all(|side| doors.state(side) == DoorState::Closed)
            })
    }

    pub fn set_doors(&mut self, side: Side, is_open: bool) -> anyhow::Result<()> {
        ensure!(
            self.door_state(side).is_some(),
            "this train has no passenger doors"
        );
        ensure!(
            !is_open || self.speed().abs() <= FASTEST_DOOR_OPENING,
            "the doors only open below {:.0} km/h, and the train runs at {:.0} km/h",
            FASTEST_DOOR_OPENING * 3.6,
            self.speed().abs() * 3.6
        );
        for doors in self
            .vehicles
            .iter_mut()
            .filter_map(|vehicle| vehicle.doors.as_mut())
        {
            doors.ask(side, is_open);
        }
        Ok(())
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
            doors: file.doors.map(Doors::new),
            moving_parts: MovingParts::default(),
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
