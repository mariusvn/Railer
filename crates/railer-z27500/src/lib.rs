//! SNCF Z 27500, 4 cars, system by system. Plan: docs/vehicles/z27500-systems.md.
//!
//! Systems never call one another. They share the links of the vehicle, and a link read before it is
//! written gives the value of the previous step.

mod air;
mod battery;
mod brake_panel;
mod controls;
mod doors;
mod high_voltage;
mod safety;
mod sanding;
mod track_brake;
mod traction;
mod values;
mod vehicle;

use railer_train::{CreatedVehicle, Start};
use railer_train_parts::simple::{self, SimpleVehicleSettings};

/// The detailed train, whoever drives it. The simple one only when the vehicle file lacks the
/// equipment the detailed train is built on.
pub fn create(settings: &SimpleVehicleSettings, start: &Start) -> CreatedVehicle {
    vehicle::create(settings, start).unwrap_or_else(|| simple::create(settings, start))
}
