//! Connects the vehicle to the overhead line.

use serde::Deserialize;

use super::{Effort, Equipment, EquipmentInput, VehicleStatus};
use crate::format::ensure_positive;

// shortcut: every track is electrified at the voltage of the pantograph, until routes describe
// their overhead line.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PantographSettings {
    pub line_voltage_volts: f64,
}

impl PantographSettings {
    pub(super) fn validate(&self) -> anyhow::Result<()> {
        ensure_positive("line_voltage_volts", self.line_voltage_volts)
    }

    pub(super) fn build(&self) -> Box<dyn Equipment> {
        Box::new(self.clone())
    }
}

impl Equipment for PantographSettings {
    fn step(&mut self, input: &EquipmentInput, status: &mut VehicleStatus) -> Effort {
        status.line_voltage_volts = if input.controls.pantograph_raised {
            self.line_voltage_volts
        } else {
            0.0
        };
        Effort::default()
    }
}
