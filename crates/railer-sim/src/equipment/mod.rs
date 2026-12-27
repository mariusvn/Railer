//! What a vehicle is made of. One file per kind of equipment, holding its settings and what it does.
//!
//! Pieces of equipment never call one another: they share the status of their vehicle, and run in
//! the order of the vehicle file.

pub mod air_brake;
pub mod compressor;
pub mod electric_traction;
pub mod pantograph;
pub mod track_brake;
mod wheel_grip;

use anyhow::Context;
use serde::Deserialize;

use crate::train::DriverControls;

pub trait Equipment: Send {
    /// Runs once per simulation step.
    fn step(&mut self, input: &EquipmentInput, status: &mut VehicleStatus) -> Effort;
}

#[derive(Clone, Copy, Debug)]
pub struct EquipmentInput {
    pub controls: DriverControls,
    /// Metres per second, positive along the path.
    pub speed: f64,
    pub brake_pipe_bar: f64,
    /// The most the rails can pass on to each group of axles, from their load and the adhesion.
    pub motor_axle_grip_newtons: f64,
    pub trailer_axle_grip_newtons: f64,
    /// Whose doors are opening or closing, from 0 to 2.
    pub moving_door_sides: u8,
}

/// In newtons.
#[derive(Clone, Copy, Debug, Default)]
pub struct Effort {
    /// Positive along the path.
    pub driving: f64,
    /// Never negative: it opposes the movement, whatever its direction.
    pub braking: f64,
}

/// Shared by the equipment of one vehicle, and shown by its cab.
#[derive(Clone, Copy, Debug, Default)]
pub struct VehicleStatus {
    pub line_voltage_volts: f64,
    pub line_current_amperes: f64,
    pub traction_effort_newtons: f64,
    pub electric_brake_effort_newtons: f64,
    /// Of the starting effort, from 0 to 1.
    pub traction_share: f64,
    /// Of the full electric brake, from 0 to 1.
    pub electric_brake_effort_share: f64,
    pub motor_cylinder_bar: f64,
    pub trailer_cylinder_bar: f64,
    /// Between the wheels and the rails, in metres per second, on the axles where it is the fastest.
    pub wheel_slip: f64,
    /// Braking asked for through the brake pipe, from 0 to 1.
    pub brake_demand: f64,
    /// Part of the braking of the motor bogies done electrically, from 0 to 1. Air does the rest.
    pub electric_brake_share: f64,
    /// Zero on a vehicle without a compressor.
    pub main_reservoir_bar: f64,
    pub is_compressor_running: bool,
}

macro_rules! equipment_kinds {
    ($($kind:ident($settings:ty)),+ $(,)?) => {
        /// An entry of the `equipment` list of a vehicle file.
        #[derive(Clone, Debug, Deserialize)]
        pub enum EquipmentSettings {
            $($kind($settings),)+
        }

        impl EquipmentSettings {
            pub(crate) fn validate(&self) -> anyhow::Result<()> {
                match self {
                    $(Self::$kind(settings) => settings.validate().context(stringify!($kind)),)+
                }
            }

            pub(crate) fn build(&self) -> Box<dyn Equipment> {
                match self {
                    $(Self::$kind(settings) => settings.build(),)+
                }
            }
        }
    };
}

// To add a kind, declare its file above and add its line here.
equipment_kinds! {
    Pantograph(pantograph::PantographSettings),
    ElectricTraction(electric_traction::ElectricTractionSettings),
    AirBrake(air_brake::AirBrakeSettings),
    TrackBrake(track_brake::TrackBrakeSettings),
    Compressor(compressor::CompressorSettings),
}

/// Moves a value towards its target by at most `largest_change`.
pub(crate) fn approach(value: f64, target: f64, largest_change: f64) -> f64 {
    value + (target - value).clamp(-largest_change, largest_change)
}
