//! Electromagnets pressed on the rails in an emergency. They do not depend on wheel adhesion.

use railer_train::StepOutput;
use serde::Deserialize;

use super::{Brake, Equipment, EquipmentInput, EquipmentState, VehicleStatus};
use crate::checks::{approach, ensure_positive};

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackBrakeSettings {
    pub force_newtons: f64,
    /// From the emergency order to the full force.
    pub application_seconds: f64,
}

struct TrackBrake {
    settings: TrackBrakeSettings,
    force_newtons: f64,
}

impl TrackBrakeSettings {
    pub fn validate(&self) -> anyhow::Result<()> {
        ensure_positive("force_newtons", self.force_newtons)?;
        ensure_positive("application_seconds", self.application_seconds)
    }

    pub(super) fn build(&self) -> Box<dyn Equipment> {
        Box::new(TrackBrake {
            settings: self.clone(),
            force_newtons: 0.0,
        })
    }
}

impl Equipment for TrackBrake {
    fn step(
        &mut self,
        input: &EquipmentInput,
        _status: &mut VehicleStatus,
        output: &mut StepOutput,
    ) {
        let settings = &self.settings;
        let target = if input.controls.brake == Brake::Emergency {
            settings.force_newtons
        } else {
            0.0
        };
        let largest_change =
            settings.force_newtons / settings.application_seconds * input.step_seconds;
        self.force_newtons = approach(self.force_newtons, target, largest_change);
        output.track_brake_newtons += self.force_newtons;
    }

    fn state(&self) -> EquipmentState {
        EquipmentState::TrackBrake {
            force_newtons: self.force_newtons,
        }
    }

    fn set_state(&mut self, state: EquipmentState) {
        if let EquipmentState::TrackBrake { force_newtons } = state {
            self.force_newtons = force_newtons;
        }
    }
}
