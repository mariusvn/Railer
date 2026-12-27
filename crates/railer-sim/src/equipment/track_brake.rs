//! Electromagnets pressed on the rails in an emergency. They do not depend on wheel adhesion.

use serde::Deserialize;

use super::{Effort, Equipment, EquipmentInput, VehicleStatus, approach};
use crate::format::ensure_positive;
use crate::train::BrakeHandle;
use crate::world::STEP_SECONDS;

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
    pub(super) fn validate(&self) -> anyhow::Result<()> {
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
    fn step(&mut self, input: &EquipmentInput, _status: &mut VehicleStatus) -> Effort {
        let settings = &self.settings;
        let target = if input.controls.brake == BrakeHandle::Emergency {
            settings.force_newtons
        } else {
            0.0
        };
        let largest_change = settings.force_newtons / settings.application_seconds * STEP_SECONDS;
        self.force_newtons = approach(self.force_newtons, target, largest_change);
        Effort {
            driving: 0.0,
            braking: self.force_newtons,
        }
    }
}
