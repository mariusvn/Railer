//! Distributors and brake cylinders of an automatic air brake: the lower the pressure in the brake
//! pipe, the stronger the braking.

use serde::Deserialize;

use super::wheel_grip::WheelGrip;
use super::{Effort, Equipment, EquipmentInput, VehicleStatus, approach};
use crate::format::{ensure_not_negative, ensure_positive};
use crate::world::STEP_SECONDS;

/// UIC brake pipe pressures.
pub const RELEASED_PIPE_BAR: f64 = 5.0;
pub const FULL_SERVICE_PIPE_BAR: f64 = 3.5;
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
    motor_wheels: WheelGrip,
    trailer_wheels: WheelGrip,
}

impl AirBrakeSettings {
    pub(super) fn validate(&self) -> anyhow::Result<()> {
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
            motor_wheels: WheelGrip::new(self.wheel_slide_protection),
            trailer_wheels: WheelGrip::new(self.wheel_slide_protection),
        })
    }

    fn next_cylinder_bar(&self, current_bar: f64, target_bar: f64) -> f64 {
        let full_stroke_seconds = if target_bar > current_bar {
            self.fill_seconds
        } else {
            self.release_seconds
        };
        let largest_change = self.maximum_cylinder_bar / full_stroke_seconds * STEP_SECONDS;
        approach(current_bar, target_bar, largest_change)
    }
}

impl Equipment for AirBrake {
    fn step(&mut self, input: &EquipmentInput, status: &mut VehicleStatus) -> Effort {
        let settings = &self.settings;
        let reduction_bar = RELEASED_PIPE_BAR - input.brake_pipe_bar;
        status.brake_demand = if reduction_bar < IGNORED_REDUCTION_BAR {
            0.0
        } else {
            (reduction_bar / (RELEASED_PIPE_BAR - FULL_SERVICE_PIPE_BAR)).min(1.0)
        };
        let target_bar = status.brake_demand * settings.maximum_cylinder_bar;
        self.trailer_bar = settings.next_cylinder_bar(self.trailer_bar, target_bar);
        self.motor_bar = settings.next_cylinder_bar(
            self.motor_bar,
            target_bar * (1.0 - status.electric_brake_share),
        );

        // The electric brake already uses part of the grip of the motor axles.
        let motor_axle_grip =
            (input.motor_axle_grip_newtons - status.electric_brake_effort_newtons).max(0.0);
        let motor_axle_force =
            settings.motor_axle_force_newtons * self.motor_bar / settings.maximum_cylinder_bar;
        let trailer_axle_force =
            settings.trailer_axle_force_newtons * self.trailer_bar / settings.maximum_cylinder_bar;
        let speed = input.speed.abs();
        let braking = self
            .motor_wheels
            .transmit(motor_axle_force, motor_axle_grip, speed, speed)
            + self.trailer_wheels.transmit(
                trailer_axle_force,
                input.trailer_axle_grip_newtons,
                speed,
                speed,
            );
        status.motor_cylinder_bar = self.motor_bar * self.motor_wheels.effort_share;
        status.trailer_cylinder_bar = self.trailer_bar * self.trailer_wheels.effort_share;
        status.wheel_slip = status
            .wheel_slip
            .max(self.motor_wheels.slip_speed)
            .max(self.trailer_wheels.slip_speed);
        Effort {
            driving: 0.0,
            braking,
        }
    }
}
