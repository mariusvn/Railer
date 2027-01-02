//! A diesel engine that turns a generator for electric motors: it pulls without any overhead line.

use anyhow::ensure;
use railer_train::StepOutput;
use serde::{Deserialize, Serialize};

use super::rules::Control;
use super::{Brake, Equipment, EquipmentInput, EquipmentState, MOTOR_AXLES, VehicleStatus};
use crate::checks::{approach, ensure_positive};

// Estimated, all of them.
const CRANKING_SECONDS: f64 = 2.0;
/// From the first firing to idle.
const FIRING_SECONDS: f64 = 1.5;
const STOPPING_SECONDS: f64 = 3.0;
/// Of the starting effort, times the lever: it pushes before the engine has revved up.
const CREEPING_EFFORT_SHARE: f64 = 0.06;
const STOPPED_CHARGE_AMPERES: f64 = -5.0;
const FIRST_CHARGE_AMPERES: f64 = 8.0;
const LASTING_CHARGE_AMPERES: f64 = 2.0;
const CHARGE_FALL_SECONDS: f64 = 60.0;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DieselTractionSettings {
    /// At the wheels, as is the power.
    pub starting_effort_newtons: f64,
    pub maximum_power_watts: f64,
    /// From nothing to the starting effort.
    pub effort_rise_seconds: f64,
    pub idle_revolutions_per_minute: f64,
    pub full_revolutions_per_minute: f64,
    /// From idle to full speed.
    pub revving_seconds: f64,
    /// Of one motor at the starting effort.
    #[serde(default)]
    pub maximum_motor_amperes: Option<f64>,
    #[serde(default)]
    pub field_weakened_above_kilometres_per_hour: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct EngineState {
    pub revolutions_per_minute: f64,
    pub is_running: bool,
    pub battery_charge_amperes: f64,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct DieselTractionMemory {
    revolutions_per_minute: f64,
    is_running: bool,
    cranking_seconds: f64,
    running_seconds: f64,
    effort_newtons: f64,
    /// Keeps a train that starts by itself from undoing the stop button.
    is_stopped_by_driver: bool,
}

struct DieselTraction {
    settings: DieselTractionSettings,
    memory: DieselTractionMemory,
}

impl DieselTractionSettings {
    pub fn validate(&self) -> anyhow::Result<()> {
        ensure_positive("starting_effort_newtons", self.starting_effort_newtons)?;
        ensure_positive("maximum_power_watts", self.maximum_power_watts)?;
        ensure_positive("effort_rise_seconds", self.effort_rise_seconds)?;
        ensure_positive(
            "idle_revolutions_per_minute",
            self.idle_revolutions_per_minute,
        )?;
        ensure!(
            self.full_revolutions_per_minute.is_finite()
                && self.full_revolutions_per_minute > self.idle_revolutions_per_minute,
            "full_revolutions_per_minute: expected a number above idle_revolutions_per_minute, got {}",
            self.full_revolutions_per_minute
        );
        ensure_positive("revving_seconds", self.revving_seconds)?;
        if let Some(amperes) = self.maximum_motor_amperes {
            ensure_positive("maximum_motor_amperes", amperes)?;
        }
        if let Some(speed) = self.field_weakened_above_kilometres_per_hour {
            ensure_positive("field_weakened_above_kilometres_per_hour", speed)?;
        }
        Ok(())
    }

    pub(super) fn build(&self) -> Box<dyn Equipment> {
        Box::new(DieselTraction {
            settings: self.clone(),
            memory: DieselTractionMemory::default(),
        })
    }
}

impl DieselTraction {
    fn run_engine(&mut self, input: &EquipmentInput) {
        let settings = &self.settings;
        let controls = input.controls;
        let memory = &mut self.memory;
        let has_fuel = controls.positions.is_on(Control::FuelPump);
        let is_start_held = controls.positions.is_on(Control::EngineStart);
        let is_stop_held = controls.positions.is_on(Control::EngineStop);
        if is_stop_held {
            memory.is_stopped_by_driver = true;
        } else if is_start_held || !has_fuel {
            memory.is_stopped_by_driver = false;
        }
        let starts_by_itself =
            (controls.is_easy || !controls.is_leading) && !memory.is_stopped_by_driver;
        if !has_fuel || is_stop_held {
            memory.is_running = false;
            memory.cranking_seconds = 0.0;
        } else if !memory.is_running && (is_start_held || starts_by_itself) {
            memory.cranking_seconds += input.step_seconds;
            if memory.cranking_seconds >= CRANKING_SECONDS {
                memory.is_running = true;
                memory.cranking_seconds = 0.0;
                memory.running_seconds = 0.0;
            }
        } else {
            memory.cranking_seconds = 0.0;
        }

        let range = settings.full_revolutions_per_minute - settings.idle_revolutions_per_minute;
        let (target, rate) = if memory.is_running {
            memory.running_seconds += input.step_seconds;
            (
                settings.idle_revolutions_per_minute + range * controls.power.clamp(0.0, 1.0),
                if memory.revolutions_per_minute < settings.idle_revolutions_per_minute {
                    settings.idle_revolutions_per_minute / FIRING_SECONDS
                } else {
                    range / settings.revving_seconds
                },
            )
        } else {
            (0.0, settings.full_revolutions_per_minute / STOPPING_SECONDS)
        };
        memory.revolutions_per_minute = approach(
            memory.revolutions_per_minute,
            target,
            rate * input.step_seconds,
        );
    }

    fn battery_charge_amperes(&self, has_fuel: bool) -> f64 {
        if self.memory.is_running {
            let fallen_share = (self.memory.running_seconds / CHARGE_FALL_SECONDS).min(1.0);
            FIRST_CHARGE_AMPERES + (LASTING_CHARGE_AMPERES - FIRST_CHARGE_AMPERES) * fallen_share
        } else if has_fuel {
            STOPPED_CHARGE_AMPERES
        } else {
            0.0
        }
    }

    /// What the generator gives at this lever position and wheel speed.
    fn target_effort_newtons(&self, lever: f64, wheel_speed: f64) -> f64 {
        let settings = &self.settings;
        let speed_share = ((self.memory.revolutions_per_minute
            - settings.idle_revolutions_per_minute)
            / (settings.full_revolutions_per_minute - settings.idle_revolutions_per_minute))
            .clamp(0.0, 1.0);
        let available_watts = settings.maximum_power_watts * speed_share;
        // The floor keeps 0 / 0 away at a standstill.
        let effort =
            (settings.starting_effort_newtons * lever).min(available_watts / wheel_speed.max(0.1));
        effort.max(CREEPING_EFFORT_SHARE * settings.starting_effort_newtons * lever)
    }
}

impl Equipment for DieselTraction {
    fn step(
        &mut self,
        input: &EquipmentInput,
        status: &mut VehicleStatus,
        output: &mut StepOutput,
    ) {
        self.run_engine(input);
        let controls = input.controls;
        let speed = input.speed.abs();
        let wheels = input.wheels[MOTOR_AXLES];
        let lever = controls.power.clamp(0.0, 1.0);
        // As on the electric traction, an asked brake cuts the pull.
        let can_pull = self.memory.is_running
            && controls.direction != 0.0
            && controls.brake != Brake::Emergency
            && status.brake_demand <= 0.0;
        if can_pull {
            let target = self.target_effort_newtons(lever, speed + wheels.slip_speed);
            let largest_change = self.settings.starting_effort_newtons
                / self.settings.effort_rise_seconds
                * input.step_seconds;
            self.memory.effort_newtons =
                approach(self.memory.effort_newtons, target, largest_change);
        } else {
            self.memory.effort_newtons = 0.0;
        }

        let asked = self.memory.effort_newtons;
        // While the wheels slip, only what the rails passed on counts.
        let passed_on = if wheels.slip_speed == 0.0 {
            asked
        } else {
            wheels.driving_newtons.abs().min(asked)
        };
        let settings = &self.settings;
        status.traction_effort_newtons = passed_on;
        status.traction_share = passed_on / settings.starting_effort_newtons;
        status.traction_current_amperes = settings.maximum_motor_amperes.map(|amperes| {
            let first = amperes * asked / settings.starting_effort_newtons;
            [
                first,
                first * (1.0 - wheels.slip_speed / 3.0).clamp(0.0, 1.0),
            ]
        });
        status.is_field_weakened = settings
            .field_weakened_above_kilometres_per_hour
            .map(|above| asked > 0.0 && speed * 3.6 > above);
        status.engine = Some(EngineState {
            revolutions_per_minute: self.memory.revolutions_per_minute,
            is_running: self.memory.is_running,
            battery_charge_amperes: self
                .battery_charge_amperes(controls.positions.is_on(Control::FuelPump)),
        });
        output.wheels[MOTOR_AXLES].driving_newtons += controls.direction * asked;
    }

    fn start(&mut self, is_ready: bool, status: &mut VehicleStatus) {
        if is_ready {
            self.memory.is_running = true;
            self.memory.revolutions_per_minute = self.settings.idle_revolutions_per_minute;
            self.memory.running_seconds = CHARGE_FALL_SECONDS;
        }
        status.engine = Some(EngineState {
            revolutions_per_minute: self.memory.revolutions_per_minute,
            is_running: is_ready,
            battery_charge_amperes: self.battery_charge_amperes(is_ready),
        });
    }

    fn state(&self) -> EquipmentState {
        EquipmentState::DieselTraction(self.memory)
    }

    fn set_state(&mut self, state: EquipmentState) {
        if let EquipmentState::DieselTraction(memory) = state {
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
    fn the_engine_starts_with_the_button_and_then_creeps_at_a_standstill() {
        let mut traction = DieselTraction {
            settings: DieselTractionSettings {
                starting_effort_newtons: 200_000.0,
                maximum_power_watts: 500_000.0,
                effort_rise_seconds: 2.0,
                idle_revolutions_per_minute: 600.0,
                full_revolutions_per_minute: 1500.0,
                revving_seconds: 5.0,
                maximum_motor_amperes: None,
                field_weakened_above_kilometres_per_hour: None,
            },
            memory: DieselTractionMemory::default(),
        };
        let declaration = VehicleDeclaration {
            wheel_groups: vec![WheelGroup { mass_share: 0.5 }; 2],
            ..VehicleDeclaration::default()
        };
        let mut output = StepOutput::new(&declaration);
        let mut status = VehicleStatus::default();
        let mut controls = Controls {
            direction: 1.0,
            is_leading: true,
            ..Controls::default()
        };
        let mut step = |controls, status: &mut VehicleStatus| {
            output.clear_for_step();
            let input = EquipmentInput {
                controls,
                speed: 0.0,
                step_seconds: 0.01,
                line_voltage_volts: 0.0,
                wheels: &[WheelState::default(); 2],
                brake_pipe_bar: 5.0,
                moving_door_sides: 0,
                train_length: 15.0,
                reads_signals: false,
            };
            traction.step(&input, status, &mut output);
        };
        step(controls, &mut status);
        controls.positions.set(Control::FuelPump, 1.0);
        controls.positions.set(Control::EngineStart, 1.0);
        for _ in 0..350 {
            step(controls, &mut status);
        }
        assert!(status.engine.is_some_and(|engine| engine.is_running));

        controls.positions.set(Control::EngineStart, 0.0);
        controls.power = 1.0;
        step(controls, &mut status);
        for _ in 0..19 {
            step(controls, &mut status);
        }
        // Still close to idle: far from the starting effort.
        assert!(status.traction_effort_newtons >= 12_000.0);
        assert!(status.traction_effort_newtons <= 40_000.0);
    }
}
