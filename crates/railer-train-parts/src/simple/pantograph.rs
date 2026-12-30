//! Connects the vehicle to the overhead line.

use railer_train::StepOutput;
use serde::Deserialize;

use super::{Equipment, EquipmentInput, EquipmentState, VehicleStatus};
use crate::checks::ensure_positive;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PantographSettings {
    /// Ignored: the voltage is that of the line. Kept so that version 1 files stay readable.
    #[serde(default)]
    pub line_voltage_volts: Option<f64>,
}

impl PantographSettings {
    pub fn validate(&self) -> anyhow::Result<()> {
        self.line_voltage_volts
            .map_or(Ok(()), |volts| ensure_positive("line_voltage_volts", volts))
    }

    pub(super) fn build(&self) -> Box<dyn Equipment> {
        Box::new(self.clone())
    }
}

impl Equipment for PantographSettings {
    fn step(
        &mut self,
        input: &EquipmentInput,
        status: &mut VehicleStatus,
        _output: &mut StepOutput,
    ) {
        status.line_voltage_volts = if input.controls.pantograph_raised {
            input.line_voltage_volts
        } else {
            0.0
        };
    }

    fn state(&self) -> EquipmentState {
        EquipmentState::Pantograph
    }

    fn set_state(&mut self, _state: EquipmentState) {}
}
