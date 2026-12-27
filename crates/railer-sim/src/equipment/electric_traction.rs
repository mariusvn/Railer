//! Electric motors: they pull with power from the line, and brake without needing it.

use anyhow::{Context, ensure};
use serde::Deserialize;

use super::wheel_grip::WheelGrip;
use super::{Effort, Equipment, EquipmentInput, VehicleStatus, approach};
use crate::format::{ensure_not_negative, ensure_positive};
use crate::train::{BrakeHandle, Reverser};
use crate::world::STEP_SECONDS;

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
    /// Inverters always limit the slip.
    wheels: WheelGrip,
}

impl ElectricTractionSettings {
    pub(super) fn validate(&self) -> anyhow::Result<()> {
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
        self.electric_brake
            .as_ref()
            .map_or(Ok(()), ElectricBrakeSettings::validate)
            .context("electric_brake")
    }

    pub(super) fn build(&self) -> Box<dyn Equipment> {
        Box::new(ElectricTraction {
            settings: self.clone(),
            effort_newtons: 0.0,
            wheels: WheelGrip::new(true),
        })
    }
}

impl ElectricBrakeSettings {
    fn validate(&self) -> anyhow::Result<()> {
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
    fn available_share(&self, speed: f64) -> f64 {
        ((speed * 3.6 - self.none_below_kilometres_per_hour)
            / (self.full_above_kilometres_per_hour - self.none_below_kilometres_per_hour))
            .clamp(0.0, 1.0)
    }
}

impl Equipment for ElectricTraction {
    fn step(&mut self, input: &EquipmentInput, status: &mut VehicleStatus) -> Effort {
        let settings = &self.settings;
        let controls = input.controls;
        let speed = input.speed.abs();
        let is_supplied = status.line_voltage_volts > 0.0 && controls.line_breaker_closed;
        let can_pull = is_supplied
            && controls.reverser != Reverser::Neutral
            && controls.brake != BrakeHandle::Emergency;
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
            power
                * settings
                    .starting_effort_newtons
                    .min(settings.maximum_power_watts / speed)
        } else {
            0.0
        };
        let largest_change =
            settings.starting_effort_newtons / settings.effort_rise_seconds * STEP_SECONDS;
        self.effort_newtons = approach(self.effort_newtons, target, largest_change);

        let is_braking = self.effort_newtons < 0.0;
        let transmitted = self.wheels.transmit(
            self.effort_newtons.abs(),
            input.motor_axle_grip_newtons,
            speed,
            if is_braking { speed } else { f64::INFINITY },
        );
        status.wheel_slip = status.wheel_slip.max(self.wheels.slip_speed);
        (
            status.traction_effort_newtons,
            status.electric_brake_effort_newtons,
        ) = if is_braking {
            (0.0, transmitted)
        } else {
            (transmitted, 0.0)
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
        let direction = match controls.reverser {
            Reverser::Forward => 1.0,
            Reverser::Neutral => 0.0,
            Reverser::Reverse => -1.0,
        };
        Effort {
            driving: direction * status.traction_effort_newtons,
            braking: status.electric_brake_effort_newtons,
        }
    }
}
