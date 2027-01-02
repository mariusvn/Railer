//! The controls, the rules on moving them, the train lines, and the easy start of a cold train.

use railer_train::names::{controls as names, reasons, train_lines as lines};
use railer_train::{Activity, ControlDeclaration, ControlKind, Start, StartState, StepOutput};

use crate::vehicle::Links;

enum Kind {
    Lever { lowest: f64, highest: f64 },
    Button,
    Switch(&'static [&'static str]),
}

struct Row {
    name: &'static str,
    title: &'static str,
    group: &'static str,
    fed_by: &'static str,
    kind: Kind,
    start: fn(&Start) -> f64,
}

const LOW_VOLTAGE: &str = "Electricity 72 V";
const HIGH_VOLTAGE: &str = "High voltage";
const AIR: &str = "Air";
const BRAKES: &str = "Brakes";
const SAFETY: &str = "Safety";
const DOORS: &str = "Doors";
const CAB: &str = "Cab";
const FAULTS: &str = "Faults";

const BREAKER: Kind = Kind::Switch(&["open", "closed"]);
const ISOLATING: Kind = Kind::Switch(&["in service", "isolated"]);
const COCK: Kind = Kind::Switch(&["open", "isolated"]);
const RELEASE_VALVE: Kind = Kind::Switch(&["closed", "open"]);
const PIPE_FAULT: Kind = Kind::Switch(&["intact", "broken"]);
const DOOR_SIDE: Kind = Kind::Switch(&["closed", "open"]);
const POWER_LEVER: Kind = Kind::Lever {
    lowest: -1.0,
    highest: 1.0,
};
/// Kilometres per hour, 0 for none.
const SET_SPEED_LEVER: Kind = Kind::Lever {
    lowest: 0.0,
    highest: 160.0,
};

fn off(_: &Start) -> f64 {
    0.0
}

fn on(_: &Start) -> f64 {
    1.0
}

fn on_when_ready(start: &Start) -> f64 {
    f64::from(start.state == StartState::Ready)
}

/// Forward when ready, neutral when cold.
fn direction_at_start(start: &Start) -> f64 {
    1.0 + on_when_ready(start)
}

/// Held when the train starts braked.
fn brake_handle_at_start(start: &Start) -> f64 {
    f64::from(start.is_service_brake_applied)
}

/// One list gives both the indices and the declaration, so that they cannot disagree.
macro_rules! controls {
    ($($control:ident: $name:expr, $title:literal, $group:ident, $fed_by:literal, $kind:expr, $start:ident;)+) => {
        // The horn, the wipers and the cab light are only read by the game.
        #[allow(dead_code)]
        #[derive(Clone, Copy, Debug)]
        pub(crate) enum Control {
            $($control,)+
        }

        const TABLE: &[Row] = &[$(Row {
            name: $name,
            title: $title,
            group: $group,
            fed_by: $fed_by,
            kind: $kind,
            start: $start,
        },)+];
    };
}

controls! {
    Prepare: "prepare", "Prepare button BP(Q-BA)", LOW_VOLTAGE, "Permanent 72 V", Kind::Button, off;
    BreakerPrepare: "breaker_prepare", "Order breaker CC(Q-BA)", LOW_VOLTAGE, "Permanent 72 V", BREAKER, on;
    BreakerCabLighting: "breaker_cab_lighting", "Cab lighting", LOW_VOLTAGE, "Prepared 72 V", BREAKER, on;
    DepotHelp: "depot_help", "Prepare the train (depot help)", LOW_VOLTAGE, "", Kind::Button, off;

    Pantograph: names::PANTOGRAPH, "Pantograph", HIGH_VOLTAGE, "Air, 72 V", Kind::Switch(&["lowered", "raised"]), on_when_ready;
    LineBreaker: names::LINE_BREAKER, "Line breaker", HIGH_VOLTAGE, "72 V", BREAKER, on_when_ready;
    LineBreakerClose: "line_breaker_close", "Line breaker close button", HIGH_VOLTAGE, "72 V", Kind::Button, off;
    BreakerConverter: "breaker_converter", "Auxiliary converter", HIGH_VOLTAGE, "Line breaker", BREAKER, on;
    BreakerInverter1: "breaker_inverter_1", "Traction inverter 1", HIGH_VOLTAGE, "Line breaker", BREAKER, on;
    BreakerInverter2: "breaker_inverter_2", "Traction inverter 2", HIGH_VOLTAGE, "Line breaker", BREAKER, on;

    BreakerCompressor: "breaker_compressor", "Compressor", AIR, "Aux. converter", BREAKER, on;
    BreakerAuxiliaryCompressor: "breaker_auxiliary_compressor", "Auxiliary compressor", AIR, "Permanent 72 V", BREAKER, on;

    AirBrake: names::AIR_BRAKE, "Air brake", BRAKES, "Main reservoir", Kind::Switch(&["release", "hold", "apply", "emergency"]), brake_handle_at_start;
    EmergencyButton: "emergency_button", "Emergency button BP(URG)", BRAKES, "", Kind::Switch(&["released", "pressed"]), off;
    BrakeCock1: "brake_cock_1", "Brake panel, bogie 1", BRAKES, "Brake pipe", COCK, off;
    BrakeCock2: "brake_cock_2", "Brake panel, bogie 2", BRAKES, "Brake pipe", COCK, off;
    BrakeCock3: "brake_cock_3", "Brake panel, bogie 3", BRAKES, "Brake pipe", COCK, off;
    BrakeCock4: "brake_cock_4", "Brake panel, bogie 4", BRAKES, "Brake pipe", COCK, off;
    BrakeCock5: "brake_cock_5", "Brake panel, bogie 5", BRAKES, "Brake pipe", COCK, off;
    ReleaseValve1: "release_valve_1", "Release valve, bogie 1", BRAKES, "", RELEASE_VALVE, off;
    ReleaseValve2: "release_valve_2", "Release valve, bogie 2", BRAKES, "", RELEASE_VALVE, off;
    ReleaseValve3: "release_valve_3", "Release valve, bogie 3", BRAKES, "", RELEASE_VALVE, off;
    ReleaseValve4: "release_valve_4", "Release valve, bogie 4", BRAKES, "", RELEASE_VALVE, off;
    ReleaseValve5: "release_valve_5", "Release valve, bogie 5", BRAKES, "", RELEASE_VALVE, off;
    ParkingBrake: "parking_brake", "Parking brake", BRAKES, "Main reservoir", Kind::Switch(&["automatic", "released"]), off;
    BreakerTrackBrake: "breaker_track_brake", "Track brakes", BRAKES, "Prepared 72 V", BREAKER, on;
    Sanding: names::SANDING, "Sanding button", BRAKES, "72 V, air", Kind::Button, off;
    SandingAutomatic: "sanding_automatic", "Automatic sanding", BRAKES, "72 V, air", Kind::Switch(&["off", "on"]), on;
    BreakerSanding: "breaker_sanding", "Sanding", BRAKES, "72 V, air", BREAKER, on;
    BrakeTestHold: "brake_test_hold", "Brake test (FIEF)", BRAKES, "", Kind::Button, off;

    BreakerKvb: "breaker_speed_control", "KVB", SAFETY, "Prepared 72 V", BREAKER, on;
    IsolateKvb: "isolate_speed_control", "KVB isolating switch", SAFETY, "", ISOLATING, off;
    BreakerSignalRepetition: "breaker_signal_repetition", "Signal repetition", SAFETY, "Prepared 72 V", BREAKER, on;
    IsolateSignalRepetition: "isolate_signal_repetition", "Repetition isolating switch", SAFETY, "", ISOLATING, off;
    BreakerVigilance: "breaker_vigilance", "VACMA", SAFETY, "Prepared 72 V", BREAKER, on;
    IsolateVigilance: "isolate_vigilance", "VACMA isolating switch", SAFETY, "", ISOLATING, on;
    SafetyIsolation: names::SAFETY_ISOLATION, "Safety systems", SAFETY, "", ISOLATING, off;
    Vigilance: names::VIGILANCE, "VACMA pedal", SAFETY, "", Kind::Button, off;
    Acknowledge: names::ACKNOWLEDGE, "Acknowledge", SAFETY, "", Kind::Button, off;
    PassClosedSignal: names::PASS_CLOSED_SIGNAL, "Pass closed signal", SAFETY, "", Kind::Button, off;

    DoorsLeft: names::DOORS_LEFT, "Left doors", DOORS, "Prepared 72 V", DOOR_SIDE, off;
    DoorsRight: names::DOORS_RIGHT, "Right doors", DOORS, "Prepared 72 V", DOOR_SIDE, off;
    BreakerDoors: "breaker_doors", "Door supply", DOORS, "Prepared 72 V", BREAKER, on;

    Power: names::POWER, "Power", CAB, "", POWER_LEVER, off;
    SetSpeed: names::SET_SPEED, "Set speed", CAB, "", SET_SPEED_LEVER, off;
    Direction: names::DIRECTION, "Direction", CAB, "", Kind::Switch(&["reverse", "neutral", "forward"]), direction_at_start;
    Horn: names::HORN, "Horn", CAB, "", Kind::Switch(&["off", "low", "high"]), off;
    Headlights: names::HEADLIGHTS, "Headlights", CAB, "Prepared 72 V", Kind::Switch(&["off", "on"]), on_when_ready;
    Wipers: names::WIPERS, "Wipers", CAB, "", Kind::Switch(&["off", "slow", "fast"]), off;
    CabLight: names::CAB_LIGHT, "Cab light", CAB, "", Kind::Switch(&["off", "on"]), off;

    FaultMainPipe: "fault_main_pipe", "Main reservoir pipe", FAULTS, "", PIPE_FAULT, off;
    FaultBrakePipe: "fault_brake_pipe", "Brake pipe", FAULTS, "", PIPE_FAULT, off;
    FaultCompressor: "fault_compressor", "Compressor", FAULTS, "", Kind::Switch(&["none", "short circuit"]), off;
    FaultSandEmpty: "fault_sand_empty", "Sand boxes", FAULTS, "", Kind::Switch(&["filled", "empty"]), off;
}

pub(crate) const BRAKE_COCKS: [Control; 5] = [
    Control::BrakeCock1,
    Control::BrakeCock2,
    Control::BrakeCock3,
    Control::BrakeCock4,
    Control::BrakeCock5,
];
pub(crate) const RELEASE_VALVES: [Control; 5] = [
    Control::ReleaseValve1,
    Control::ReleaseValve2,
    Control::ReleaseValve3,
    Control::ReleaseValve4,
    Control::ReleaseValve5,
];
/// Only panels and the control API reach them, with the cocks and release valves.
const OUT_OF_CAB: [Control; 6] = [
    Control::DepotHelp,
    Control::SafetyIsolation,
    Control::FaultMainPipe,
    Control::FaultBrakePipe,
    Control::FaultCompressor,
    Control::FaultSandEmpty,
];

#[derive(Clone, Copy, Debug)]
pub(crate) struct Positions([f64; TABLE.len()]);

impl Positions {
    pub fn at_start(start: &Start) -> Self {
        let mut positions = [0.0; TABLE.len()];
        for (position, row) in positions.iter_mut().zip(TABLE) {
            *position = (row.start)(start);
        }
        Self(positions)
    }

    pub fn read(given: &[f64]) -> Self {
        let mut positions = [0.0; TABLE.len()];
        for (position, &given) in positions.iter_mut().zip(given) {
            *position = given;
        }
        Self(positions)
    }

    pub fn to_saved(self) -> Vec<f64> {
        self.0.to_vec()
    }

    pub fn from_saved(saved: &[f64]) -> Option<Self> {
        saved.try_into().ok().map(Self)
    }

    pub fn get(&self, control: Control) -> f64 {
        self.0[control as usize]
    }

    pub fn is_on(&self, control: Control) -> bool {
        self.get(control) == 1.0
    }

    /// 1 along the path, -1 the other way, 0 in neutral.
    pub fn direction(&self) -> f64 {
        self.get(Control::Direction) - 1.0
    }

    pub fn is_brake_handle_in_emergency(&self) -> bool {
        self.get(Control::AirBrake) == 3.0
    }

    /// Moved by the train itself, as when a breaker trips.
    pub fn move_to(&mut self, control: Control, position: f64, output: &mut StepOutput) {
        if self.get(control) != position {
            self.0[control as usize] = position;
            output.moved_controls.push((control as usize, position));
        }
    }
}

pub(crate) fn declare(start: &Start) -> Vec<ControlDeclaration> {
    let out_of_cab: Vec<usize> = OUT_OF_CAB
        .iter()
        .chain(&BRAKE_COCKS)
        .chain(&RELEASE_VALVES)
        .map(|&control| control as usize)
        .collect();
    TABLE
        .iter()
        .enumerate()
        .map(|(index, row)| ControlDeclaration {
            name: row.name.to_owned(),
            title: row.title.to_owned(),
            group: row.group.to_owned(),
            fed_by: row.fed_by.to_owned(),
            kind: match row.kind {
                Kind::Lever { lowest, highest } => ControlKind::Lever { lowest, highest },
                Kind::Button => ControlKind::Button,
                Kind::Switch(positions) => ControlKind::Switch {
                    positions: positions.iter().map(|&name| name.to_owned()).collect(),
                },
            },
            start_position: (row.start)(start),
            is_in_cab: !out_of_cab.contains(&index),
        })
        .collect()
}

macro_rules! reasons {
    ($($reason:ident: $text:expr,)+) => {
        /// Why the train does not pull, refuses a control, or what it is doing by itself.
        #[derive(Clone, Copy, Debug)]
        pub(crate) enum Reason {
            $($reason,)+
        }

        impl Reason {
            pub const ALL: &[Reason] = &[$(Reason::$reason,)+];

            pub fn texts() -> Vec<String> {
                vec![$($text.to_owned(),)+]
            }
        }
    };
}

reasons! {
    DoorsMovingTrain: reasons::DOORS_MOVING_TRAIN,
    DirectionMovingTrain: reasons::DIRECTION_MOVING_TRAIN,
    DoorsOpen: reasons::DOORS_OPEN,
    BreakerOpen: reasons::BREAKER_OPEN,
    NoLineVoltage: reasons::NO_LINE_VOLTAGE,
    EmergencyBraking: reasons::EMERGENCY_BRAKING,
    Neutral: reasons::NEUTRAL,
    StartingPreparation: "Starting up: preparing the train",
    StartingPantograph: reasons::STARTING_PANTOGRAPH,
    StartingBreaker: reasons::STARTING_BREAKER,
    StartingAir: "Starting up: waiting for air",
    NotPrepared: "No 72 V: prepare the train",
    BatteryTooLow: "Battery too low to prepare the train",
    LeverNotAtZero: "Traction cut: move the power lever to zero",
    BreakerSwitchOff: "The line breaker switch is off",
}

/// The orders of the leading cab: line, control, and how far the position is above the order.
const ORDERS: [(&str, Control, f64); 8] = [
    (lines::POWER, Control::Power, 0.0),
    (lines::DIRECTION, Control::Direction, 1.0),
    (lines::PANTOGRAPH, Control::Pantograph, 0.0),
    (lines::LINE_BREAKER, Control::LineBreaker, 0.0),
    (lines::HEADLIGHTS, Control::Headlights, 0.0),
    (lines::DOORS_LEFT, Control::DoorsLeft, 0.0),
    (lines::DOORS_RIGHT, Control::DoorsRight, 0.0),
    ("line_breaker_close", Control::LineBreakerClose, 0.0),
];
/// The other lines follow the orders.
pub(crate) const PREPARE_LINE: usize = ORDERS.len();
pub(crate) const EMERGENCY_LINE: usize = ORDERS.len() + 1;
pub(crate) const DOORS_OPEN_LINE: usize = ORDERS.len() + 2;

/// Metres per second. Doors stay shut above this speed.
const FASTEST_DOOR_OPENING: f64 = 5.0 / 3.6;
/// Metres per second.
const STANDSTILL_SPEED: f64 = 0.1;
/// Preparation, pantograph, line breaker, air.
const START_UP_STEPS: u32 = 4;

pub(crate) fn declare_lines() -> Vec<String> {
    ORDERS
        .iter()
        .map(|&(line, ..)| line)
        .chain(["prepare", lines::EMERGENCY, lines::DOORS_OPEN])
        .map(str::to_owned)
        .collect()
}

/// `power` is the one that the train follows, which the set speed may choose.
pub(crate) fn publish_orders(positions: &Positions, power: f64, published: &mut [f64]) {
    for (order, (_, control, offset)) in published.iter_mut().zip(ORDERS) {
        *order = match control {
            Control::Power => power,
            _ => positions.get(control) - offset,
        };
    }
}

pub(crate) fn publish_line(published: &mut [f64], line: usize, is_on: bool) {
    if let Some(published) = published.get_mut(line) {
        *published = f64::from(is_on);
    }
}

/// Takes the orders of the leading cab, without its refusals: that cab gave them.
pub(crate) fn follow(positions: &mut Positions, received: &[f64], output: &mut StepOutput) {
    for (&order, (_, control, offset)) in received.iter().zip(ORDERS) {
        // Another kind of train may send anything.
        let position = match control {
            Control::Power => order.clamp(-1.0, 1.0),
            Control::Direction => (order + offset).round().clamp(0.0, 2.0),
            _ => order.round().clamp(0.0, 1.0),
        };
        positions.move_to(control, position, output);
    }
}

/// Refuses and follows up the changes since the previous step.
pub(crate) fn apply(
    previous: &Positions,
    positions: &mut Positions,
    speed: f64,
    is_easy: bool,
    output: &mut StepOutput,
) {
    for door in [Control::DoorsLeft, Control::DoorsRight] {
        if positions.get(door) > previous.get(door) && speed.abs() > FASTEST_DOOR_OPENING {
            positions.move_to(door, previous.get(door), output);
            output.refusal = Some(Reason::DoorsMovingTrain as usize);
        }
    }
    // Otherwise the train would pull again as soon as the brake is released.
    if positions.is_brake_handle_in_emergency() && !previous.is_brake_handle_in_emergency() {
        positions.move_to(Control::Power, 0.0, output);
    }
    let direction = Control::Direction;
    if positions.get(direction) != previous.get(direction) && speed.abs() > STANDSTILL_SPEED {
        positions.move_to(direction, previous.get(direction), output);
        output.refusal = Some(Reason::DirectionMovingTrain as usize);
    }
    // The line breaker follows the pantograph, unless it was moved in the same step.
    let pantograph = positions.get(Control::Pantograph);
    if is_easy
        && pantograph != previous.get(Control::Pantograph)
        && positions.get(Control::LineBreaker) == previous.get(Control::LineBreaker)
    {
        positions.move_to(Control::LineBreaker, pantograph, output);
    }
}

/// What the easy handling asks of the systems, as if the driver pressed or held buttons.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Requests {
    pub press_prepare: bool,
    pub hold_line_breaker_close: bool,
}

/// The easy start of a cold train. False once it is done, or given up.
pub(crate) fn start_up(
    previous: &Positions,
    positions: &mut Positions,
    links: &Links,
    enough_air_bar: f64,
    requests: &mut Requests,
    output: &mut StepOutput,
) -> bool {
    // The player lowered the pantograph.
    if positions.get(Control::Pantograph) < previous.get(Control::Pantograph) {
        return false;
    }
    let (reason, step) = if !links.is_prepared {
        requests.press_prepare = true;
        positions.move_to(Control::Headlights, 1.0, output);
        (Reason::StartingPreparation, 1)
    } else if links.pantograph_height < 1.0 {
        positions.move_to(Control::Pantograph, 1.0, output);
        (Reason::StartingPantograph, 2)
    } else if !links.is_line_breaker_closed {
        positions.move_to(Control::LineBreaker, 1.0, output);
        (Reason::StartingBreaker, 3)
    } else if links.main_reservoir_bar < enough_air_bar {
        (Reason::StartingAir, 4)
    } else {
        return false;
    };
    output.activity = Some(Activity {
        reason: reason as usize,
        step,
        step_count: START_UP_STEPS,
    });
    true
}
