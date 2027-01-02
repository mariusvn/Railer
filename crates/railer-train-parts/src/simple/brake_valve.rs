//! The driver's brake valve, and the emergency valve of the safety systems: they set the pressure
//! asked of the brake pipe.

use railer_train::StepOutput;
use railer_train::names::pipes::{FULL_SERVICE_PIPE_BAR, RELEASED_PIPE_BAR};
use serde::Deserialize;

use super::{Brake, Equipment, EquipmentInput, EquipmentState, VehicleStatus};
use crate::checks::approach;

/// Calibrated on the full service stops of docs/vehicles/z27500.md.
const APPLICATION_BAR_PER_SECOND: f64 = 0.25;
/// Estimated, like the emergency rate.
const RELEASE_BAR_PER_SECOND: f64 = 0.5;
const EMERGENCY_BAR_PER_SECOND: f64 = 5.0;
// Estimated, down to the end.
const QUICK_RELEASE_BAR_PER_SECOND: f64 = 2.0;
/// The overcharge makes up for distributors that were filled above the usual pressure.
const OVERCHARGE_BAR: f64 = 5.4;
/// Slow enough for the distributors not to take its end for a braking.
const OVERCHARGE_END_BAR_PER_SECOND: f64 = 0.01;
/// Metres per second.
pub const PRESSURE_WAVE_SPEED: f64 = 250.0;

/// What the brake valve of a locomotive has more than the usual one. The valve itself works on every
/// vehicle with a cab.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrakeValveSettings {
    /// It also works the valves of the coaches that have them, all at once.
    #[serde(default)]
    pub orders_electropneumatic_brake: bool,
    /// As on the H7A: the handle stays where it is put, instead of springing back to hold.
    #[serde(default)]
    pub has_staying_handle: bool,
}

impl BrakeValveSettings {
    pub fn validate(&self) -> anyhow::Result<()> {
        Ok(())
    }

    pub(super) fn build(&self) -> Box<dyn Equipment> {
        Box::new(self.clone())
    }
}

impl Equipment for BrakeValveSettings {
    fn step(&mut self, _: &EquipmentInput, _: &mut VehicleStatus, _: &mut StepOutput) {}

    fn state(&self) -> EquipmentState {
        EquipmentState::BrakeValve
    }

    fn set_state(&mut self, _state: EquipmentState) {}
}

pub(super) struct ValveButtons {
    pub is_quick_filling: bool,
    pub is_overcharging: bool,
}

pub(super) fn next_reservoir_bar_with(
    reservoir_bar: f64,
    brake: Brake,
    buttons: &ValveButtons,
    step_seconds: f64,
) -> f64 {
    let (target_bar, bar_per_second) = if brake != Brake::Release {
        return next_reservoir_bar(reservoir_bar, brake, step_seconds);
    } else if buttons.is_overcharging {
        (OVERCHARGE_BAR, RELEASE_BAR_PER_SECOND)
    } else if reservoir_bar > RELEASED_PIPE_BAR {
        (RELEASED_PIPE_BAR, OVERCHARGE_END_BAR_PER_SECOND)
    } else if buttons.is_quick_filling {
        (RELEASED_PIPE_BAR, QUICK_RELEASE_BAR_PER_SECOND)
    } else {
        (RELEASED_PIPE_BAR, RELEASE_BAR_PER_SECOND)
    };
    approach(reservoir_bar, target_bar, bar_per_second * step_seconds)
}

/// The equalising reservoir one step later.
pub fn next_reservoir_bar(reservoir_bar: f64, brake: Brake, step_seconds: f64) -> f64 {
    let (target_bar, bar_per_second) = match brake {
        Brake::Release => (RELEASED_PIPE_BAR, RELEASE_BAR_PER_SECOND),
        Brake::Hold => (reservoir_bar, 0.0),
        // After an emergency the pressure is already lower, and must not rise.
        Brake::Apply => (
            reservoir_bar.min(FULL_SERVICE_PIPE_BAR),
            APPLICATION_BAR_PER_SECOND,
        ),
        Brake::Emergency => (0.0, EMERGENCY_BAR_PER_SECOND),
    };
    approach(reservoir_bar, target_bar, bar_per_second * step_seconds)
}
