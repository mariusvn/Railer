//! A small diesel railcar: the smallest train that shows most of the contract.
//! See docs/TRAIN_AUTHORING.md.

use railer_train::names::pipes::{BRAKE_PIPE, FULL_SERVICE_PIPE_BAR, RELEASED_PIPE_BAR};
use railer_train::names::{controls, reasons, values};
use railer_train::{
    Activity, CONTRACT_VERSION, CabLamp, ControlDeclaration, ControlKind, CreatedVehicle, DrivenBy,
    Handling, PipeDeclaration, PipeFlow, ServiceBrake, Start, StartState, StepInput, StepOutput,
    Value, ValueDeclaration, ValueKind, VehicleDeclaration, VehicleSimulation, WheelGroup,
};

railer_train_wasm::export_train!(create);

// Places in `declaration.controls`.
const POWER: usize = 0;
const AIR_BRAKE: usize = 1;
const DIRECTION: usize = 2;
const HEADLIGHTS: usize = 4;
const ENGINE_FAN: usize = 5;
const ENGINE_STARTER: usize = 6;

// Places in `declaration.reasons`.
const DIRECTION_REFUSAL: usize = 0;
const NEUTRAL: usize = 1;
const EMERGENCY: usize = 2;
const ENGINE_STOPPED: usize = 3;
const TOO_HOT: usize = 4;
const STARTING: usize = 5;

const STARTING_EFFORT_NEWTONS: f64 = 45_000.0;
const ENGINE_POWER_WATTS: f64 = 400_000.0;
const BRAKE_FORCE_NEWTONS: f64 = 50_000.0;
const STARTING_SECONDS: f64 = 5.0;

struct Railcar {
    is_automatic: bool,
    is_ai: bool,
    direction: f64,
    is_engine_running: bool,
    /// Seconds left before a starting engine runs.
    starting_seconds: f64,
    temperature_celsius: f64,
    is_too_hot: bool,
    /// Of the driver's brake valve.
    reservoir_bar: f64,
    cylinder_share: f64,
}

pub fn create(start: &Start) -> CreatedVehicle {
    let is_ready = start.state == StartState::Ready;
    let control = |name: &str, title: &str, group: &str, kind, start_position| ControlDeclaration {
        name: name.to_owned(),
        title: title.to_owned(),
        group: group.to_owned(),
        fed_by: String::new(),
        kind,
        start_position,
        is_in_cab: true,
    };
    let switch = |positions: &[&str]| ControlKind::Switch {
        positions: positions.iter().map(|&name| name.to_owned()).collect(),
    };
    let lever = ControlKind::Lever {
        lowest: -1.0,
        highest: 1.0,
    };
    let brake = switch(&["release", "hold", "apply", "emergency"]);
    let brake_start = if start.is_service_brake_applied {
        1.0
    } else {
        0.0
    };
    let direction = switch(&["reverse", "neutral", "forward"]);
    let direction_start = if is_ready { 2.0 } else { 1.0 };
    let horn = switch(&["off", "low", "high"]);
    let off_on = || switch(&["off", "on"]);
    let lights_start = if is_ready { 1.0 } else { 0.0 };
    // The order gives the places above.
    let control_list = vec![
        control(controls::POWER, "Power", "Cab", lever, 0.0),
        control(
            controls::AIR_BRAKE,
            "Air brake",
            "Brakes",
            brake,
            brake_start,
        ),
        control(
            controls::DIRECTION,
            "Direction",
            "Cab",
            direction,
            direction_start,
        ),
        control(controls::HORN, "Horn", "Cab", horn, 0.0),
        control(
            controls::HEADLIGHTS,
            "Headlights",
            "Cab",
            off_on(),
            lights_start,
        ),
        control("engine_fan", "Engine fan", "Engine", off_on(), 0.0),
        control(
            "engine_starter",
            "Engine starter",
            "Engine",
            ControlKind::Button,
            0.0,
        ),
    ];

    let value = |name: &str, title: &str, group: &str, kind| ValueDeclaration {
        name: name.to_owned(),
        title: title.to_owned(),
        group: group.to_owned(),
        fed_by: String::new(),
        kind,
    };
    let number = |unit: &str| ValueKind::Number {
        unit: unit.to_owned(),
    };
    // `Railcar::publish` follows this order.
    let value_list = vec![
        value("engine_temperature", "Temperature", "Engine", number("°C")),
        value("engine_hot", "Too hot", "Engine", ValueKind::Lamp),
        value(
            values::BRAKE_PIPE_BAR,
            "Brake pipe",
            "Brakes",
            number("bar"),
        ),
        value(
            values::MOTOR_CYLINDER_BAR,
            "Cylinders",
            "Brakes",
            number("bar"),
        ),
        value(
            values::HEADLIGHTS_LIT,
            "Headlights lit",
            "Cab",
            ValueKind::Flag,
        ),
    ];

    let pipe_bar = if start.is_service_brake_applied {
        FULL_SERVICE_PIPE_BAR
    } else {
        RELEASED_PIPE_BAR
    };
    let railcar = Railcar {
        is_automatic: start.driven_by == DrivenBy::Ai || start.handling == Handling::Easy,
        is_ai: start.driven_by == DrivenBy::Ai,
        direction: direction_start,
        is_engine_running: is_ready,
        // A cold train starts by itself when the player wants it easy.
        starting_seconds: if !is_ready && start.handling == Handling::Easy {
            STARTING_SECONDS
        } else {
            0.0
        },
        temperature_celsius: if is_ready { 70.0 } else { 20.0 },
        is_too_hot: false,
        reservoir_bar: pipe_bar,
        cylinder_share: (RELEASED_PIPE_BAR - pipe_bar)
            / (RELEASED_PIPE_BAR - FULL_SERVICE_PIPE_BAR),
    };
    let declaration = VehicleDeclaration {
        contract_version: CONTRACT_VERSION,
        controls: control_list,
        values: value_list,
        // The motor bogie, then the trailer bogie.
        wheel_groups: vec![WheelGroup { mass_share: 0.5 }; 2],
        pipes: vec![PipeDeclaration {
            name: BRAKE_PIPE.to_owned(),
            volume_litres: 25.0,
        }],
        reasons: [
            reasons::DIRECTION_MOVING_TRAIN,
            reasons::NEUTRAL,
            reasons::EMERGENCY_BRAKING,
            "Engine stopped",
            "Engine too hot",
            "Starting the engine",
        ]
        .map(str::to_owned)
        .to_vec(),
        is_powered: true,
        service_brake: ServiceBrake {
            force_newtons: BRAKE_FORCE_NEWTONS,
            delay_seconds: 2.0,
        },
        ..VehicleDeclaration::default()
    };
    let mut start_values = vec![Value::Missing; declaration.values.len()];
    railcar.publish(&mut start_values, lights_start == 1.0, pipe_bar);
    CreatedVehicle {
        declaration,
        values: start_values,
        train_lines: Vec::new(),
        simulation: Box::new(railcar),
    }
}

impl Railcar {
    fn publish(&self, list: &mut [Value], are_headlights_on: bool, pipe_bar: f64) {
        let lamp = if self.is_too_hot {
            CabLamp::Flashing
        } else if self.temperature_celsius > 95.0 {
            CabLamp::Steady
        } else {
            CabLamp::Off
        };
        list.copy_from_slice(&[
            Value::Number(self.temperature_celsius),
            Value::Lamp(lamp),
            Value::Number(pipe_bar),
            Value::Number(3.8 * self.cylinder_share),
            Value::Flag(are_headlights_on),
        ]);
    }

    /// `share` is the part of the effort asked for, from 0 to 1.
    fn step_engine(&mut self, input: &StepInput, output: &mut StepOutput, share: f64) {
        let is_starter_useful =
            !self.is_engine_running && !self.is_too_hot && self.starting_seconds == 0.0;
        if input.controls[ENGINE_STARTER] == 1.0 && is_starter_useful {
            self.starting_seconds = STARTING_SECONDS;
        }
        if self.starting_seconds > 0.0 {
            self.starting_seconds = (self.starting_seconds - input.step_seconds).max(0.0);
            self.is_engine_running = self.starting_seconds == 0.0;
        }
        output.activity = (self.starting_seconds > 0.0).then_some(Activity {
            reason: STARTING,
            step: 1,
            step_count: 1,
        });

        let mut is_fan_on = input.controls[ENGINE_FAN] == 1.0;
        if self.is_automatic && is_fan_on != (self.temperature_celsius > 80.0) {
            is_fan_on = !is_fan_on;
            output
                .moved_controls
                .push((ENGINE_FAN, f64::from(u8::from(is_fan_on))));
        }
        let heating = if self.is_engine_running { share } else { 0.0 };
        let cooling = if is_fan_on { 0.028 } else { 0.008 };
        self.temperature_celsius +=
            (heating - cooling * (self.temperature_celsius - 20.0)) * input.step_seconds;
        // The AI version does without failures, so that it never blocks a line.
        if self.temperature_celsius > 110.0 && !self.is_ai {
            self.is_too_hot = true;
            self.is_engine_running = false;
        } else if self.temperature_celsius < 90.0 {
            self.is_too_hot = false;
        }
    }

    /// The brake valve of the leading cab fills the pipe, each vehicle brakes on its pressure.
    fn step_brakes(&mut self, input: &StepInput, output: &mut StepOutput) -> f64 {
        if input.is_leading {
            let position = input.controls[AIR_BRAKE];
            // Release, hold, apply, emergency.
            if position == 0.0 {
                self.reservoir_bar = RELEASED_PIPE_BAR;
            } else if position == 2.0 {
                self.reservoir_bar =
                    (self.reservoir_bar - 0.3 * input.step_seconds).max(FULL_SERVICE_PIPE_BAR);
            }
            output.pipe_flows[0] = if position == 3.0 {
                PipeFlow {
                    source_bar: 0.0,
                    rate_per_second: 3.0,
                }
            } else {
                PipeFlow {
                    source_bar: self.reservoir_bar,
                    rate_per_second: 10.0,
                }
            };
        }
        let pipe_bar = input.pipes_bar[0];
        let demand = ((RELEASED_PIPE_BAR - pipe_bar) / (RELEASED_PIPE_BAR - FULL_SERVICE_PIPE_BAR))
            .clamp(0.0, 1.0);
        // The cylinders follow in a few seconds.
        self.cylinder_share += (demand - self.cylinder_share) * 0.5 * input.step_seconds;
        pipe_bar
    }
}

impl VehicleSimulation for Railcar {
    fn step(&mut self, input: &StepInput, output: &mut StepOutput) {
        let mut direction = input.controls[DIRECTION];
        if direction != self.direction && input.speed.abs() > 0.1 {
            direction = self.direction;
            output.moved_controls.push((DIRECTION, direction));
            output.refusal = Some(DIRECTION_REFUSAL);
        }
        self.direction = direction;

        let pipe_bar = self.step_brakes(input, output);
        let is_emergency = input.controls[AIR_BRAKE] == 3.0;
        let can_pull = self.is_engine_running && direction != 1.0 && !is_emergency;
        let share = if can_pull {
            input.controls[POWER].max(0.0)
        } else {
            0.0
        };
        self.step_engine(input, output, share);

        let available =
            STARTING_EFFORT_NEWTONS.min(ENGINE_POWER_WATTS / input.speed.abs().max(1.0));
        // The lever below zero is the brake of the transmission.
        let transmission_brake = (-input.controls[POWER]).max(0.0) * 20_000.0;
        let brake_of_each_bogie = self.cylinder_share * BRAKE_FORCE_NEWTONS / 2.0;
        output.wheels[0].driving_newtons = share * available * (direction - 1.0);
        output.wheels[0].braking_newtons = brake_of_each_bogie + transmission_brake;
        output.wheels[1].braking_newtons = brake_of_each_bogie;

        output.blocked_by[NEUTRAL] = direction == 1.0;
        output.blocked_by[EMERGENCY] = is_emergency;
        output.blocked_by[ENGINE_STOPPED] = !self.is_engine_running;
        output.blocked_by[TOO_HOT] = self.is_too_hot;

        let are_headlights_on = input.controls[HEADLIGHTS] == 1.0;
        self.publish(&mut output.values, are_headlights_on, pipe_bar);
    }
}
