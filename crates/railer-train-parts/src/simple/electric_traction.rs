//! Electric motors: they pull with power from the line, and brake without needing it.

use anyhow::{Context, ensure};
use railer_train::StepOutput;
use serde::Deserialize;

use super::slip_protection::{SlipControl, SlipProtection};
use super::{Brake, Equipment, EquipmentInput, EquipmentState, MOTOR_AXLES, VehicleStatus};
use crate::checks::{approach, ensure_not_negative, ensure_positive};

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ElectricTractionSettings {
    pub starting_effort_newtons: f64,
    /// At the wheels.
    pub maximum_power_watts: f64,
    /// From nothing to the starting effort. The electric brake builds up at the same rate.
    pub effort_rise_seconds: f64,
    /// Power at the wheels divided by power taken from the line.
    pub efficiency: f64,
    pub auxiliary_power_watts: f64,
    #[serde(default)]
    pub electric_brake: Option<ElectricBrakeSettings>,
    #[serde(default)]
    pub slip_control: SlipControl,
    /// The electric brake then changes no faster than this.
    #[serde(default)]
    pub brake_rise_newtons_per_second: Option<f64>,
    /// Of one motor at the starting effort. Without it, no motor current is shown.
    #[serde(default)]
    pub maximum_motor_amperes: Option<f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ElectricBrakeSettings {
    pub effort_newtons: f64,
    pub maximum_power_watts: f64,
    /// Between these two speeds, the effort fades.
    pub full_above_kilometres_per_hour: f64,
    pub none_below_kilometres_per_hour: f64,
}

struct ElectricTraction {
    settings: ElectricTractionSettings,
    /// Asked of the wheels. Positive when pulling, negative when braking.
    effort_newtons: f64,
    protection: SlipProtection,
}

impl ElectricTractionSettings {
    pub fn validate(&self) -> anyhow::Result<()> {
        ensure_positive("starting_effort_newtons", self.starting_effort_newtons)?;
        ensure_positive("maximum_power_watts", self.maximum_power_watts)?;
        ensure_positive("effort_rise_seconds", self.effort_rise_seconds)?;
        ensure_positive("efficiency", self.efficiency)?;
        ensure!(
            self.efficiency <= 1.0,
            "efficiency: expected a number up to 1, got {}",
            self.efficiency
        );
        ensure_not_negative("auxiliary_power_watts", self.auxiliary_power_watts)?;
        if let Some(rate) = self.brake_rise_newtons_per_second {
            ensure_positive("brake_rise_newtons_per_second", rate)?;
        }
        if let Some(amperes) = self.maximum_motor_amperes {
            ensure_positive("maximum_motor_amperes", amperes)?;
        }
        self.electric_brake
            .as_ref()
            .map_or(Ok(()), ElectricBrakeSettings::validate)
            .context("electric_brake")
    }

    pub(super) fn build(&self) -> Box<dyn Equipment> {
        Box::new(ElectricTraction {
            settings: self.clone(),
            effort_newtons: 0.0,
            protection: SlipProtection::with_control(self.slip_control),
        })
    }
}

impl ElectricBrakeSettings {
    pub(super) fn validate(&self) -> anyhow::Result<()> {
        ensure_positive("effort_newtons", self.effort_newtons)?;
        ensure_positive("maximum_power_watts", self.maximum_power_watts)?;
        ensure_not_negative(
            "none_below_kilometres_per_hour",
            self.none_below_kilometres_per_hour,
        )?;
        ensure!(
            self.full_above_kilometres_per_hour.is_finite()
                && self.full_above_kilometres_per_hour > self.none_below_kilometres_per_hour,
            "full_above_kilometres_per_hour: expected a number above none_below_kilometres_per_hour, got {}",
            self.full_above_kilometres_per_hour
        );
        Ok(())
    }

    /// From 0 to 1.
    pub fn available_share(&self, speed: f64) -> f64 {
        ((speed * 3.6 - self.none_below_kilometres_per_hour)
            / (self.full_above_kilometres_per_hour - self.none_below_kilometres_per_hour))
            .clamp(0.0, 1.0)
    }
}

impl Equipment for ElectricTraction {
    fn step(
        &mut self,
        input: &EquipmentInput,
        status: &mut VehicleStatus,
        output: &mut StepOutput,
    ) {
        let settings = &self.settings;
        let controls = input.controls;
        let speed = input.speed.abs();
        let is_supplied = status.line_voltage_volts > 0.0 && controls.line_breaker_closed;
        let can_pull =
            is_supplied && controls.direction != 0.0 && controls.brake != Brake::Emergency;
        if !can_pull {
            self.effort_newtons = self.effort_newtons.min(0.0);
        }

        status.electric_brake_share = settings
            .electric_brake
            .as_ref()
            .map_or(0.0, |brake| brake.available_share(speed));
        let power = controls.power.clamp(-1.0, 1.0);
        let braking = status.brake_demand.max(-power);
        let target = if braking > 0.0 {
            settings.electric_brake.as_ref().map_or(0.0, |brake| {
                let largest_effort = brake.effort_newtons.min(brake.maximum_power_watts / speed);
                -braking * status.electric_brake_share * largest_effort
            })
        } else if can_pull {
            // Without electronics the wheels may run away, and the motors follow them.
            let motor_speed = match settings.slip_control {
                SlipControl::Electronic => speed,
                SlipControl::Simple | SlipControl::None => {
                    speed + input.wheels[MOTOR_AXLES].slip_speed
                }
            };
            power
                * settings
                    .starting_effort_newtons
                    .min(settings.maximum_power_watts / motor_speed)
        } else {
            0.0
        };
        let is_brake_change =
            self.effort_newtons < 0.0 || (self.effort_newtons == 0.0 && target < 0.0);
        let newtons_per_second = settings
            .brake_rise_newtons_per_second
            .filter(|_| is_brake_change)
            .unwrap_or(settings.starting_effort_newtons / settings.effort_rise_seconds);
        let largest_change = newtons_per_second * input.step_seconds;
        self.effort_newtons = approach(self.effort_newtons, target, largest_change);

        let is_braking = self.effort_newtons < 0.0;
        let wheels = input.wheels[MOTOR_AXLES];
        self.protection
            .update(wheels.slip_speed, speed, input.step_seconds);
        let asked = self.effort_newtons.abs() * self.protection.effort_share;
        // While the wheels slip, only what the rails passed on counts.
        let passed_on = if wheels.slip_speed == 0.0 {
            asked
        } else if is_braking {
            wheels.braking_newtons.min(asked)
        } else {
            wheels.driving_newtons.abs().min(asked)
        };
        (
            status.traction_effort_newtons,
            status.electric_brake_effort_newtons,
        ) = if is_braking {
            (0.0, passed_on)
        } else {
            (passed_on, 0.0)
        };
        status.traction_share = status.traction_effort_newtons / settings.starting_effort_newtons;
        status.electric_brake_effort_share =
            settings.electric_brake.as_ref().map_or(0.0, |brake| {
                status.electric_brake_effort_newtons / brake.effort_newtons
            });
        status.line_current_amperes = if is_supplied {
            (status.traction_effort_newtons * speed / settings.efficiency
                + settings.auxiliary_power_watts)
                / status.line_voltage_volts
        } else {
            0.0
        };
        if let Some(maximum_amperes) = settings.maximum_motor_amperes {
            let amperes = maximum_amperes * asked / settings.starting_effort_newtons;
            let (traction_amperes, brake_amperes) = if is_braking {
                (0.0, amperes)
            } else {
                (amperes, 0.0)
            };
            // The slipping motor draws less.
            let slipping_share = (1.0 - wheels.slip_speed / 3.0).clamp(0.0, 1.0);
            status.traction_current_amperes =
                Some([traction_amperes, traction_amperes * slipping_share]);
            status.brake_current_amperes = Some(brake_amperes);
        }
        if is_braking {
            output.wheels[MOTOR_AXLES].braking_newtons += asked;
        } else {
            output.wheels[MOTOR_AXLES].driving_newtons += controls.direction * asked;
        }
    }

    fn state(&self) -> EquipmentState {
        EquipmentState::ElectricTraction {
            effort_newtons: self.effort_newtons,
            effort_share: self.protection.effort_share,
        }
    }

    fn set_state(&mut self, state: EquipmentState) {
        if let EquipmentState::ElectricTraction {
            effort_newtons,
            effort_share,
        } = state
        {
            self.effort_newtons = effort_newtons;
            self.protection.effort_share = effort_share;
        }
    }
}
