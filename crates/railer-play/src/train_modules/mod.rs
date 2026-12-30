//! What simulates each vehicle: a native module of the game, the WASM module of its train folder, or
//! the simple version.

mod wasm;

use anyhow::Context;
use railer_sim::format::vehicle::AiSimulation;
use railer_sim::train::Start;
use railer_train::{CreatedVehicle, DrivenBy};
use railer_train_parts::simple::{self, SimpleVehicleSettings};

use crate::simulation::LoadedVehicle;

type NativeModule = fn(&SimpleVehicleSettings, &Start) -> CreatedVehicle;

/// By the name that `vehicle.ron` gives.
const NATIVE_MODULES: [(&str, NativeModule); 1] = [("z27500", railer_z27500::create)];

pub fn create(vehicle: &LoadedVehicle, start: &Start) -> anyhow::Result<CreatedVehicle> {
    let settings = vehicle.file.simple_settings();
    if start.driven_by == DrivenBy::Ai && vehicle.file.ai_simulation == AiSimulation::Simple {
        return Ok(simple::create(&settings, start));
    }
    if let Some(name) = &vehicle.file.simulation {
        let (_, create_native) = NATIVE_MODULES
            .iter()
            .find(|(known, _)| known == name)
            .with_context(|| {
                let known_names = NATIVE_MODULES.map(|(known, _)| known).join(", ");
                format!("simulation: no module {name:?}, expected one of: {known_names}")
            })?;
        return Ok(create_native(&settings, start));
    }
    match &vehicle.files.simulation {
        Some(path) => wasm::create(path, start),
        None => Ok(simple::create(&settings, start)),
    }
}
