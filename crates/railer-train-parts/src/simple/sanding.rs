//! Sand under the motor axles, on the button or by itself after a slip.

use railer_train::StepOutput;
use serde::{Deserialize, Serialize};

use super::rules::Control;
use super::{Equipment, EquipmentInput, EquipmentState, MOTOR_AXLES, VehicleStatus};
use crate::checks::ensure_positive;

// As on the Z 27500: a box of 60 litres lasts about 140 minutes.
const LITRES_PER_SECOND: f64 = 60.0 / (140.0 * 60.0);
const SANDED_SHARE: f64 = 0.5;
// Estimated, down to the end. Metres per second.
const SLIP_SPEED: f64 = 0.3;
const STANDSTILL_SPEED: f64 = 0.1;
const SECONDS_AFTER_SLIP: f64 = 3.0;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SandingSettings {
    /// Sand also falls by itself after a slip.
    #[serde(default)]
    pub is_automatic: bool,
    pub box_litres: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct SandingMemory {
    litres: f64,
    seconds_after_slip: f64,
}

struct Sanding {
    is_automatic: bool,
    memory: SandingMemory,
}

impl SandingSettings {
    pub fn validate(&self) -> anyhow::Result<()> {
        ensure_positive("box_litres", self.box_litres)
    }

    pub(super) fn build(&self) -> Box<dyn Equipment> {
        Box::new(Sanding {
            is_automatic: self.is_automatic,
            memory: SandingMemory {
                litres: self.box_litres,
                seconds_after_slip: 0.0,
            },
        })
    }
}

impl Equipment for Sanding {
    fn step(
        &mut self,
        input: &EquipmentInput,
        status: &mut VehicleStatus,
        output: &mut StepOutput,
    ) {
        let positions = input.controls.positions;
        let memory = &mut self.memory;
        memory.seconds_after_slip = if input.wheels[MOTOR_AXLES].slip_speed > SLIP_SPEED {
            SECONDS_AFTER_SLIP
        } else {
            (memory.seconds_after_slip - input.step_seconds).max(0.0)
        };
        let is_by_itself = self.is_automatic
            && memory.seconds_after_slip > 0.0
            && input.speed.abs() > STANDSTILL_SPEED
            && !positions.is_on(Control::SandingCancel);
        let is_sanding = input.controls.is_leading
            && (positions.is_on(Control::Sanding) || is_by_itself)
            && memory.litres > 0.0;
        if is_sanding {
            memory.litres = (memory.litres - LITRES_PER_SECOND * input.step_seconds).max(0.0);
            output.wheels[MOTOR_AXLES].sanded_share = SANDED_SHARE;
        }
        status.is_sanding = Some(is_sanding);
    }

    fn start(&mut self, _is_ready: bool, status: &mut VehicleStatus) {
        status.is_sanding = Some(false);
    }

    fn state(&self) -> EquipmentState {
        EquipmentState::Sanding(self.memory)
    }

    fn set_state(&mut self, state: EquipmentState) {
        if let EquipmentState::Sanding(memory) = state {
            self.memory = memory;
        }
    }
}

#[cfg(test)]
mod tests {
    use railer_train::{VehicleDeclaration, WheelGroup, WheelState};

    use super::super::Controls;
    use super::*;

    #[test]
    fn the_box_empties_and_then_nothing_falls() {
        let mut sanding = SandingSettings {
            is_automatic: false,
            box_litres: LITRES_PER_SECOND,
        }
        .build();
        let mut controls = Controls {
            is_leading: true,
            ..Controls::default()
        };
        controls.positions.set(Control::Sanding, 1.0);
        let input = EquipmentInput {
            controls,
            speed: 0.0,
            step_seconds: 0.6,
            line_voltage_volts: 0.0,
            wheels: &[WheelState::default(); 2],
            brake_pipe_bar: 5.0,
            moving_door_sides: 0,
            train_length: 20.0,
            reads_signals: true,
        };
        let declaration = VehicleDeclaration {
            wheel_groups: vec![WheelGroup { mass_share: 0.5 }; 2],
            ..VehicleDeclaration::default()
        };
        let mut status = VehicleStatus::default();
        let mut output = StepOutput::new(&declaration);
        for is_expected in [true, true, false] {
            sanding.step(&input, &mut status, &mut output);
            assert_eq!(status.is_sanding, Some(is_expected));
        }
    }
}
