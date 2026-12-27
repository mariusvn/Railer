//! Distributors and brake cylinders of an automatic air brake: the lower the pressure in the brake
//! pipe, the stronger the braking.

use serde::Deserialize;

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
        Box::new(self.clone())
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

/// The cylinder pressures are kept in the vehicle status.
impl Equipment for AirBrakeSettings {
    fn step(&mut self, input: &EquipmentInput, status: &mut VehicleStatus) -> Effort {
        let reduction_bar = RELEASED_PIPE_BAR - input.brake_pipe_bar;
        status.brake_demand = if reduction_bar < IGNORED_REDUCTION_BAR {
            0.0
        } else {
            (reduction_bar / (RELEASED_PIPE_BAR - FULL_SERVICE_PIPE_BAR)).min(1.0)
        };
        let target_bar = status.brake_demand * self.maximum_cylinder_bar;
        status.trailer_cylinder_bar =
            self.next_cylinder_bar(status.trailer_cylinder_bar, target_bar);
        status.motor_cylinder_bar = self.next_cylinder_bar(
            status.motor_cylinder_bar,
            target_bar * (1.0 - status.electric_brake_share),
        );

        // The electric brake already uses part of the grip of the motor axles.
        let motor_axle_grip =
            (input.motor_axle_grip_newtons - status.electric_brake_effort_newtons).max(0.0);
        let motor_axle_force =
            self.motor_axle_force_newtons * status.motor_cylinder_bar / self.maximum_cylinder_bar;
        let trailer_axle_force = self.trailer_axle_force_newtons * status.trailer_cylinder_bar
            / self.maximum_cylinder_bar;
        Effort {
            driving: 0.0,
            braking: motor_axle_force.min(motor_axle_grip)
                + trailer_axle_force.min(input.trailer_axle_grip_newtons),
        }
    }
}
