//! Holds the speed chosen by the driver, with the traction and the electric brake of the
//! locomotive. It never asks for the air brake, so it cannot stop a train.

use railer_train::StepOutput;
use serde::{Deserialize, Serialize};

use super::rules::Control;
use super::{Brake, Equipment, EquipmentInput, EquipmentState, VehicleStatus};
use crate::checks::ensure_positive;

// All estimated.
/// Full power from this far below the set speed, in kilometres per hour.
const FULL_POWER_BELOW: f64 = 4.0;
/// Full electric brake from this far above it.
const FULL_BRAKE_ABOVE: f64 = 8.0;
/// Of the slow correction, which removes the error left on a slope.
const INTEGRAL_PER_SECOND: f64 = 1.0 / (FULL_POWER_BELOW * 30.0);

/// The law of the set speed, shared with the detailed trains.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct SpeedRegulator {
    integral: f64,
}

pub struct WantedSpeed {
    pub kilometres_per_hour: f64,
    /// Of the power lever, from 0 to 1.
    pub largest_power: f64,
}

impl SpeedRegulator {
    /// The power to ask for, from -1 to `largest_power`. `None` when it is not wanted, and it then
    /// starts afresh. The speed is in metres per second.
    pub fn update(
        &mut self,
        wanted: Option<WantedSpeed>,
        speed: f64,
        step_seconds: f64,
    ) -> Option<f64> {
        let Some(wanted) = wanted else {
            *self = Self::default();
            return None;
        };
        let error = wanted.kilometres_per_hour - speed.abs() * 3.6;
        let proportional = if error > 0.0 {
            error / FULL_POWER_BELOW
        } else {
            error / FULL_BRAKE_ABOVE
        };
        let asked = proportional + self.integral;
        let power = asked.clamp(-1.0, wanted.largest_power.max(0.0));
        // No build up while a limit holds the power back.
        if asked == power || (asked > power) != (error > 0.0) {
            self.integral =
                (self.integral + error * INTEGRAL_PER_SECOND * step_seconds).clamp(-1.0, 1.0);
        }
        Some(power)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetSpeedSettings {
    pub maximum_kilometres_per_hour: f64,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct SetSpeedMemory {
    regulator: SpeedRegulator,
}

#[derive(Default)]
struct SetSpeed {
    memory: SetSpeedMemory,
}

impl SetSpeedSettings {
    pub fn validate(&self) -> anyhow::Result<()> {
        ensure_positive(
            "maximum_kilometres_per_hour",
            self.maximum_kilometres_per_hour,
        )
    }

    pub(super) fn build(&self) -> Box<dyn Equipment> {
        Box::new(SetSpeed::default())
    }
}

impl Equipment for SetSpeed {
    fn step(
        &mut self,
        input: &EquipmentInput,
        status: &mut VehicleStatus,
        _output: &mut StepOutput,
    ) {
        let controls = input.controls;
        let chosen = controls.positions[Control::SetSpeed];
        // The lever itself: `controls.power` is already the regulated one.
        let lever = controls.positions[Control::Power];
        let is_wanted = controls.is_leading
            && chosen > 0.0
            && lever > 0.0
            && status.brake_demand == 0.0
            && !matches!(controls.brake, Brake::Apply | Brake::Emergency)
            && controls.direction != 0.0;
        let wanted = is_wanted.then_some(WantedSpeed {
            kilometres_per_hour: chosen,
            largest_power: lever,
        });
        status.regulated_power =
            self.memory
                .regulator
                .update(wanted, input.speed, input.step_seconds);
        status.set_speed_kilometres_per_hour = Some(chosen);
    }

    fn start(&mut self, _is_ready: bool, status: &mut VehicleStatus) {
        status.set_speed_kilometres_per_hour = Some(0.0);
    }

    fn state(&self) -> EquipmentState {
        EquipmentState::SetSpeed(self.memory)
    }

    fn set_state(&mut self, state: EquipmentState) {
        if let EquipmentState::SetSpeed(memory) = state {
            self.memory = memory;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_train_reaches_the_speed_and_holds_it_on_a_grade() {
        const STEP_SECONDS: f64 = 0.01;
        // 400 t on 10 per mille, up then down, with 300 kN and 5 MW.
        for grade_newtons in [39_000.0, -39_000.0] {
            let mut regulator = SpeedRegulator::default();
            let mut speed: f64 = 20.0;
            let mut fastest: f64 = 0.0;
            for _ in 0..60_000 {
                let wanted = WantedSpeed {
                    kilometres_per_hour: 120.0,
                    largest_power: 1.0,
                };
                let power = regulator.update(Some(wanted), speed, STEP_SECONDS).unwrap();
                let effort = power * (5e6 / speed).min(300_000.0);
                speed += (effort - grade_newtons) / 400_000.0 * STEP_SECONDS;
                fastest = fastest.max(speed * 3.6);
            }
            assert!((speed * 3.6 - 120.0).abs() < 1.0, "{}", speed * 3.6);
            assert!(fastest < 123.0, "{fastest}");
        }
    }
}
