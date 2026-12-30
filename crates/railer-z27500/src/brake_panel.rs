//! One brake panel per bogie: distributor, tank, cylinders, isolating cock and release valve. Also
//! the force of the parking brake.

use railer_train::names::pipes::{FULL_SERVICE_PIPE_BAR, RELEASED_PIPE_BAR};
use railer_train::{Start, StartState, StepOutput, WheelState};
use railer_train_parts::checks::approach;
use railer_train_parts::parts::AirTank;
use railer_train_parts::simple::air_brake::AirBrakeSettings;
use railer_train_parts::simple::slip_protection::SlipProtection;

use crate::controls::{BRAKE_COCKS, Control, Positions, RELEASE_VALVES};
use crate::vehicle::Links;

pub(crate) const BOGIE_COUNT: usize = 5;
/// At the two ends of the set.
pub(crate) const MOTOR_BOGIES: [usize; 2] = [0, BOGIE_COUNT - 1];

// Three emergency brakings without the main pipe, and not a full fourth. Estimated volumes.
const TANK_LITRES: f64 = 25.0;
const CYLINDER_LITRES: f64 = 10.0;
/// Litres per second and per bar, through the check valve. Estimated.
const TANK_VALVE_FLOW: f64 = 5.0;
/// Distributors ignore a smaller drop, so that a pipe almost refilled does release the brakes.
const IGNORED_REDUCTION_BAR: f64 = 0.05;
/// Holds 35 per mille at 165 t. Estimated.
const PARKING_BRAKE_NEWTONS: f64 = 60_000.0;
// For the lamps, in bar.
const APPLIED_ABOVE_BAR: f64 = 0.4;
const RELEASED_BELOW_BAR: f64 = 0.2;

struct Panel {
    tank: AirTank,
    cylinder: AirTank,
    protection: SlipProtection,
}

pub(crate) struct BrakePanels {
    settings: AirBrakeSettings,
    panels: [Panel; BOGIE_COUNT],
}

/// From 0 to 1.
fn demand_of(brake_pipe_bar: f64) -> f64 {
    let reduction_bar = RELEASED_PIPE_BAR - brake_pipe_bar;
    if reduction_bar < IGNORED_REDUCTION_BAR {
        0.0
    } else {
        (reduction_bar / (RELEASED_PIPE_BAR - FULL_SERVICE_PIPE_BAR)).min(1.0)
    }
}

impl BrakePanels {
    pub fn new(
        settings: &AirBrakeSettings,
        tank_bar: f64,
        start: &Start,
        links: &mut Links,
    ) -> Self {
        // A cold train is held by its parking brake, with empty cylinders.
        let demand = if start.state == StartState::Ready {
            demand_of(links.brake_pipe_bar)
        } else {
            0.0
        };
        let cylinder_bar = demand * settings.maximum_cylinder_bar;
        links.brake_demand = demand;
        links.cylinders_bar = [cylinder_bar; BOGIE_COUNT];
        links.brake_tanks_bar = [tank_bar; BOGIE_COUNT];
        links.is_brake_applied = cylinder_bar > APPLIED_ABOVE_BAR;
        Self {
            settings: settings.clone(),
            panels: std::array::from_fn(|_| Panel {
                tank: AirTank {
                    volume_litres: TANK_LITRES,
                    bar: tank_bar,
                },
                cylinder: AirTank {
                    volume_litres: CYLINDER_LITRES,
                    bar: cylinder_bar,
                },
                protection: SlipProtection::new(settings.wheel_slide_protection),
            }),
        }
    }

    /// Per bogie: tank bar, cylinder bar and effort share of the slide protection.
    pub fn memory(&self) -> [[f64; 3]; BOGIE_COUNT] {
        self.panels.each_ref().map(|panel| {
            [
                panel.tank.bar,
                panel.cylinder.bar,
                panel.protection.effort_share,
            ]
        })
    }

    pub fn restore_memory(&mut self, memory: [[f64; 3]; BOGIE_COUNT]) {
        for (panel, [tank_bar, cylinder_bar, effort_share]) in self.panels.iter_mut().zip(memory) {
            panel.tank.bar = tank_bar;
            panel.cylinder.bar = cylinder_bar;
            panel.protection.effort_share = effort_share;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        positions: &Positions,
        wheels: &[WheelState],
        speed: f64,
        step_seconds: f64,
        brake_pipe: &AirTank,
        main_pipe: &mut AirTank,
        links: &mut Links,
        output: &mut StepOutput,
    ) {
        let settings = &self.settings;
        links.brake_demand = demand_of(brake_pipe.bar);
        let is_held_for_test = positions.is_on(Control::BrakeTestHold);
        links.wheel_slip = wheels
            .iter()
            .fold(0.0, |slip, bogie| bogie.slip_speed.max(slip));

        for (bogie, panel) in self.panels.iter_mut().enumerate() {
            main_pipe.through_check_valve(&mut panel.tank, TANK_VALVE_FLOW, step_seconds);

            let motor = MOTOR_BOGIES.iter().position(|&motor| motor == bogie);
            let electric_share = motor.map_or(0.0, |motor| links.electric_brake_shares[motor]);
            let is_vented =
                positions.is_on(BRAKE_COCKS[bogie]) || positions.is_on(RELEASE_VALVES[bogie]);
            let mut target_bar =
                links.brake_demand * settings.maximum_cylinder_bar * (1.0 - electric_share);
            if is_held_for_test && motor.is_some() {
                target_bar = target_bar.max(panel.cylinder.bar);
            }
            if is_vented {
                panel.cylinder.bar = 0.0;
            } else {
                let full_stroke_seconds = if target_bar > panel.cylinder.bar {
                    settings.fill_seconds
                } else {
                    settings.release_seconds
                };
                let next_bar = approach(
                    panel.cylinder.bar,
                    target_bar,
                    settings.maximum_cylinder_bar / full_stroke_seconds * step_seconds,
                );
                if next_bar > panel.cylinder.bar {
                    let rise_bar = next_bar - panel.cylinder.bar;
                    panel.tank.feed(&mut panel.cylinder, rise_bar);
                } else {
                    panel.cylinder.bar = next_bar;
                }
            }

            if let Some(wheels) = wheels.get(bogie) {
                panel
                    .protection
                    .update(wheels.slip_speed, speed.abs(), step_seconds);
            }
            let full_force_newtons = if motor.is_some() {
                settings.motor_axle_force_newtons / MOTOR_BOGIES.len() as f64
            } else {
                settings.trailer_axle_force_newtons / (BOGIE_COUNT - MOTOR_BOGIES.len()) as f64
            };
            let cylinder_bar = panel.cylinder.bar * panel.protection.effort_share;
            let mut braking_newtons =
                full_force_newtons * cylinder_bar / settings.maximum_cylinder_bar;
            if links.is_parking_brake_applied {
                braking_newtons += PARKING_BRAKE_NEWTONS / BOGIE_COUNT as f64;
            }
            if let Some(effort) = output.wheels.get_mut(bogie) {
                effort.braking_newtons += braking_newtons;
            }
            links.cylinders_bar[bogie] = cylinder_bar;
            links.brake_tanks_bar[bogie] = panel.tank.bar;
        }

        let highest_bar = links.cylinders_bar.iter().copied().fold(0.0, f64::max);
        let threshold_bar = if links.is_brake_applied {
            RELEASED_BELOW_BAR
        } else {
            APPLIED_ABOVE_BAR
        };
        links.is_brake_applied = highest_bar > threshold_bar;
    }
}
