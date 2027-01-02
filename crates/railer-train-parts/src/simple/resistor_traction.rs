//! Direct current motors fed through resistors, which a camshaft takes out one notch at a time.
//!
//! Currents are shares of the largest one, which gives the starting effort with the full field.

use anyhow::{Context, ensure};
use railer_train::StepOutput;
use serde::{Deserialize, Serialize};

use super::electric_traction::ElectricBrakeSettings;
use super::rules::Control;
use super::{Brake, Equipment, EquipmentInput, EquipmentState, MOTOR_AXLES, VehicleStatus};
use crate::checks::{ensure_not_negative, ensure_positive};

// Estimated, all of them, as shares and seconds of a notched locomotive.
const MOTOR_RESISTANCE: f64 = 0.05;
const NOMINAL_LINE_VOLTS: f64 = 1500.0;
/// Of the line voltage across each motor.
const SERIES_START_VOLTAGE_SHARE: f64 = 0.25;
const FIRST_COUPLING_VOLTAGE_SHARE: f64 = 0.5;
const SECOND_COUPLING_VOLTAGE_SHARE: f64 = 1.0;
/// At a standstill, on the first notch.
const FIRST_NOTCH_CURRENT: f64 = 0.3;
const SECOND_COUPLING_FIRST_RESISTANCE: f64 = 0.5;
const HIGHEST_CURRENT: f64 = 1.25;
/// The camshaft does not go on to a notch that would draw more.
const HIGHEST_NOTCHING_CURRENT: f64 = 1.05;
const NOTCHING_SLIP: f64 = 0.5;
const SLIP_WAIT_SECONDS: f64 = 1.0;
const HEAT_FALL_SECONDS: f64 = 120.0;
const COOL_ENOUGH_HEAT: f64 = 0.6;
const GEAR_SPEED_MARGIN: f64 = 1.05;
/// In easy handling, the field is weakened below the first current and strengthened above the other.
const EASY_WEAKENING_CURRENT: f64 = 0.9;
const EASY_STRENGTHENING_CURRENT: f64 = 1.05;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GearSettings {
    pub starting_effort_newtons: f64,
    pub maximum_kilometres_per_hour: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResistorBrakeSettings {
    pub notches: u32,
    pub electric: ElectricBrakeSettings,
    /// On the last notch, at the full effort.
    pub maximum_amperes: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResistorTractionSettings {
    /// With one motor at its largest current and the full field.
    pub starting_effort_newtons: f64,
    /// On the last coupling, with no resistor left and the full field.
    pub full_effort_up_to_kilometres_per_hour: f64,
    /// Of the first coupling, then of the second one.
    pub notches: (u32, u32),
    pub notch_seconds: f64,
    /// 0 without field weakening.
    pub field_notches: u32,
    /// Of the full field, at the last field notch.
    pub weakest_field: f64,
    #[serde(default)]
    pub has_series_start: bool,
    #[serde(default)]
    pub freight_gear: Option<GearSettings>,
    pub passenger_maximum_kilometres_per_hour: f64,
    pub maximum_motor_amperes: f64,
    pub motors_in_parallel: u32,
    pub auxiliary_power_watts: f64,
    /// Of full current on the first notch until the traction is cut.
    pub resistor_heat_seconds: f64,
    #[serde(default)]
    pub brake: Option<ResistorBrakeSettings>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct NotchState {
    pub traction: u32,
    pub traction_count: u32,
    pub brake: u32,
    pub brake_count: u32,
    pub first_coupling_count: u32,
    pub field: u32,
    pub field_count: u32,
    pub are_resistors_in: bool,
    pub is_in_series: bool,
    pub is_in_parallel: bool,
    pub resistor_heat: f64,
    pub are_resistors_too_hot: bool,
    pub is_too_fast_for_gear: bool,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct ResistorTractionMemory {
    traction_notch: u32,
    brake_notch: u32,
    field_notch: u32,
    /// Since the last step of each.
    traction_seconds: f64,
    brake_seconds: f64,
    field_seconds: f64,
    slip_wait_seconds: f64,
    heat: f64,
    is_too_hot: bool,
    is_series_start: bool,
}

struct ResistorTraction {
    settings: ResistorTractionSettings,
    memory: ResistorTractionMemory,
}

impl ResistorTractionSettings {
    pub fn validate(&self) -> anyhow::Result<()> {
        ensure_positive("starting_effort_newtons", self.starting_effort_newtons)?;
        ensure_positive(
            "full_effort_up_to_kilometres_per_hour",
            self.full_effort_up_to_kilometres_per_hour,
        )?;
        ensure!(
            self.notches.0 >= 2 && self.notches.1 >= 2,
            "notches: expected at least 2 in each coupling, got {:?}",
            self.notches
        );
        ensure_positive("notch_seconds", self.notch_seconds)?;
        ensure!(
            self.weakest_field > 0.0 && self.weakest_field <= 1.0,
            "weakest_field: expected a number above 0 and up to 1, got {}",
            self.weakest_field
        );
        if let Some(gear) = &self.freight_gear {
            ensure_positive(
                "freight_gear.starting_effort_newtons",
                gear.starting_effort_newtons,
            )?;
            ensure_positive(
                "freight_gear.maximum_kilometres_per_hour",
                gear.maximum_kilometres_per_hour,
            )?;
        }
        ensure_positive(
            "passenger_maximum_kilometres_per_hour",
            self.passenger_maximum_kilometres_per_hour,
        )?;
        ensure_positive("maximum_motor_amperes", self.maximum_motor_amperes)?;
        ensure!(
            self.motors_in_parallel > 0,
            "motors_in_parallel: expected at least 1"
        );
        ensure_not_negative("auxiliary_power_watts", self.auxiliary_power_watts)?;
        ensure_positive("resistor_heat_seconds", self.resistor_heat_seconds)?;
        if let Some(brake) = &self.brake {
            ensure!(brake.notches > 0, "brake.notches: expected at least 1");
            ensure_positive("brake.maximum_amperes", brake.maximum_amperes)?;
            brake.electric.validate().context("brake.electric")?;
        }
        Ok(())
    }

    pub(super) fn build(&self) -> Box<dyn Equipment> {
        Box::new(ResistorTraction {
            settings: self.clone(),
            memory: ResistorTractionMemory::default(),
        })
    }

    fn notch_count(&self, is_series_start: bool) -> u32 {
        if is_series_start {
            self.notches.0
        } else {
            self.notches.0 + self.notches.1
        }
    }

    /// True where a coupling has no resistor left.
    fn is_full_notch(&self, notch: u32) -> bool {
        notch == self.notches.0 || notch == self.notches.0 + self.notches.1
    }

    /// Share of the line voltage across a motor, at this notch.
    fn voltage_share(&self, notch: u32, is_series_start: bool) -> f64 {
        if notch > self.notches.0 {
            SECOND_COUPLING_VOLTAGE_SHARE
        } else if is_series_start {
            SERIES_START_VOLTAGE_SHARE
        } else {
            FIRST_COUPLING_VOLTAGE_SHARE
        }
    }

    /// Of the motor and the resistors, from notch 1 on. It falls geometrically in each coupling.
    fn total_resistance(&self, notch: u32, is_series_start: bool) -> f64 {
        let (first_count, second_count) = self.notches;
        let (first_resistance, index, count) = if notch > first_count {
            (
                MOTOR_RESISTANCE + SECOND_COUPLING_FIRST_RESISTANCE,
                notch - first_count - 1,
                second_count,
            )
        } else {
            (
                self.voltage_share(notch, is_series_start) / FIRST_NOTCH_CURRENT,
                notch.saturating_sub(1),
                first_count,
            )
        };
        first_resistance
            * (MOTOR_RESISTANCE / first_resistance)
                .powf(f64::from(index) / f64::from(count.saturating_sub(1).max(1)))
    }

    /// Of the gear in use, and its largest speed.
    fn gear(&self, is_freight: bool) -> (f64, f64) {
        match &self.freight_gear {
            Some(gear) if is_freight => (
                gear.starting_effort_newtons,
                gear.maximum_kilometres_per_hour,
            ),
            _ => (
                self.starting_effort_newtons,
                self.passenger_maximum_kilometres_per_hour,
            ),
        }
    }

    /// The back voltage of a motor per metre per second, with the full field.
    fn speed_constant(&self, gear_effort_newtons: f64) -> f64 {
        let full_effort_up_to = self.full_effort_up_to_kilometres_per_hour / 3.6
            * (self.starting_effort_newtons / gear_effort_newtons);
        (1.0 - MOTOR_RESISTANCE) / full_effort_up_to
    }

    fn field_share(&self, field_notch: u32) -> f64 {
        if self.field_notches == 0 {
            1.0
        } else {
            1.0 - (1.0 - self.weakest_field) * f64::from(field_notch)
                / f64::from(self.field_notches)
        }
    }
}

/// The motor law. `line_share` is the line voltage over the nominal one.
fn motor_current(
    voltage_share: f64,
    line_share: f64,
    total_resistance: f64,
    speed_constant: f64,
    field_share: f64,
    wheel_speed: f64,
) -> f64 {
    (voltage_share * line_share / (total_resistance + speed_constant * field_share * wheel_speed))
        .min(HIGHEST_CURRENT)
}

/// One notch towards the asked one. Going down is always allowed.
fn next_notch(notch: u32, asked: u32, may_go_up: bool) -> u32 {
    if asked < notch {
        notch - 1
    } else if asked > notch && may_go_up {
        notch + 1
    } else {
        notch
    }
}

impl Equipment for ResistorTraction {
    fn step(
        &mut self,
        input: &EquipmentInput,
        status: &mut VehicleStatus,
        output: &mut StepOutput,
    ) {
        let settings = &self.settings;
        let memory = &mut self.memory;
        let controls = input.controls;
        let step_seconds = input.step_seconds;
        let speed = input.speed.abs();
        let wheels = input.wheels[MOTOR_AXLES];
        let wheel_speed = speed + wheels.slip_speed;
        let (gear_effort, gear_top_speed) = settings.gear(controls.positions.is_on(Control::Gear));
        let speed_constant = settings.speed_constant(gear_effort);
        let line_share = status.line_voltage_volts / NOMINAL_LINE_VOLTS;
        let is_supplied = status.line_voltage_volts > 0.0 && controls.line_breaker_closed;
        let is_too_fast = speed * 3.6 > GEAR_SPEED_MARGIN * gear_top_speed;
        let braking = status.brake_demand.max(-controls.power).clamp(0.0, 1.0);

        // The coupling can only be chosen with the camshaft at rest.
        if memory.traction_notch == 0 {
            memory.is_series_start =
                settings.has_series_start && controls.positions.is_on(Control::SeriesStart);
        }
        let is_series_start = memory.is_series_start;
        let count = settings.notch_count(is_series_start);
        let current_at = |notch: u32, field_share: f64| {
            motor_current(
                settings.voltage_share(notch, is_series_start),
                line_share,
                settings.total_resistance(notch, is_series_start),
                speed_constant,
                field_share,
                wheel_speed,
            )
        };

        // Camshaft.
        let can_pull = is_supplied
            && controls.direction != 0.0
            && controls.brake != Brake::Emergency
            && !memory.is_too_hot
            && !is_too_fast;
        if wheels.slip_speed > NOTCHING_SLIP
            || (wheels.slip_speed > 0.0 && memory.slip_wait_seconds > 0.0)
        {
            memory.slip_wait_seconds = SLIP_WAIT_SECONDS;
        } else {
            memory.slip_wait_seconds = (memory.slip_wait_seconds - step_seconds).max(0.0);
        }
        memory.traction_seconds += step_seconds;
        if !can_pull || controls.power <= 0.0 || braking > 0.0 {
            // It runs back one notch per step: under a second from the last one.
            memory.traction_notch = memory.traction_notch.saturating_sub(1);
        } else if memory.traction_seconds >= settings.notch_seconds {
            let asked = if memory.brake_notch > 0 {
                0
            } else {
                (controls.power.min(1.0) * f64::from(count)).round() as u32
            };
            let may_go_up = memory.traction_notch < count
                && memory.slip_wait_seconds == 0.0
                && current_at(memory.traction_notch + 1, 1.0) <= HIGHEST_NOTCHING_CURRENT;
            let notch = next_notch(memory.traction_notch, asked, may_go_up);
            if notch != memory.traction_notch {
                memory.traction_notch = notch;
                memory.traction_seconds = 0.0;
            }
        }
        let notch = memory.traction_notch;
        let is_pulling = notch > 0 && can_pull && braking <= 0.0;

        // Field weakening, only without resistor.
        memory.field_seconds += step_seconds;
        if !settings.is_full_notch(notch) || !is_pulling {
            memory.field_notch = 0;
        } else if !controls.is_easy {
            memory.field_notch = (controls.positions[Control::FieldWeakening].round() as u32)
                .min(settings.field_notches);
        } else if memory.field_seconds >= settings.notch_seconds {
            let current = current_at(notch, settings.field_share(memory.field_notch));
            let is_asking_all = notch == count && controls.power >= 1.0;
            let asked = if !is_asking_all || current > EASY_STRENGTHENING_CURRENT {
                memory.field_notch.saturating_sub(1)
            } else if current < EASY_WEAKENING_CURRENT {
                (memory.field_notch + 1).min(settings.field_notches)
            } else {
                memory.field_notch
            };
            if asked != memory.field_notch {
                memory.field_notch = asked;
                memory.field_seconds = 0.0;
            }
        }
        let field_share = settings.field_share(memory.field_notch);
        let current = if is_pulling {
            current_at(notch, field_share)
        } else {
            0.0
        };
        let asked_effort = gear_effort * field_share * current * current;

        // Heat of the resistors.
        let are_resistors_in = notch > 0 && !settings.is_full_notch(notch);
        if are_resistors_in && current > 0.0 {
            let resistance = settings.total_resistance(notch, is_series_start) - MOTOR_RESISTANCE;
            let first_resistance = settings.total_resistance(1, is_series_start) - MOTOR_RESISTANCE;
            memory.heat +=
                current * current * resistance / first_resistance / settings.resistor_heat_seconds
                    * step_seconds;
        } else {
            memory.heat -= step_seconds / HEAT_FALL_SECONDS;
        }
        memory.heat = memory.heat.clamp(0.0, 1.0);
        if memory.heat >= 1.0 {
            memory.is_too_hot = true;
        } else if memory.heat < COOL_ENOUGH_HEAT {
            memory.is_too_hot = false;
        }

        // Electric brake, which needs no overhead line.
        let mut brake_effort = 0.0;
        let mut brake_count = 0;
        status.electric_brake_share = 0.0;
        status.brake_current_amperes = None;
        status.electric_brake_effort_share = 0.0;
        if let Some(brake) = &settings.brake {
            brake_count = brake.notches;
            let asked = (braking * f64::from(brake.notches)).round() as u32;
            memory.brake_seconds += step_seconds;
            if memory.brake_seconds >= settings.notch_seconds / 2.0 {
                let next = next_notch(memory.brake_notch, asked, true);
                if next != memory.brake_notch {
                    memory.brake_notch = next;
                    memory.brake_seconds = 0.0;
                }
            }
            let notch_share = f64::from(memory.brake_notch) / f64::from(brake.notches);
            let available_share = brake.electric.available_share(speed);
            brake_effort = notch_share
                * available_share
                * brake
                    .electric
                    .effort_newtons
                    .min(brake.electric.maximum_power_watts / speed);
            // Air makes up for the notches that are not there yet.
            status.electric_brake_share = if braking > 0.0 {
                available_share * (notch_share / braking).min(1.0)
            } else {
                available_share
            };
        }

        // While the wheels slip, only what the rails passed on counts.
        let (driving, braked) = if wheels.slip_speed == 0.0 {
            (asked_effort, brake_effort)
        } else {
            (
                wheels.driving_newtons.abs().min(asked_effort),
                wheels.braking_newtons.min(brake_effort),
            )
        };
        status.traction_effort_newtons = driving;
        status.electric_brake_effort_newtons = braked;
        status.traction_share = (driving / gear_effort).min(1.0);
        if let Some(brake) = &settings.brake {
            status.electric_brake_effort_share = braked / brake.electric.effort_newtons;
            status.brake_current_amperes =
                Some(brake.maximum_amperes * brake_effort / brake.electric.effort_newtons);
        }

        let motor_amperes = current * settings.maximum_motor_amperes;
        status.traction_current_amperes = Some([
            motor_amperes,
            motor_amperes * (1.0 - wheels.slip_speed / 3.0).clamp(0.0, 1.0),
        ]);
        let is_in_parallel = notch > settings.notches.0;
        status.line_current_amperes = if is_supplied {
            // Twice fewer motors in a row are twice more branches on the line.
            let branches = f64::from(settings.motors_in_parallel)
                * settings.voltage_share(notch, is_series_start)
                / FIRST_COUPLING_VOLTAGE_SHARE;
            motor_amperes * branches + settings.auxiliary_power_watts / status.line_voltage_volts
        } else {
            0.0
        };
        status.is_field_weakened = (settings.field_notches > 0).then_some(memory.field_notch > 0);
        status.notches = Some(NotchState {
            traction: notch,
            traction_count: count,
            brake: memory.brake_notch,
            brake_count,
            first_coupling_count: settings.notches.0,
            field: memory.field_notch,
            field_count: settings.field_notches,
            are_resistors_in,
            is_in_series: notch > 0 && !is_in_parallel,
            is_in_parallel,
            resistor_heat: memory.heat,
            are_resistors_too_hot: memory.is_too_hot,
            is_too_fast_for_gear: is_too_fast,
        });

        output.wheels[MOTOR_AXLES].driving_newtons += controls.direction * asked_effort;
        output.wheels[MOTOR_AXLES].braking_newtons += brake_effort;
    }

    fn start(&mut self, _is_ready: bool, status: &mut VehicleStatus) {
        status.notches = Some(NotchState {
            traction_count: self.settings.notch_count(false),
            first_coupling_count: self.settings.notches.0,
            field_count: self.settings.field_notches,
            brake_count: self
                .settings
                .brake
                .as_ref()
                .map_or(0, |brake| brake.notches),
            ..NotchState::default()
        });
    }

    fn state(&self) -> EquipmentState {
        EquipmentState::ResistorTraction(self.memory)
    }

    fn set_state(&mut self, state: EquipmentState) {
        if let EquipmentState::ResistorTraction(memory) = state {
            self.memory = memory;
        }
    }
}

#[cfg(test)]
mod tests {
    use railer_train::{VehicleDeclaration, WheelGroup, WheelState};

    use super::super::Controls;
    use super::*;

    const STEP_SECONDS: f64 = 0.01;

    fn traction() -> ResistorTraction {
        ResistorTraction {
            settings: ResistorTractionSettings {
                starting_effort_newtons: 130_000.0,
                full_effort_up_to_kilometres_per_hour: 140.0,
                notches: (28, 20),
                notch_seconds: 0.4,
                field_notches: 8,
                weakest_field: 0.4,
                has_series_start: true,
                freight_gear: None,
                passenger_maximum_kilometres_per_hour: 200.0,
                maximum_motor_amperes: 1000.0,
                motors_in_parallel: 2,
                auxiliary_power_watts: 60_000.0,
                resistor_heat_seconds: 60.0,
                brake: None,
            },
            memory: ResistorTractionMemory::default(),
        }
    }

    fn step(traction: &mut ResistorTraction, speed: f64) -> VehicleStatus {
        let declaration = VehicleDeclaration {
            wheel_groups: vec![WheelGroup { mass_share: 0.5 }; 2],
            ..VehicleDeclaration::default()
        };
        let mut output = StepOutput::new(&declaration);
        let mut status = VehicleStatus {
            line_voltage_volts: 1500.0,
            ..VehicleStatus::default()
        };
        let input = EquipmentInput {
            controls: Controls {
                power: 1.0,
                direction: 1.0,
                line_breaker_closed: true,
                is_leading: true,
                ..Controls::default()
            },
            speed,
            step_seconds: STEP_SECONDS,
            line_voltage_volts: 1500.0,
            wheels: &[WheelState::default(); 2],
            brake_pipe_bar: 5.0,
            moving_door_sides: 0,
            train_length: 20.0,
            reads_signals: false,
        };
        traction.step(&input, &mut status, &mut output);
        status
    }

    #[test]
    fn full_lever_reaches_the_last_notch_and_a_save_goes_on_the_same() {
        let mut first = traction();
        let mut speed = 0.0;
        let mut last_notch = 0;
        for _ in 0..40_000 {
            let status = step(&mut first, speed);
            let current = status.traction_current_amperes.map_or(0.0, |both| both[0]);
            assert!(current <= 1000.0 * HIGHEST_CURRENT);
            speed += status.traction_effort_newtons / 400_000.0 * STEP_SECONDS;
            last_notch = status.notches.map_or(0, |notches| notches.traction);
            if last_notch == 48 {
                break;
            }
        }
        assert_eq!(last_notch, 48);

        let mut second = traction();
        second.set_state(first.state());
        for _ in 0..100 {
            let effort = step(&mut first, speed).traction_effort_newtons;
            assert_eq!(effort, step(&mut second, speed).traction_effort_newtons);
        }
    }

    #[test]
    fn a_train_held_still_on_a_resistor_notch_is_cut_by_the_heat() {
        let mut traction = traction();
        let is_cut = (0..60_000).any(|_| {
            step(&mut traction, 0.0)
                .notches
                .is_some_and(|notches| notches.are_resistors_too_hot)
        });
        assert!(is_cut);
    }
}
