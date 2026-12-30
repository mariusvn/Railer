//! One traction inverter per motor bogie, each with half of the effort and power of the vehicle
//! file, and its braking resistor. The laws are those of simple/.

use railer_train::{StepInput, StepOutput};
use railer_train_parts::checks::approach;
use railer_train_parts::simple::electric_traction::ElectricTractionSettings;
use railer_train_parts::simple::slip_protection::SlipProtection;

use crate::brake_panel::MOTOR_BOGIES;
use crate::controls::{Control, Positions};
use crate::vehicle::Links;

const BREAKERS: [Control; 2] = [Control::BreakerInverter1, Control::BreakerInverter2];
// Estimated. A stop from 160 km/h puts less than 50 MJ into one resistor.
const RESISTOR_FADE_JOULES: f64 = 150e6;
const RESISTOR_FULL_JOULES: f64 = 200e6;
const RESISTOR_COOLING_SECONDS: f64 = 240.0;

struct Inverter {
    /// Asked of the wheels. Positive when pulling, negative when braking.
    effort_newtons: f64,
    protection: SlipProtection,
    resistor_joules: f64,
}

pub(crate) struct Traction {
    settings: ElectricTractionSettings,
    inverters: [Inverter; 2],
}

impl Traction {
    pub fn new(settings: &ElectricTractionSettings) -> Self {
        Self {
            settings: settings.clone(),
            inverters: std::array::from_fn(|_| Inverter {
                effort_newtons: 0.0,
                protection: SlipProtection::new(true),
                resistor_joules: 0.0,
            }),
        }
    }

    /// Per inverter: effort, effort share of the slip protection and heat of the resistor.
    pub fn memory(&self) -> [[f64; 3]; 2] {
        self.inverters.each_ref().map(|inverter| {
            [
                inverter.effort_newtons,
                inverter.protection.effort_share,
                inverter.resistor_joules,
            ]
        })
    }

    pub fn restore_memory(&mut self, memory: [[f64; 3]; 2]) {
        for (inverter, [effort_newtons, effort_share, resistor_joules]) in
            self.inverters.iter_mut().zip(memory)
        {
            inverter.effort_newtons = effort_newtons;
            inverter.protection.effort_share = effort_share;
            inverter.resistor_joules = resistor_joules;
        }
    }

    pub fn step(
        &mut self,
        positions: &Positions,
        input: &StepInput,
        links: &mut Links,
        output: &mut StepOutput,
    ) {
        let settings = &self.settings;
        let share = 1.0 / self.inverters.len() as f64;
        let starting_effort_newtons = settings.starting_effort_newtons * share;
        let speed = input.speed.abs();
        let step_seconds = input.step_seconds;
        let power = positions.get(Control::Power).clamp(-1.0, 1.0);
        let demand = links.brake_demand.max(-power);
        let mut pulling_newtons = 0.0;
        let mut braking_newtons = 0.0;

        for (index, inverter) in self.inverters.iter_mut().enumerate() {
            // Braking needs no line: the energy goes into the resistor.
            let is_supplied = links.is_prepared && positions.is_on(BREAKERS[index]);
            let is_fed = is_supplied && links.bus_voltage_volts > 0.0;
            links.is_inverter_available[index] = is_fed;
            let can_pull = is_fed && positions.direction() != 0.0 && links.is_traction_allowed;
            let resistor_share = ((RESISTOR_FULL_JOULES - inverter.resistor_joules)
                / (RESISTOR_FULL_JOULES - RESISTOR_FADE_JOULES))
                .clamp(0.0, 1.0);
            let brake = settings.electric_brake.as_ref().filter(|_| is_supplied);
            // What it can give now, asked or not: air does the rest.
            let available_share =
                brake.map_or(0.0, |brake| brake.available_share(speed)) * resistor_share;
            links.electric_brake_shares[index] = available_share;

            if !can_pull {
                inverter.effort_newtons = inverter.effort_newtons.min(0.0);
            }
            if !is_supplied {
                inverter.effort_newtons = 0.0;
            }
            let target_newtons = if demand > 0.0 {
                brake.map_or(0.0, |brake| {
                    let largest_newtons = (brake.effort_newtons * share)
                        .min(brake.maximum_power_watts * share / speed);
                    -demand * available_share * largest_newtons
                })
            } else if can_pull {
                power * starting_effort_newtons.min(settings.maximum_power_watts * share / speed)
            } else {
                0.0
            };
            inverter.effort_newtons = approach(
                inverter.effort_newtons,
                target_newtons,
                starting_effort_newtons / settings.effort_rise_seconds * step_seconds,
            );

            let is_braking = inverter.effort_newtons < 0.0;
            let bogie = MOTOR_BOGIES[index];
            let wheels = input.wheels.get(bogie).copied().unwrap_or_default();
            inverter
                .protection
                .update(wheels.slip_speed, speed, step_seconds);
            let asked_newtons = inverter.effort_newtons.abs() * inverter.protection.effort_share;
            // While the wheels slip, only what the rails passed on counts.
            let passed_newtons = if wheels.slip_speed == 0.0 {
                asked_newtons
            } else if is_braking {
                wheels.braking_newtons.min(asked_newtons)
            } else {
                wheels.driving_newtons.abs().min(asked_newtons)
            };
            let resistor_watts = if is_braking {
                braking_newtons += passed_newtons;
                passed_newtons * speed
            } else {
                pulling_newtons += passed_newtons;
                0.0
            };
            inverter.resistor_joules += (resistor_watts
                - inverter.resistor_joules / RESISTOR_COOLING_SECONDS)
                * step_seconds;
            if let Some(effort) = output.wheels.get_mut(bogie) {
                if is_braking {
                    effort.braking_newtons += asked_newtons;
                } else {
                    effort.driving_newtons += positions.direction() * asked_newtons;
                }
            }
        }

        links.traction_effort_newtons = pulling_newtons;
        links.electric_brake_effort_newtons = braking_newtons;
        links.traction_share = pulling_newtons / settings.starting_effort_newtons;
        links.electric_brake_effort_share = settings
            .electric_brake
            .as_ref()
            .map_or(0.0, |brake| braking_newtons / brake.effort_newtons);
        links.line_current_amperes = if links.bus_voltage_volts > 0.0 {
            let auxiliary_watts = if links.is_converter_running {
                settings.auxiliary_power_watts
            } else {
                0.0
            };
            (pulling_newtons * speed / settings.efficiency + auxiliary_watts)
                / links.bus_voltage_volts
        } else {
            0.0
        };
        output.line_current_amperes = links.line_current_amperes;
    }
}
