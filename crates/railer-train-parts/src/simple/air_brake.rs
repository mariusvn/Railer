//! Distributors and brake cylinders of an automatic air brake: the lower the pressure in the brake
//! pipe, the stronger the braking.

use railer_train::StepOutput;
use railer_train::names::pipes::{FULL_SERVICE_PIPE_BAR, RELEASED_PIPE_BAR};
use serde::Deserialize;

use super::rules::Control;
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
    /// Of the locomotive alone, on its motor axles.
    #[serde(default)]
    pub direct_brake: Option<DirectBrakeSettings>,
    /// The times used while the brake position is on freight.
    #[serde(default)]
    pub freight_position: Option<BrakeTimes>,
    /// Read by the vehicle, which feeds its pipe from the line.
    #[serde(default)]
    pub has_electropneumatic_valve: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DirectBrakeSettings {
    pub maximum_cylinder_bar: f64,
    pub fill_seconds: f64,
    pub release_seconds: f64,
    /// The braking side of the power lever works it, on a vehicle without an electric brake.
    #[serde(default)]
    pub is_on_power_lever: bool,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrakeTimes {
    pub fill_seconds: f64,
    pub release_seconds: f64,
}

struct AirBrake {
    settings: AirBrakeSettings,
    /// What the distributors send, before the slide protection.
    motor_bar: f64,
    trailer_bar: f64,
    direct_bar: f64,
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
        ensure_positive("release_seconds", self.release_seconds)?;
        if let Some(direct) = &self.direct_brake {
            ensure_positive(
                "direct_brake.maximum_cylinder_bar",
                direct.maximum_cylinder_bar,
            )?;
            ensure_positive("direct_brake.fill_seconds", direct.fill_seconds)?;
            ensure_positive("direct_brake.release_seconds", direct.release_seconds)?;
        }
        if let Some(freight) = self.freight_position {
            ensure_positive("freight_position.fill_seconds", freight.fill_seconds)?;
            ensure_positive("freight_position.release_seconds", freight.release_seconds)?;
        }
        Ok(())
    }

    pub(super) fn build(&self) -> Box<dyn Equipment> {
        Box::new(AirBrake {
            settings: self.clone(),
            motor_bar: 0.0,
            trailer_bar: 0.0,
            direct_bar: 0.0,
            motor_protection: SlipProtection::new(self.wheel_slide_protection),
            trailer_protection: SlipProtection::new(self.wheel_slide_protection),
        })
    }

    fn next_cylinder_bar(
        &self,
        current_bar: f64,
        target_bar: f64,
        times: BrakeTimes,
        step_seconds: f64,
    ) -> f64 {
        let full_stroke_seconds = if target_bar > current_bar {
            times.fill_seconds
        } else {
            times.release_seconds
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
        let times = settings
            .freight_position
            .filter(|_| input.controls.positions.is_on(Control::BrakePosition))
            .unwrap_or(BrakeTimes {
                fill_seconds: settings.fill_seconds,
                release_seconds: settings.release_seconds,
            });
        self.trailer_bar =
            settings.next_cylinder_bar(self.trailer_bar, target_bar, times, input.step_seconds);
        self.motor_bar = settings.next_cylinder_bar(
            self.motor_bar,
            target_bar * (1.0 - status.electric_brake_share),
            times,
            input.step_seconds,
        );

        if let Some(direct) = &settings.direct_brake {
            let lever = if input.controls.is_leading {
                let positions = &input.controls.positions;
                let power_lever = if direct.is_on_power_lever {
                    -positions[Control::Power]
                } else {
                    0.0
                };
                positions[Control::DirectBrake]
                    .max(power_lever)
                    .clamp(0.0, 1.0)
            } else {
                0.0
            };
            let direct_target_bar = lever * direct.maximum_cylinder_bar;
            let full_stroke_seconds = if direct_target_bar > self.direct_bar {
                direct.fill_seconds
            } else {
                direct.release_seconds
            };
            self.direct_bar = approach(
                self.direct_bar,
                direct_target_bar,
                direct.maximum_cylinder_bar / full_stroke_seconds * input.step_seconds,
            );
            status.direct_brake_bar = Some(self.direct_bar);
        }
        // The stronger of the two brakes counts.
        let motor_bar = self.motor_bar.max(self.direct_bar);

        let motor_axle_force =
            settings.motor_axle_force_newtons * motor_bar / settings.maximum_cylinder_bar;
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
        status.motor_cylinder_bar = motor_bar * self.motor_protection.effort_share;
        status.trailer_cylinder_bar = self.trailer_bar * self.trailer_protection.effort_share;
    }

    fn state(&self) -> EquipmentState {
        EquipmentState::AirBrake {
            motor_bar: self.motor_bar,
            trailer_bar: self.trailer_bar,
            motor_effort_share: self.motor_protection.effort_share,
            trailer_effort_share: self.trailer_protection.effort_share,
            direct_bar: self.direct_bar,
        }
    }

    fn set_state(&mut self, state: EquipmentState) {
        if let EquipmentState::AirBrake {
            motor_bar,
            trailer_bar,
            motor_effort_share,
            trailer_effort_share,
            direct_bar,
        } = state
        {
            self.motor_bar = motor_bar;
            self.trailer_bar = trailer_bar;
            self.motor_protection.effort_share = motor_effort_share;
            self.trailer_protection.effort_share = trailer_effort_share;
            self.direct_bar = direct_bar;
        }
    }
}
