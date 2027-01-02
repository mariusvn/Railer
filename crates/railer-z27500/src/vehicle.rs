//! The train and the order of one step.

use railer_train::names::pipes::{BRAKE_PIPE, FULL_SERVICE_PIPE_BAR, RELEASED_PIPE_BAR};
use railer_train::{
    CONTRACT_VERSION, CabLamp, CreatedVehicle, Handling, PipeDeclaration, PipeFlow, ServiceBrake,
    Start, StartState, StepInput, StepOutput, TracksideMessage, Value, VehicleDeclaration,
    VehicleSimulation, WheelGroup,
};
use railer_train_parts::checks::{from_saved_bytes, to_saved_bytes};
use railer_train_parts::parts::AirTank;
use railer_train_parts::simple::air_brake::AirBrakeSettings;
use railer_train_parts::simple::compressor::CompressorSettings;
use railer_train_parts::simple::doors::DoorsMemory;
use railer_train_parts::simple::electric_traction::ElectricTractionSettings;
use railer_train_parts::simple::set_speed::{SpeedRegulator, WantedSpeed};
use railer_train_parts::simple::signal_repetition::{
    SignalRepetitionSettings, SignalRepetitionState,
};
use railer_train_parts::simple::speed_control::{SpeedControlSettings, SpeedControlState};
use railer_train_parts::simple::track_brake::TrackBrakeSettings;
use railer_train_parts::simple::{EquipmentSettings, SimpleVehicleSettings};
use serde::{Deserialize, Serialize};

use crate::air::{Air, AirMemory};
use crate::battery::Battery;
use crate::brake_panel::{BOGIE_COUNT, BrakePanels};
use crate::controls::{self, Control, Positions, Reason, Requests};
use crate::doors::PassengerDoors;
use crate::high_voltage::HighVoltage;
use crate::safety::{Safety, SafetyMemory};
use crate::sanding::{self, Sanding};
use crate::track_brake::TrackBrakes;
use crate::traction::Traction;
use crate::values;

/// A DN 32 pipe holds about this much per metre of vehicle.
const BRAKE_PIPE_LITRES_PER_METRE: f64 = 0.8;
/// Estimated.
const MAIN_PIPE_LITRES_PER_METRE: f64 = 1.0;
const MAIN_PIPE: &str = "main_reservoir_pipe";
/// Left overnight, part of the air has leaked away. Estimated.
const COLD_AIR_BAR: f64 = 3.0;
/// The highest rate a flow may have: the section of the game reaches the local result in one step.
const PIPE_FLOW_RATE: f64 = 1000.0;
const HIGHEST_SOURCE_BAR: f64 = 20.0;

/// What the systems tell one another, and what is published.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub(crate) struct Links {
    /// The prepared 72 V: the battery contactors are closed.
    pub is_prepared: bool,
    pub battery_volts: f64,
    /// On the roof: the line only arrives when the pantograph touches the wire.
    pub line_voltage_volts: f64,
    /// From 0, lowered, to 1.
    pub pantograph_height: f64,
    pub is_line_breaker_closed: bool,
    pub bus_voltage_volts: f64,
    pub is_converter_running: bool,
    pub line_current_amperes: f64,
    pub main_reservoir_bar: f64,
    pub main_pipe_bar: f64,
    pub brake_pipe_bar: f64,
    /// Missing on a vehicle that does not lead the train.
    pub equalising_reservoir_bar: Option<f64>,
    pub pantograph_tank_bar: f64,
    pub is_compressor_running: bool,
    pub is_auxiliary_compressor_running: bool,
    pub is_parking_brake_applied: bool,
    /// By the causes of this vehicle, which the leading one sends along the train.
    pub is_emergency_ordered: bool,
    pub is_emergency_loop_closed: bool,
    pub is_traction_allowed: bool,
    pub is_door_loop_closed: bool,
    /// From 0 to 2.
    pub moving_door_sides: u8,
    /// Left, then right, from 0 to 1.
    pub door_openness: [f64; 2],
    /// From 0 to 1.
    pub brake_demand: f64,
    /// Per bogie, after the slide protection.
    pub cylinders_bar: [f64; BOGIE_COUNT],
    pub brake_tanks_bar: [f64; BOGIE_COUNT],
    pub is_brake_applied: bool,
    /// Of the braking of each motor bogie done electrically, from 0 to 1. Air does the rest.
    pub electric_brake_shares: [f64; 2],
    pub is_inverter_available: [bool; 2],
    pub traction_effort_newtons: f64,
    pub electric_brake_effort_newtons: f64,
    pub traction_share: f64,
    pub electric_brake_effort_share: f64,
    pub wheel_slip: f64,
    /// The loop is open, or the push button is pressed.
    pub is_emergency: bool,
    pub is_vigilance_stop: bool,
    pub vigilance_lamp: CabLamp,
    /// Missing without the equipment, its supply, or on a vehicle that does not lead.
    pub signal_repetition: Option<SignalRepetitionState>,
    pub acknowledge_limit_seconds: Option<f64>,
    pub speed_control: Option<SpeedControlState>,
    pub is_track_brake_down: bool,
    pub track_brake_tank_bar: f64,
    pub is_sanding: bool,
    /// In the box of the leading end.
    pub sand_litres: f64,
    /// Chosen by the driver, 0 for none. Missing without the equipment.
    pub set_speed_kilometres_per_hour: Option<f64>,
}

pub(crate) struct Z27500 {
    brake_pipe_volume_litres: f64,
    main_pipe_volume_litres: f64,
    is_easy: bool,
    /// The easy start of a cold train is under way.
    is_starting_up: bool,
    was_leading: bool,
    compressor_start_bar: f64,
    /// At the previous step, after the rules.
    positions: Positions,
    links: Links,
    battery: Battery,
    high_voltage: HighVoltage,
    air: Air,
    safety: Safety,
    brakes: BrakePanels,
    traction: Traction,
    has_set_speed: bool,
    speed_regulator: SpeedRegulator,
    sanding: Sanding,
    track_brakes: TrackBrakes,
    doors: PassengerDoors,
}

/// All that changes of `Z27500`, for a saved game.
#[derive(Deserialize, Serialize)]
struct SavedZ27500 {
    is_starting_up: bool,
    was_leading: bool,
    positions: Vec<f64>,
    links: Links,
    battery: Battery,
    high_voltage: HighVoltage,
    air: AirMemory,
    safety: SafetyMemory,
    brakes: [[f64; 3]; BOGIE_COUNT],
    traction: [[f64; 3]; 2],
    speed_regulator: SpeedRegulator,
    sanding: Sanding,
    track_brakes: (f64, bool, f64),
    doors: Option<DoorsMemory>,
}

struct Equipment<'a> {
    traction: &'a ElectricTractionSettings,
    brake: &'a AirBrakeSettings,
    compressor: &'a CompressorSettings,
    track_brake: Option<&'a TrackBrakeSettings>,
    signal_repetition: Option<&'a SignalRepetitionSettings>,
    speed_control: Option<&'a SpeedControlSettings>,
    has_set_speed: bool,
}

fn equipment_of<'a>(settings: &SimpleVehicleSettings<'a>) -> Option<Equipment<'a>> {
    let (mut traction, mut brake, mut compressor) = (None, None, None);
    let (mut track_brake, mut signal_repetition, mut speed_control) = (None, None, None);
    let mut has_set_speed = false;
    for equipment in settings.equipment {
        match equipment {
            EquipmentSettings::ElectricTraction(settings) => traction = Some(settings),
            EquipmentSettings::AirBrake(settings) => brake = Some(settings),
            EquipmentSettings::Compressor(settings) => compressor = Some(settings),
            EquipmentSettings::TrackBrake(settings) => track_brake = Some(settings),
            EquipmentSettings::SignalRepetition(settings) => signal_repetition = Some(settings),
            EquipmentSettings::SpeedControl(settings) => speed_control = Some(settings),
            EquipmentSettings::SetSpeed(_) => has_set_speed = true,
            _ => {}
        }
    }
    Some(Equipment {
        traction: traction?,
        brake: brake?,
        compressor: compressor?,
        track_brake,
        signal_repetition,
        speed_control,
        has_set_speed,
    })
}

/// Missing when the vehicle file lacks a piece of equipment the detailed train is built on.
pub(crate) fn create(settings: &SimpleVehicleSettings, start: &Start) -> Option<CreatedVehicle> {
    let equipment = equipment_of(settings)?;
    let is_ready = start.state == StartState::Ready;
    let air_bar = if is_ready {
        equipment.compressor.stop_bar
    } else {
        COLD_AIR_BAR
    };
    let brake_pipe_bar = if start.is_service_brake_applied {
        FULL_SERVICE_PIPE_BAR
    } else {
        RELEASED_PIPE_BAR
    };
    let brake_pipe_volume_litres = settings.length * BRAKE_PIPE_LITRES_PER_METRE;
    let main_pipe_volume_litres = settings.length * MAIN_PIPE_LITRES_PER_METRE;
    let positions = Positions::at_start(start);

    let mut links = Links {
        is_prepared: is_ready,
        is_line_breaker_closed: is_ready,
        is_converter_running: is_ready,
        pantograph_height: if is_ready { 1.0 } else { 0.0 },
        main_reservoir_bar: air_bar,
        main_pipe_bar: air_bar,
        brake_pipe_bar,
        equalising_reservoir_bar: start.is_leading.then_some(brake_pipe_bar),
        pantograph_tank_bar: air_bar,
        is_emergency_loop_closed: is_ready,
        is_traction_allowed: is_ready,
        is_door_loop_closed: is_ready,
        is_emergency: !is_ready,
        acknowledge_limit_seconds: equipment
            .signal_repetition
            .map(|settings| settings.acknowledge_seconds),
        track_brake_tank_bar: air_bar,
        sand_litres: sanding::BOX_LITRES,
        set_speed_kilometres_per_hour: equipment.has_set_speed.then_some(0.0),
        ..Links::default()
    };
    let battery = Battery::new(is_ready, &mut links);
    let brakes = BrakePanels::new(equipment.brake, air_bar, start, &mut links);
    let air = Air::new(
        equipment.compressor,
        settings.length,
        main_pipe_volume_litres,
        air_bar,
        brake_pipe_bar,
        &mut links,
    );
    let train = Z27500 {
        brake_pipe_volume_litres,
        main_pipe_volume_litres,
        is_easy: start.handling == Handling::Easy,
        is_starting_up: start.is_leading && start.handling == Handling::Easy && !is_ready,
        was_leading: start.is_leading,
        compressor_start_bar: equipment.compressor.start_bar,
        positions,
        links,
        battery,
        high_voltage: HighVoltage::new(is_ready),
        air,
        safety: Safety::new(
            is_ready,
            equipment.speed_control,
            equipment.signal_repetition,
        ),
        brakes,
        traction: Traction::new(equipment.traction),
        has_set_speed: equipment.has_set_speed,
        speed_regulator: SpeedRegulator::default(),
        sanding: Sanding::new(),
        track_brakes: TrackBrakes::new(equipment.track_brake, air_bar),
        doors: PassengerDoors::new(settings.doors),
    };

    let line_names = controls::declare_lines();
    let mut initial_lines = vec![0.0; line_names.len()];
    if start.is_leading {
        let power = train.positions.get(Control::Power);
        controls::publish_orders(&train.positions, power, &mut initial_lines);
        controls::publish_line(&mut initial_lines, controls::PREPARE_LINE, is_ready);
        controls::publish_line(&mut initial_lines, controls::EMERGENCY_LINE, !is_ready);
    }
    let brake = equipment.brake;
    let declaration = VehicleDeclaration {
        contract_version: CONTRACT_VERSION,
        controls: controls::declare(start),
        values: values::declare(),
        wheel_groups: vec![
            WheelGroup {
                mass_share: 1.0 / BOGIE_COUNT as f64,
            };
            BOGIE_COUNT
        ],
        pipes: vec![
            PipeDeclaration {
                name: BRAKE_PIPE.to_owned(),
                volume_litres: brake_pipe_volume_litres,
            },
            PipeDeclaration {
                name: MAIN_PIPE.to_owned(),
                volume_litres: main_pipe_volume_litres,
            },
        ],
        train_lines: line_names,
        reasons: Reason::texts(),
        is_powered: true,
        service_brake: ServiceBrake {
            force_newtons: brake.motor_axle_force_newtons + brake.trailer_axle_force_newtons,
            delay_seconds: brake.fill_seconds.max(6.0) / 2.0,
        },
        ..VehicleDeclaration::default()
    };
    let mut initial_values = vec![Value::Missing; declaration.values.len()];
    values::publish(&train.links, &train.positions, &mut initial_values);
    Some(CreatedVehicle {
        declaration,
        values: initial_values,
        train_lines: initial_lines,
        simulation: Box::new(train),
    })
}

impl VehicleSimulation for Z27500 {
    fn step(&mut self, input: &StepInput, output: &mut StepOutput) {
        let step_seconds = input.step_seconds;
        let is_line_on = |line: usize| input.train_lines.get(line).is_some_and(|&on| on != 0.0);

        let mut positions = Positions::read(input.controls);
        if !input.is_leading && !input.train_lines.is_empty() {
            controls::follow(&mut positions, input.train_lines, output);
        } else {
            controls::apply(
                &self.positions,
                &mut positions,
                input.speed,
                self.is_easy,
                output,
            );
        }
        // A driver gets into a train that was left switched off.
        if self.is_easy && input.is_leading && !self.was_leading {
            self.is_starting_up = true;
        }
        self.was_leading = input.is_leading;
        let mut requests = Requests::default();
        if self.is_starting_up {
            self.is_starting_up = controls::start_up(
                &self.positions,
                &mut positions,
                &self.links,
                self.compressor_start_bar,
                &mut requests,
                output,
            );
        }
        // Also after a stop that opened it, once the cause is gone.
        if self.is_easy
            && positions.is_on(Control::LineBreaker)
            && !self.links.is_line_breaker_closed
        {
            requests.hold_line_breaker_close = true;
        }

        // A pipe that the game does not give is empty: the safe case.
        let pipe = |index: usize, volume_litres: f64| AirTank {
            volume_litres,
            bar: input.pipes_bar.get(index).copied().unwrap_or(0.0),
        };
        let mut brake_pipe = pipe(0, self.brake_pipe_volume_litres);
        let mut main_pipe = pipe(1, self.main_pipe_volume_litres);
        let links = &mut self.links;

        self.battery.step(
            &positions,
            requests.press_prepare,
            input.is_leading,
            is_line_on(controls::PREPARE_LINE),
            step_seconds,
            links,
            output,
        );
        self.high_voltage.step(
            &positions,
            requests.hold_line_breaker_close,
            input.line_voltage_volts,
            step_seconds,
            links,
            output,
        );
        self.air.step(
            &mut positions,
            input.is_leading,
            input.speed,
            step_seconds,
            &mut brake_pipe,
            &mut main_pipe,
            links,
            output,
        );
        output.safety_stop = self.safety.step(
            &positions,
            input,
            is_line_on(controls::EMERGENCY_LINE),
            links,
        );
        self.brakes.step(
            &positions,
            input.wheels,
            input.speed,
            step_seconds,
            &brake_pipe,
            &mut main_pipe,
            links,
            output,
        );
        // The lever stays what the safety systems read: the regulator only replaces it for the
        // traction of this trainset and of the others.
        let lever = positions.get(Control::Power);
        let chosen_speed = positions.get(Control::SetSpeed);
        let is_regulating = self.has_set_speed
            && input.is_leading
            && chosen_speed > 0.0
            && lever > 0.0
            && links.brake_demand == 0.0
            && positions.get(Control::AirBrake) < 2.0
            && positions.direction() != 0.0
            && links.is_traction_allowed;
        let wanted = is_regulating.then_some(WantedSpeed {
            kilometres_per_hour: chosen_speed,
            largest_power: lever,
        });
        let power = self
            .speed_regulator
            .update(wanted, input.speed, step_seconds)
            .unwrap_or(lever);
        links.set_speed_kilometres_per_hour = self.has_set_speed.then_some(chosen_speed);
        self.traction.step(&positions, power, input, links, output);
        self.track_brakes.step(
            &positions,
            input.speed,
            step_seconds,
            &mut main_pipe,
            links,
            output,
        );
        self.sanding.step(
            &positions,
            input.speed,
            step_seconds,
            &mut main_pipe,
            links,
            output,
        );
        self.doors.step(
            &positions,
            is_line_on(controls::DOORS_OPEN_LINE),
            step_seconds,
            links,
        );

        // The brake panels drew from the main pipe after the air system read it.
        links.main_pipe_bar = main_pipe.bar;
        links.brake_pipe_bar = brake_pipe.bar;
        for (flow, (local, &given_bar)) in output
            .pipe_flows
            .iter_mut()
            .zip([brake_pipe, main_pipe].iter().zip(input.pipes_bar))
        {
            let reached_share = -(-PIPE_FLOW_RATE * step_seconds).exp_m1();
            let source_bar = given_bar + (local.bar - given_bar) / reached_share;
            *flow = PipeFlow {
                source_bar: source_bar.clamp(0.0, HIGHEST_SOURCE_BAR),
                rate_per_second: PIPE_FLOW_RATE,
            };
        }

        if !output.train_lines.is_empty() {
            output.train_lines.fill(0.0);
            if input.is_leading {
                controls::publish_orders(&positions, power, &mut output.train_lines);
                controls::publish_line(
                    &mut output.train_lines,
                    controls::PREPARE_LINE,
                    links.is_prepared,
                );
                controls::publish_line(
                    &mut output.train_lines,
                    controls::EMERGENCY_LINE,
                    links.is_emergency_ordered,
                );
            }
            controls::publish_line(
                &mut output.train_lines,
                controls::DOORS_OPEN_LINE,
                !self.doors.are_closed(),
            );
        }

        values::publish(links, &positions, &mut output.values);
        let is_cut_by_cause =
            links.is_emergency || !links.is_door_loop_closed || !links.is_line_breaker_closed;
        for (is_blocked, reason) in output.blocked_by.iter_mut().zip(Reason::ALL) {
            *is_blocked = match reason {
                Reason::DoorsOpen => links.is_prepared && !links.is_door_loop_closed,
                Reason::BreakerOpen => !links.is_line_breaker_closed,
                Reason::NoLineVoltage => links.line_voltage_volts <= 0.0,
                Reason::EmergencyBraking => links.is_emergency,
                Reason::Neutral => positions.direction() == 0.0,
                Reason::NotPrepared => !links.is_prepared,
                Reason::LeverNotAtZero => !links.is_traction_allowed && !is_cut_by_cause,
                _ => false,
            };
        }
        self.positions = positions;
    }

    fn receive(&mut self, message: &TracksideMessage) {
        self.safety.receive(message);
    }

    fn save(&self) -> Option<Vec<u8>> {
        to_saved_bytes(&SavedZ27500 {
            is_starting_up: self.is_starting_up,
            was_leading: self.was_leading,
            positions: self.positions.to_saved(),
            links: self.links,
            battery: self.battery,
            high_voltage: self.high_voltage,
            air: self.air.memory(),
            safety: self.safety.memory(),
            brakes: self.brakes.memory(),
            traction: self.traction.memory(),
            speed_regulator: self.speed_regulator,
            sanding: self.sanding,
            track_brakes: self.track_brakes.memory(),
            doors: self.doors.memory(),
        })
    }

    fn restore(&mut self, state: &[u8]) -> Result<(), String> {
        let saved: SavedZ27500 = from_saved_bytes(state)?;
        let positions = Positions::from_saved(&saved.positions)
            .filter(|_| {
                self.safety.has_the_systems_of(&saved.safety)
                    && saved.doors.is_some() == self.doors.memory().is_some()
            })
            .ok_or("the equipment of the vehicle has changed since the save")?;
        self.is_starting_up = saved.is_starting_up;
        self.was_leading = saved.was_leading;
        self.positions = positions;
        self.links = saved.links;
        self.battery = saved.battery;
        self.high_voltage = saved.high_voltage;
        self.air.restore_memory(saved.air);
        self.safety.restore_memory(saved.safety);
        self.brakes.restore_memory(saved.brakes);
        self.traction.restore_memory(saved.traction);
        self.speed_regulator = saved.speed_regulator;
        self.sanding = saved.sanding;
        self.track_brakes.restore_memory(saved.track_brakes);
        self.doors.restore_memory(saved.doors);
        Ok(())
    }
}
