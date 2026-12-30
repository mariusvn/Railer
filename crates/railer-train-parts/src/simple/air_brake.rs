//! Distributors and brake cylinders of an automatic air brake: the lower the pressure in the brake
//! pipe, the stronger the braking.

use railer_train::StepOutput;
use railer_train::names::pipes::{FULL_SERVICE_PIPE_BAR, RELEASED_PIPE_BAR};
use serde::Deserialize;

use super::slip_protection::SlipProtection;
use super::{Equipment, EquipmentInput, EquipmentState, MOTOR_AXLES, TRAILER_AXLES, VehicleStatus};
use crate::checks::{approach, ensure_not_negative, ensure_positive};

/// Distributors ignore a smaller drop, so that a pipe almost refilled does release the brakes.
const IGNORED_REDUCTION_BAR: f64 = 0.05;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AirBrakeSettings {
    /// Braking force at the rails of all motor axles together, at the maximum cylinder pressure.
    pub motor_axle_force_newtons: f64,
    pub trailer_axle_force_newtons: f64,
    pub maximum_cylinder_bar: f64,
    /// From empty to the maximum pressure, and back.
    pub fill_seconds: f64,
    pub release_seconds: f64,
    /// Eases the brakes of the wheels that slide. Without it, they lock.
    #[serde(default)]
    pub wheel_slide_protection: bool,
}

struct AirBrake {
    settings: AirBrakeSettings,
    /// What the distributors send, before the slide protection.
    motor_bar: f64,
    trailer_bar: f64,
    motor_protection: SlipProtection,
    trailer_protection: SlipProtection,
}

impl AirBrakeSettings {
    pub fn validate(&self) -> anyhow::Result<()> {
        ensure_not_negative("motor_axle_force_newtons", self.motor_axle_force_newtons)?;
        ensure_not_negative(
            "trailer_axle_force_newtons",
            self.trailer_axle_force_newtons,
        )?;
        ensure_positive("maximum_cylinder_bar", self.maximum_cylinder_bar)?;
        ensure_positive("fill_seconds", self.fill_seconds)?;
        ensure_positive("release_seconds", self.release_seconds)
    }

    pub(super) fn build(&self) -> Box<dyn Equipment> {
        Box::new(AirBrake {
            settings: self.clone(),
            motor_bar: 0.0,
            trailer_bar: 0.0,
            motor_protection: SlipProtection::new(self.wheel_slide_protection),
            trailer_protection: SlipProtection::new(self.wheel_slide_protection),
        })
    }

    fn next_cylinder_bar(&self, current_bar: f64, target_bar: f64, step_seconds: f64) -> f64 {
        let full_stroke_seconds = if target_bar > current_bar {
            self.fill_seconds
        } else {
            self.release_seconds
        };
        let largest_change = self.maximum_cylinder_bar / full_stroke_seconds * step_seconds;
        approach(current_bar, target_bar, largest_change)
    }
}

impl Equipment for AirBrake {
    fn step(
        &mut self,
        input: &EquipmentInput,
        status: &mut VehicleStatus,
        output: &mut StepOutput,
    ) {
        let settings = &self.settings;
        let reduction_bar = RELEASED_PIPE_BAR - input.brake_pipe_bar;
        status.brake_demand = if reduction_bar < IGNORED_REDUCTION_BAR {
            0.0
        } else {
            (reduction_bar / (RELEASED_PIPE_BAR - FULL_SERVICE_PIPE_BAR)).min(1.0)
        };
        let target_bar = status.brake_demand * settings.maximum_cylinder_bar;
        self.trailer_bar =
            settings.next_cylinder_bar(self.trailer_bar, target_bar, input.step_seconds);
        self.motor_bar = settings.next_cylinder_bar(
            self.motor_bar,
            target_bar * (1.0 - status.electric_brake_share),
            input.step_seconds,
        );

        let motor_axle_force =
            settings.motor_axle_force_newtons * self.motor_bar / settings.maximum_cylinder_bar;
        let trailer_axle_force =
            settings.trailer_axle_force_newtons * self.trailer_bar / settings.maximum_cylinder_bar;
        let speed = input.speed.abs();
        for (protection, group) in [
            (&mut self.motor_protection, MOTOR_AXLES),
            (&mut self.trailer_protection, TRAILER_AXLES),
        ] {
            protection.update(input.wheels[group].slip_speed, speed, input.step_seconds);
        }
        output.wheels[MOTOR_AXLES].braking_newtons +=
            motor_axle_force * self.motor_protection.effort_share;
        output.wheels[TRAILER_AXLES].braking_newtons +=
            trailer_axle_force * self.trailer_protection.effort_share;
        status.motor_cylinder_bar = self.motor_bar * self.motor_protection.effort_share;
        status.trailer_cylinder_bar = self.trailer_bar * self.trailer_protection.effort_share;
    }

    fn state(&self) -> EquipmentState {
        EquipmentState::AirBrake {
            motor_bar: self.motor_bar,
            trailer_bar: self.trailer_bar,
            motor_effort_share: self.motor_protection.effort_share,
            trailer_effort_share: self.trailer_protection.effort_share,
        }
    }

    fn set_state(&mut self, state: EquipmentState) {
        if let EquipmentState::AirBrake {
            motor_bar,
            trailer_bar,
            motor_effort_share,
            trailer_effort_share,
        } = state
        {
            self.motor_bar = motor_bar;
            self.trailer_bar = trailer_bar;
            self.motor_protection.effort_share = motor_effort_share;
            self.trailer_protection.effort_share = trailer_effort_share;
        }
    }
}
