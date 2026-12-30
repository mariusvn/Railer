//! A vehicle made of simple pieces of equipment. One file per kind, holding its settings and what it
//! does.
//!
//! Pieces of equipment never call one another: they share the status of their vehicle, and run in
//! the order of the vehicle file.

pub mod air_brake;
pub mod brake_valve;
pub mod compressor;
pub mod doors;
pub mod electric_traction;
pub mod pantograph;
mod rules;
pub mod signal_repetition;
pub mod slip_protection;
pub mod speed_control;
pub mod track_brake;
mod values;

use anyhow::Context;
use railer_train::names::pipes::{BRAKE_PIPE, FULL_SERVICE_PIPE_BAR, RELEASED_PIPE_BAR};
use railer_train::names::reasons;
use railer_train::{
    CONTRACT_VERSION, CreatedVehicle, DrivenBy, Handling, PipeDeclaration, PipeFlow, SafetyStop,
    ServiceBrake, Start, StartState, StepInput, StepOutput, TracksideMessage, Value,
    VehicleDeclaration, VehicleSimulation, WheelGroup, WheelState,
};
use serde::{Deserialize, Serialize};

use crate::checks::{approach, from_saved_bytes, to_saved_bytes};
use doors::{Doors, DoorsMemory};
use signal_repetition::{SignalRepetitionMemory, SignalRepetitionState};
use speed_control::{SpeedControlMemory, SpeedControlState};

pub use doors::DoorSettings;

const MOTOR_AXLES: usize = 0;
const TRAILER_AXLES: usize = 1;

// Estimated.
const PANTOGRAPH_RISE_SECONDS: f64 = 6.0;
const PANTOGRAPH_LOWERING_SECONDS: f64 = 4.0;
/// A DN 32 pipe holds about this much per metre of vehicle.
const PIPE_LITRES_PER_METRE: f64 = 0.8;

trait Equipment: Send {
    /// Runs once per simulation step.
    fn step(&mut self, input: &EquipmentInput, status: &mut VehicleStatus, output: &mut StepOutput);

    /// Only called on the leading vehicle, between two steps.
    fn receive(&mut self, _message: &TracksideMessage) {}

    /// What it already shows before the first step.
    fn start(&self, _status: &mut VehicleStatus) {}

    /// All that changes from step to step, for a saved game.
    fn state(&self) -> EquipmentState;

    /// Only given the kind that `state` returns.
    fn set_state(&mut self, state: EquipmentState);
}

#[derive(Deserialize, Serialize)]
enum EquipmentState {
    Pantograph,
    ElectricTraction {
        effort_newtons: f64,
        effort_share: f64,
    },
    AirBrake {
        motor_bar: f64,
        trailer_bar: f64,
        motor_effort_share: f64,
        trailer_effort_share: f64,
    },
    TrackBrake {
        force_newtons: f64,
    },
    Compressor {
        reservoir_bar: f64,
        is_running: bool,
        previous_cylinder_bar: f64,
        previous_brake_pipe_bar: Option<f64>,
    },
    SignalRepetition(SignalRepetitionMemory),
    SpeedControl(SpeedControlMemory),
}

#[derive(Deserialize, Serialize)]
struct SavedVehicle {
    equipment: Vec<EquipmentState>,
    status: VehicleStatus,
    doors: Option<DoorsMemory>,
    is_starting_up: bool,
    positions: [f64; rules::CONTROL_COUNT],
    pantograph_height: f64,
    equalising_reservoir_bar: f64,
    shows_equalising_reservoir: bool,
    brake_pipe_bar: f64,
    wheel_slip: f64,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Brake {
    #[default]
    Release,
    Hold,
    Apply,
    Emergency,
}

/// The positions of the controls, as the equipment reads them.
#[derive(Clone, Copy, Debug, Default)]
struct Controls {
    /// From -1, full electric brake, to 1, full traction.
    power: f64,
    brake: Brake,
    /// 1 along the path, -1 the other way, 0 in neutral.
    direction: f64,
    pantograph_raised: bool,
    line_breaker_closed: bool,
    acknowledge: bool,
    pass_closed_signal: bool,
    is_safety_isolated: bool,
}

struct EquipmentInput<'a> {
    controls: Controls,
    /// Metres per second, positive along the path.
    speed: f64,
    step_seconds: f64,
    /// Of the overhead line above the vehicle.
    line_voltage_volts: f64,
    /// Per group of axles, during the previous step.
    wheels: &'a [WheelState],
    brake_pipe_bar: f64,
    /// Whose doors are opening or closing, from 0 to 2.
    moving_door_sides: u8,
    /// Metres.
    train_length: f64,
    /// True in the leading vehicle, unless its safety systems are isolated.
    reads_signals: bool,
}

/// Shared by the equipment of one vehicle, and published at the end of the step.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
struct VehicleStatus {
    line_voltage_volts: f64,
    line_current_amperes: f64,
    traction_effort_newtons: f64,
    electric_brake_effort_newtons: f64,
    /// Of the starting effort, from 0 to 1.
    traction_share: f64,
    /// Of the full electric brake, from 0 to 1.
    electric_brake_effort_share: f64,
    motor_cylinder_bar: f64,
    trailer_cylinder_bar: f64,
    /// Braking asked for through the brake pipe, from 0 to 1.
    brake_demand: f64,
    /// Part of the braking of the motor bogies done electrically, from 0 to 1. Air does the rest.
    electric_brake_share: f64,
    /// Missing on a vehicle without a compressor.
    main_reservoir_bar: Option<f64>,
    is_compressor_running: bool,
    /// Missing on a vehicle without this equipment, or that does not lead the train.
    signal_repetition: Option<SignalRepetitionState>,
    /// Missing on a vehicle without the signal repetition.
    acknowledge_limit_seconds: Option<f64>,
    speed_control: Option<SpeedControlState>,
}

impl VehicleStatus {
    fn safety_stop(&self) -> Option<SafetyStop> {
        let speed_control_cause = self.speed_control.and_then(|state| state.emergency_cause);
        if speed_control_cause == Some(SafetyStop::ClosedSignalPassed) {
            speed_control_cause
        } else if self
            .signal_repetition
            .is_some_and(|state| state.is_emergency_braking)
        {
            Some(SafetyStop::NotAcknowledged)
        } else {
            speed_control_cause
        }
    }
}

macro_rules! equipment_kinds {
    ($($kind:ident($settings:ty)),+ $(,)?) => {
        /// An entry of the `equipment` list of a vehicle file.
        #[derive(Clone, Debug, Deserialize)]
        pub enum EquipmentSettings {
            $($kind($settings),)+
        }

        impl EquipmentSettings {
            pub fn validate(&self) -> anyhow::Result<()> {
                match self {
                    $(Self::$kind(settings) => settings.validate().context(stringify!($kind)),)+
                }
            }

            fn build(&self) -> Box<dyn Equipment> {
                match self {
                    $(Self::$kind(settings) => settings.build(),)+
                }
            }
        }
    };
}

// To add a kind, declare its file above and add its line here.
equipment_kinds! {
    Pantograph(pantograph::PantographSettings),
    ElectricTraction(electric_traction::ElectricTractionSettings),
    AirBrake(air_brake::AirBrakeSettings),
    TrackBrake(track_brake::TrackBrakeSettings),
    Compressor(compressor::CompressorSettings),
    SignalRepetition(signal_repetition::SignalRepetitionSettings),
    SpeedControl(speed_control::SpeedControlSettings),
}

pub struct SimpleVehicleSettings<'a> {
    pub length: f64,
    pub motor_axle_mass_share: f64,
    pub doors: Option<DoorSettings>,
    pub equipment: &'a [EquipmentSettings],
}

struct SimpleVehicle {
    length: f64,
    equipment: Vec<Box<dyn Equipment>>,
    status: VehicleStatus,
    doors: Option<Doors>,
    has_pantograph: bool,
    has_traction: bool,
    has_air_brake: bool,
    is_easy: bool,
    /// The easy start of a cold train is under way.
    is_starting_up: bool,
    /// At the previous step, after the rules.
    positions: [f64; rules::CONTROL_COUNT],
    /// From 0, lowered, to 1.
    pantograph_height: f64,
    equalising_reservoir_bar: f64,
    shows_equalising_reservoir: bool,
    brake_pipe_bar: f64,
    wheel_slip: f64,
}

pub fn create(settings: &SimpleVehicleSettings, start: &Start) -> CreatedVehicle {
    let controls = rules::declare_controls(start, settings.doors.is_some());
    let mut positions = [0.0; rules::CONTROL_COUNT];
    for (position, control) in positions.iter_mut().zip(&controls) {
        *position = control.start_position;
    }
    let pipe_bar = if start.is_service_brake_applied {
        FULL_SERVICE_PIPE_BAR
    } else {
        RELEASED_PIPE_BAR
    };

    let mut has_pantograph = false;
    let mut has_traction = false;
    let mut has_air_brake = false;
    let mut service_brake_force = 0.0;
    let mut longest_fill_seconds: f64 = 6.0;
    for equipment in settings.equipment {
        match equipment {
            EquipmentSettings::Pantograph(_) => has_pantograph = true,
            EquipmentSettings::ElectricTraction(_) => has_traction = true,
            EquipmentSettings::AirBrake(brake) => {
                has_air_brake = true;
                service_brake_force +=
                    brake.motor_axle_force_newtons + brake.trailer_axle_force_newtons;
                longest_fill_seconds = longest_fill_seconds.max(brake.fill_seconds);
            }
            _ => {}
        }
    }

    let mut status = VehicleStatus::default();
    let is_ai_driven = start.driven_by == DrivenBy::Ai;
    let equipment: Vec<Box<dyn Equipment>> = settings
        .equipment
        .iter()
        .filter(|settings| {
            !(is_ai_driven
                && matches!(
                    settings,
                    EquipmentSettings::SignalRepetition(_) | EquipmentSettings::SpeedControl(_)
                ))
        })
        .map(EquipmentSettings::build)
        .collect();
    for piece in &equipment {
        piece.start(&mut status);
    }
    let vehicle = SimpleVehicle {
        length: settings.length,
        equipment,
        status,
        doors: settings.doors.map(Doors::new),
        has_pantograph,
        has_traction,
        has_air_brake,
        is_easy: start.handling == Handling::Easy,
        is_starting_up: start.is_leading
            && start.handling == Handling::Easy
            && start.state == StartState::Cold
            && has_pantograph
            && has_traction,
        positions,
        pantograph_height: positions[rules::PANTOGRAPH],
        equalising_reservoir_bar: pipe_bar,
        shows_equalising_reservoir: true,
        brake_pipe_bar: pipe_bar,
        wheel_slip: 0.0,
    };

    let line_names = if has_traction || settings.doors.is_some() {
        rules::declare_lines()
    } else {
        Vec::new()
    };
    let mut initial_lines = vec![0.0; line_names.len()];
    if start.is_leading {
        rules::publish_orders(&vehicle.positions, &mut initial_lines);
    }
    let declaration = VehicleDeclaration {
        contract_version: CONTRACT_VERSION,
        controls,
        values: values::declare(),
        wheel_groups: vec![
            WheelGroup {
                mass_share: settings.motor_axle_mass_share,
            },
            WheelGroup {
                mass_share: 1.0 - settings.motor_axle_mass_share,
            },
        ],
        pipes: vec![PipeDeclaration {
            name: BRAKE_PIPE.to_owned(),
            volume_litres: settings.length * PIPE_LITRES_PER_METRE,
        }],
        train_lines: line_names,
        reasons: rules::REASONS.map(str::to_owned).to_vec(),
        is_powered: has_traction,
        service_brake: if has_air_brake {
            ServiceBrake {
                force_newtons: service_brake_force,
                delay_seconds: longest_fill_seconds / 2.0,
            }
        } else {
            ServiceBrake::default()
        },
        ..VehicleDeclaration::default()
    };
    let mut initial_values = vec![Value::Missing; declaration.values.len()];
    values::publish(&vehicle, &mut initial_values);
    CreatedVehicle {
        declaration,
        values: initial_values,
        train_lines: initial_lines,
        simulation: Box::new(vehicle),
    }
}

impl VehicleSimulation for SimpleVehicle {
    fn step(&mut self, input: &StepInput, output: &mut StepOutput) {
        let step_seconds = input.step_seconds;
        let mut positions = [0.0; rules::CONTROL_COUNT];
        for (position, &given) in positions.iter_mut().zip(input.controls) {
            *position = given;
        }
        if !input.is_leading && !input.train_lines.is_empty() {
            let declared_controls = input.controls.len();
            rules::follow(&mut positions, input.train_lines, declared_controls, output);
        } else {
            rules::apply(
                &self.positions,
                &mut positions,
                input.speed,
                self.is_easy,
                output,
            );
        }
        if self.is_starting_up {
            self.is_starting_up = rules::start_up(
                &self.positions,
                &mut positions,
                self.pantograph_height,
                output,
            );
        }
        self.positions = positions;
        let mut controls = rules::read_controls(&positions);

        let mut moving_door_sides = 0;
        let mut are_doors_closed = true;
        if let Some(doors) = &mut self.doors {
            doors.ask(rules::asked_open_doors(&positions));
            doors.step(step_seconds);
            moving_door_sides = doors.moving_sides();
            are_doors_closed = doors.are_closed();
        }
        let (target_height, travel_seconds) = if controls.pantograph_raised {
            (1.0, PANTOGRAPH_RISE_SECONDS)
        } else {
            (0.0, PANTOGRAPH_LOWERING_SECONDS)
        };
        self.pantograph_height = approach(
            self.pantograph_height,
            target_height,
            step_seconds / travel_seconds,
        );

        let is_line_on = |line: usize| input.train_lines.get(line).is_some_and(|&on| on != 0.0);
        let are_own_doors_closed = are_doors_closed;
        let are_doors_closed = are_own_doors_closed && !is_line_on(rules::DOORS_OPEN_LINE);
        if is_line_on(rules::EMERGENCY_LINE) {
            controls.brake = Brake::Emergency;
        }
        let asked_brake = controls.brake;
        if self.status.safety_stop().is_some() {
            controls.brake = Brake::Emergency;
        }
        if !are_doors_closed {
            controls.power = controls.power.min(0.0);
        }

        self.brake_pipe_bar = input
            .pipes_bar
            .first()
            .copied()
            .unwrap_or(RELEASED_PIPE_BAR);
        self.wheel_slip = input
            .wheels
            .iter()
            .fold(0.0, |slip, wheels| wheels.slip_speed.max(slip));
        let equipment_input = EquipmentInput {
            controls,
            speed: input.speed,
            step_seconds,
            line_voltage_volts: input.line_voltage_volts,
            wheels: input.wheels,
            brake_pipe_bar: self.brake_pipe_bar,
            moving_door_sides,
            train_length: input.train_length,
            reads_signals: input.is_leading && !controls.is_safety_isolated,
        };
        for equipment in &mut self.equipment {
            equipment.step(&equipment_input, &mut self.status, output);
        }

        output.safety_stop = self.status.safety_stop();
        let brake = if output.safety_stop.is_some() {
            Brake::Emergency
        } else {
            asked_brake
        };
        self.shows_equalising_reservoir = input.is_leading;
        if input.is_leading {
            self.equalising_reservoir_bar =
                brake_valve::next_reservoir_bar(self.equalising_reservoir_bar, brake, step_seconds);
            if let Some(flow) = output.pipe_flows.first_mut() {
                *flow = PipeFlow {
                    source_bar: self.equalising_reservoir_bar,
                    rate_per_second: brake_valve::PRESSURE_WAVE_SPEED / self.length,
                };
            }
        }

        if !output.train_lines.is_empty() {
            output.train_lines.fill(0.0);
            if input.is_leading {
                rules::publish_orders(&self.positions, &mut output.train_lines);
                if let Some(line) = output.train_lines.get_mut(rules::EMERGENCY_LINE) {
                    *line = f64::from(brake == Brake::Emergency);
                }
            }
            if let Some(line) = output.train_lines.get_mut(rules::DOORS_OPEN_LINE) {
                *line = f64::from(!are_own_doors_closed);
            }
        }

        values::publish(self, &mut output.values);
        output.line_current_amperes = self.status.line_current_amperes;
        for (is_blocked, reason) in output.blocked_by.iter_mut().zip(rules::REASONS) {
            *is_blocked = self.has_traction
                && match reason {
                    reasons::DOORS_OPEN => !are_doors_closed,
                    reasons::BREAKER_OPEN => !controls.line_breaker_closed,
                    reasons::NO_LINE_VOLTAGE => self.status.line_voltage_volts <= 0.0,
                    reasons::EMERGENCY_BRAKING => brake == Brake::Emergency,
                    reasons::NEUTRAL => controls.direction == 0.0,
                    _ => false,
                };
        }
    }

    fn receive(&mut self, message: &TracksideMessage) {
        for equipment in &mut self.equipment {
            equipment.receive(message);
        }
    }

    fn save(&self) -> Option<Vec<u8>> {
        to_saved_bytes(&SavedVehicle {
            equipment: self.equipment.iter().map(|piece| piece.state()).collect(),
            status: self.status,
            doors: self.doors.as_ref().map(Doors::memory),
            is_starting_up: self.is_starting_up,
            positions: self.positions,
            pantograph_height: self.pantograph_height,
            equalising_reservoir_bar: self.equalising_reservoir_bar,
            shows_equalising_reservoir: self.shows_equalising_reservoir,
            brake_pipe_bar: self.brake_pipe_bar,
            wheel_slip: self.wheel_slip,
        })
    }

    fn restore(&mut self, state: &[u8]) -> Result<(), String> {
        let saved: SavedVehicle = from_saved_bytes(state)?;
        let is_same_equipment = saved.equipment.len() == self.equipment.len()
            && saved
                .equipment
                .iter()
                .zip(&self.equipment)
                .all(|(saved, piece)| {
                    std::mem::discriminant(saved) == std::mem::discriminant(&piece.state())
                });
        if !is_same_equipment || saved.doors.is_some() != self.doors.is_some() {
            return Err("the equipment of the vehicle has changed since the save".to_owned());
        }
        for (piece, saved) in self.equipment.iter_mut().zip(saved.equipment) {
            piece.set_state(saved);
        }
        if let (Some(doors), Some(memory)) = (&mut self.doors, saved.doors) {
            doors.restore_memory(memory);
        }
        self.status = saved.status;
        self.is_starting_up = saved.is_starting_up;
        self.positions = saved.positions;
        self.pantograph_height = saved.pantograph_height;
        self.equalising_reservoir_bar = saved.equalising_reservoir_bar;
        self.shows_equalising_reservoir = saved.shows_equalising_reservoir;
        self.brake_pipe_bar = saved.brake_pipe_bar;
        self.wheel_slip = saved.wheel_slip;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use railer_train::DrivenBy;
    use railer_train::names::controls;

    use super::*;

    #[test]
    fn easy_handling_starts_a_cold_train() {
        let equipment = [
            EquipmentSettings::Pantograph(pantograph::PantographSettings {
                line_voltage_volts: None,
            }),
            EquipmentSettings::ElectricTraction(electric_traction::ElectricTractionSettings {
                starting_effort_newtons: 100_000.0,
                maximum_power_watts: 1e6,
                effort_rise_seconds: 2.0,
                efficiency: 0.85,
                auxiliary_power_watts: 0.0,
                electric_brake: None,
            }),
        ];
        let settings = SimpleVehicleSettings {
            length: 20.0,
            motor_axle_mass_share: 0.5,
            doors: None,
            equipment: &equipment,
        };
        let start = Start {
            driven_by: DrivenBy::Player,
            state: StartState::Cold,
            speed: 0.0,
            is_service_brake_applied: false,
            is_leading: true,
            handling: Handling::Easy,
        };
        let mut created = create(&settings, &start);
        let declared = &created.declaration.controls;
        let mut positions: Vec<f64> = declared
            .iter()
            .map(|control| control.start_position)
            .collect();
        let position_of = |name: &str, positions: &[f64]| {
            let index = declared.iter().position(|control| control.name == name);
            positions[index.unwrap()]
        };
        let mut output = StepOutput::new(&created.declaration);
        let lines = vec![0.0; output.train_lines.len()];
        let mut steps_shown = Vec::new();
        for _ in 0..1_000 {
            output.clear_for_step();
            let input = StepInput {
                step_seconds: 0.01,
                speed: 0.0,
                line_voltage_volts: 1500.0,
                is_leading: true,
                train_length: 20.0,
                controls: &positions,
                wheels: &[WheelState::default(); 2],
                pipes_bar: &[RELEASED_PIPE_BAR],
                train_lines: &lines,
            };
            created.simulation.step(&input, &mut output);
            for &(control, position) in &output.moved_controls {
                positions[control] = position;
            }
            steps_shown.extend(output.activity.map(|activity| activity.step));
            steps_shown.dedup();
        }
        assert_eq!(steps_shown, [1, 2, 3]);
        assert_eq!(output.activity, None);
        for (name, position) in [
            (controls::PANTOGRAPH, 1.0),
            (controls::LINE_BREAKER, 1.0),
            (controls::HEADLIGHTS, 1.0),
            (controls::DIRECTION, 1.0),
            (controls::POWER, 0.0),
            (controls::AIR_BRAKE, 0.0),
        ] {
            assert_eq!(position_of(name, &positions), position, "{name}");
        }
    }
}
