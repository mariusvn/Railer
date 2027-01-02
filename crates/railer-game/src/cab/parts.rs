//! What the parts of a cab stand for: their position and their state, read from the train, and what
//! they do when they are used.

use anyhow::{Context, bail, ensure};
use railer_sim::format::track::Side;
use railer_sim::train::{BrakeHandle, CabLamp, DoorState, HornTone, Reverser, Train, WiperSpeed};
use railer_train::names::{controls as control_names, values};
use railer_train::{ControlKind, Value, ValueKind, VehicleDeclaration};
use serde::{Deserialize, Serialize};

use super::one_decimal;
use crate::driving::{
    ControlChange, HornChange, SET_SPEED_STEP, has_direct_brake_on_power_lever, has_staying_handle,
};
use railer_play::actions::Action;

/// Share of the travel of the power lever around its middle where it falls into its zero notch.
const ZERO_NOTCH: f64 = 0.02;
/// Written on what moves but does nothing.
const INOPERATIVE: &str = "Inop";
/// Metres per second, from which the lamp lights. Estimated.
const LIT_WHEEL_SLIP: f64 = 0.3;

/// The names of `represents` in `cab.ron`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum PartFunction {
    PowerLever,
    BrakeLever,
    Reverser,
    EmergencyBrake,
    Horn,
    LeftDoors,
    RightDoors,
    Acknowledge,
    PassClosedSignal,
    Pantograph,
    LineBreaker,
    Headlights,
    Wipers,
    CabLight,
    Speed,
    SetSpeed,
    MainReservoirPressure,
    BrakePipePressure,
    EqualisingReservoirPressure,
    BrakeCylinderPressure,
    LineVoltage,
    Effort,
    DoorsLamp,
    LineBreakerLamp,
    EmergencyBrakeLamp,
    WheelSlideLamp,
    /// Flashes when a closed signal has to be acknowledged, then stays on until an open one.
    ClosedSignalLamp,
    /// Of the panel of the speed control: too fast, emergency braking, then the faults of the track and
    /// of the train, which never happen.
    KvbSpeedLamp,
    KvbBrakeLamp,
    KvbGroundLamp,
    KvbTrainLamp,
    /// In the button that lets a train pass a closed signal.
    KvbPassLamp,
    InformationScreen,
    KvbScreen,
    /// Of a clock of 12 hours, from the time of day.
    ClockHours,
    ClockMinutes,
    ClockSeconds,
    /// A screen with the speed in large digits.
    DigitalSpeed,
    /// While held, every lamp of the cab is lit.
    LampTest,
    /// A switch, button or knob without any effect on the train. Without a title when nobody knows
    /// what the real one is for.
    Unused {
        #[serde(default)]
        title: String,
        #[serde(default = "two_places")]
        places: u32,
    },
    /// One key for a step up or down of the set speed.
    SetSpeedUp,
    SetSpeedDown,
    /// A control that the train declares.
    Control(String),
    /// A button or a switch for a single place of a control that has several: on when the control is
    /// there, and back to its first place when it is used again.
    ControlAt {
        name: String,
        place: u32,
    },
    /// A value that the train declares.
    Value(String),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PartKind {
    /// Dragged, or moved from notch to notch with the wheel.
    Lever,
    Button,
    /// A needle or a bar.
    Gauge,
    Lamp,
    Screen,
}

/// What using a part does, through the same functions as the keys and the control API.
#[derive(Clone, Debug)]
pub enum PartUse {
    Press(Action),
    Change(ControlChange),
    /// Moves a declared control of the leading vehicle.
    Move {
        control: String,
        position: f64,
    },
    /// Nothing to act on yet.
    Nothing,
}

impl PartFunction {
    pub fn kind(&self) -> PartKind {
        match self {
            Self::PowerLever | Self::BrakeLever | Self::Reverser => PartKind::Lever,
            Self::EmergencyBrake
            | Self::Horn
            | Self::LeftDoors
            | Self::RightDoors
            | Self::Acknowledge
            | Self::PassClosedSignal
            | Self::Pantograph
            | Self::LineBreaker
            | Self::Headlights
            | Self::Wipers
            | Self::CabLight
            | Self::LampTest
            | Self::SetSpeedUp
            | Self::SetSpeedDown
            | Self::Unused { .. } => PartKind::Button,
            Self::Speed
            | Self::SetSpeed
            | Self::MainReservoirPressure
            | Self::BrakePipePressure
            | Self::EqualisingReservoirPressure
            | Self::BrakeCylinderPressure
            | Self::LineVoltage
            | Self::Effort
            | Self::ClockHours
            | Self::ClockMinutes
            | Self::ClockSeconds => PartKind::Gauge,
            Self::DoorsLamp
            | Self::LineBreakerLamp
            | Self::EmergencyBrakeLamp
            | Self::WheelSlideLamp
            | Self::ClosedSignalLamp
            | Self::KvbSpeedLamp
            | Self::KvbBrakeLamp
            | Self::KvbGroundLamp
            | Self::KvbTrainLamp
            | Self::KvbPassLamp => PartKind::Lamp,
            Self::InformationScreen | Self::KvbScreen | Self::DigitalSpeed => PartKind::Screen,
            // Only the train knows: see `BoundFunction`.
            Self::Control(_) | Self::ControlAt { .. } => PartKind::Button,
            Self::Value(_) => PartKind::Gauge,
        }
    }

    pub fn title(&self) -> &str {
        match self {
            Self::PowerLever => "Power and brake",
            Self::BrakeLever => "Air brake",
            Self::Reverser => "Direction",
            Self::EmergencyBrake | Self::EmergencyBrakeLamp => "Emergency brake",
            Self::Horn => "Horn",
            Self::LeftDoors => "Doors, left side",
            Self::RightDoors => "Doors, right side",
            Self::Acknowledge => "Acknowledge signal",
            Self::Pantograph => "Pantograph",
            Self::LineBreaker | Self::LineBreakerLamp => "Line breaker",
            Self::Headlights => "Headlights",
            Self::Wipers => "Wipers",
            Self::CabLight => "Cab light",
            Self::Speed => "Speed",
            Self::SetSpeed => "Set speed",
            Self::MainReservoirPressure => "Main reservoir",
            Self::BrakePipePressure => "Brake pipe",
            Self::EqualisingReservoirPressure => "Equalising reservoir",
            Self::BrakeCylinderPressure => "Brake cylinder",
            Self::LineVoltage => "Line voltage",
            Self::Effort => "Effort",
            Self::DoorsLamp => "Doors",
            Self::WheelSlideLamp => "Wheel slide",
            Self::ClosedSignalLamp => "Closed signal passed",
            Self::KvbSpeedLamp => "Speed control: too fast",
            Self::KvbBrakeLamp => "Speed control: emergency braking",
            Self::KvbGroundLamp => "Speed control: track fault",
            Self::KvbTrainLamp => "Speed control: train fault",
            Self::PassClosedSignal | Self::KvbPassLamp => "Pass closed signal",
            Self::InformationScreen => "Information screen",
            Self::KvbScreen => "Speed control (KVB)",
            Self::ClockHours => "Clock, hours",
            Self::ClockMinutes => "Clock, minutes",
            Self::ClockSeconds => "Clock, seconds",
            Self::DigitalSpeed => "Speed",
            Self::LampTest => "Lamp test",
            Self::SetSpeedUp => "Set speed, up",
            Self::SetSpeedDown => "Set speed, down",
            Self::Unused { title, .. } if title.is_empty() => INOPERATIVE,
            Self::Unused { title, .. } => title,
            Self::Control(name) | Self::ControlAt { name, .. } | Self::Value(name) => name,
        }
    }

    /// Of a lever or a button, from 0 at the start of its movement to 1 at its end.
    ///
    /// Power lever: full electric brake to full traction. Brake lever: release, hold, apply,
    /// emergency. Reverser: reverse to forward. Horn: low to high, at rest in the middle. Wipers: off,
    /// slow, fast. Buttons and switches: off to on, raised pantograph and closed line breaker being on.
    pub fn position(&self, train: &Train, is_held: bool) -> f64 {
        let controls = train.controls();
        match self {
            Self::PowerLever => (controls.power + 1.0) / 2.0,
            Self::BrakeLever => match controls.brake {
                BrakeHandle::Release => 0.0,
                BrakeHandle::Hold => 1.0 / 3.0,
                BrakeHandle::Apply => 2.0 / 3.0,
                BrakeHandle::Emergency => 1.0,
            },
            Self::Reverser => match controls.reverser {
                Reverser::Reverse => 0.0,
                Reverser::Neutral => 0.5,
                Reverser::Forward => 1.0,
            },
            Self::Horn => match controls.horn {
                Some(HornTone::Low) => 0.0,
                None => 0.5,
                Some(HornTone::High) => 1.0,
            },
            Self::Wipers => match controls.wipers {
                WiperSpeed::Off => 0.0,
                WiperSpeed::Slow => 0.5,
                WiperSpeed::Fast => 1.0,
            },
            Self::Acknowledge => f64::from(is_held || controls.acknowledge),
            Self::PassClosedSignal => f64::from(is_held || controls.pass_closed_signal),
            Self::LampTest | Self::SetSpeedUp | Self::SetSpeedDown => f64::from(is_held),
            _ => f64::from(self.is_on(train)),
        }
    }

    /// Of a button, a switch or a lamp.
    pub fn is_on(&self, train: &Train) -> bool {
        let controls = train.controls();
        let are_doors_asked_open = |side| {
            matches!(
                train.door_state(side),
                Some(DoorState::Opening | DoorState::Open)
            )
        };
        match self {
            Self::EmergencyBrake | Self::EmergencyBrakeLamp => {
                controls.brake == BrakeHandle::Emergency
            }
            Self::Horn => controls.horn.is_some(),
            Self::LeftDoors => are_doors_asked_open(Side::Left),
            Self::RightDoors => are_doors_asked_open(Side::Right),
            Self::Pantograph => controls.pantograph_raised,
            Self::LineBreaker => controls.line_breaker_closed,
            Self::Headlights => controls.headlights_on,
            Self::Wipers => controls.wipers != WiperSpeed::Off,
            Self::CabLight => controls.cab_light_on,
            Self::DoorsLamp => !train.are_doors_closed(),
            // It asks for the breaker to be closed.
            Self::LineBreakerLamp => {
                let systems = &train.leading_vehicle().systems;
                let breaker = systems.value(values::LINE_BREAKER_CLOSED);
                breaker.map(|value| systems.read(value)) == Some(Value::Flag(false))
            }
            Self::WheelSlideLamp => train
                .leading_vehicle()
                .number(values::WHEEL_SLIP)
                .is_some_and(|slip| slip > LIT_WHEEL_SLIP),
            Self::ClosedSignalLamp
            | Self::KvbSpeedLamp
            | Self::KvbBrakeLamp
            | Self::KvbGroundLamp
            | Self::KvbTrainLamp
            | Self::KvbPassLamp => self.safety_lamp(train) != CabLamp::Off,
            // The other parts are neither on nor off.
            _ => false,
        }
    }

    /// Of a lamp that can flash.
    pub fn is_flashing(&self, train: &Train) -> bool {
        self.safety_lamp(train) == CabLamp::Flashing
    }

    /// Off for the parts that are not one of these lamps.
    fn safety_lamp(&self, train: &Train) -> CabLamp {
        let speed_control = train.speed_control();
        let lit = |is_on: bool| if is_on { CabLamp::Steady } else { CabLamp::Off };
        match self {
            Self::ClosedSignalLamp => train
                .signal_repetition()
                .map_or(CabLamp::Off, |state| state.lamp),
            Self::KvbSpeedLamp => lit(speed_control.is_some_and(|state| state.is_alarm_on)),
            Self::KvbBrakeLamp => {
                lit(speed_control.is_some_and(|state| state.is_emergency_braking))
            }
            Self::KvbPassLamp => speed_control.map_or(CabLamp::Off, |state| state.pass_button_lamp),
            _ => CabLamp::Off,
        }
    }

    /// Shown by a gauge: km/h, bar, volts, kN for the effort, negative with the electric brake, and
    /// the hours, minutes or seconds of the clock, from the seconds since midnight.
    pub fn value(&self, train: &Train, day_seconds: f64) -> f64 {
        let vehicle = train.leading_vehicle();
        let number = |name: &str| vehicle.number(name).unwrap_or(0.0);
        match self {
            Self::Speed => train.speed().abs() * 3.6,
            Self::MainReservoirPressure => number(values::MAIN_RESERVOIR_BAR),
            Self::BrakePipePressure => vehicle.brake_pipe_bar(),
            Self::EqualisingReservoirPressure => number(values::EQUALISING_RESERVOIR_BAR),
            Self::BrakeCylinderPressure => {
                number(values::MOTOR_CYLINDER_BAR).max(number(values::TRAILER_CYLINDER_BAR))
            }
            Self::LineVoltage => number(values::LINE_VOLTAGE_VOLTS),
            Self::Effort => {
                (number(values::TRACTION_EFFORT_NEWTONS)
                    - number(values::ELECTRIC_BRAKE_EFFORT_NEWTONS))
                    / 1000.0
            }
            Self::SetSpeed => number(values::SET_SPEED_KILOMETRES_PER_HOUR),
            Self::ClockHours => (day_seconds / 3600.0).rem_euclid(12.0),
            Self::ClockMinutes => (day_seconds / 60.0).rem_euclid(60.0),
            Self::ClockSeconds => day_seconds.rem_euclid(60.0),
            // The other parts show no value.
            _ => 0.0,
        }
    }

    /// Written in the label of the part. Empty when there is nothing to say.
    pub fn describe(&self, train: &Train) -> String {
        let controls = train.controls();
        let doors = |side| match train.door_state(side) {
            None => "None on this train",
            Some(DoorState::Closed) => "Closed",
            Some(DoorState::Opening) => "Opening",
            Some(DoorState::Open) => "Open",
            Some(DoorState::Closing) => "Closing",
        };
        let on_or_off = |is_on: bool| if is_on { "On" } else { "Off" };
        let text = match self {
            Self::PowerLever => {
                let percentage = controls.power.abs() * 100.0;
                return if percentage < 0.5 {
                    "Zero".to_owned()
                } else if controls.power > 0.0 {
                    format!("Traction {percentage:.0} %")
                } else if train
                    .leading_vehicle()
                    .number(values::ELECTRIC_BRAKE_EFFORT_NEWTONS)
                    .is_some()
                {
                    format!("Electric brake {percentage:.0} %")
                } else {
                    format!("Direct brake {percentage:.0} %")
                };
            }
            Self::Speed => return format!("{:.0} km/h", self.value(train, 0.0)),
            Self::LineVoltage => return format!("{:.0} V", self.value(train, 0.0)),
            Self::Effort => return format!("{} kN", one_decimal(self.value(train, 0.0))),
            Self::MainReservoirPressure
            | Self::BrakePipePressure
            | Self::EqualisingReservoirPressure
            | Self::BrakeCylinderPressure => {
                return format!("{} bar", one_decimal(self.value(train, 0.0)));
            }
            Self::BrakeLever => match controls.brake {
                BrakeHandle::Release => "Release",
                BrakeHandle::Hold => "Hold",
                BrakeHandle::Apply => "Apply",
                BrakeHandle::Emergency => "Emergency",
            },
            Self::Reverser => match controls.reverser {
                Reverser::Forward => "Forward",
                Reverser::Neutral => "Neutral",
                Reverser::Reverse => "Reverse",
            },
            Self::Horn => match controls.horn {
                None => "Silent",
                Some(HornTone::Low) => "Low tone",
                Some(HornTone::High) => "High tone",
            },
            Self::LeftDoors => doors(Side::Left),
            Self::RightDoors => doors(Side::Right),
            Self::DoorsLamp if self.is_on(train) => "Not all closed",
            Self::DoorsLamp => "Closed",
            Self::Pantograph if controls.pantograph_raised => "Raised",
            Self::Pantograph => "Lowered",
            Self::LineBreaker | Self::LineBreakerLamp if controls.line_breaker_closed => "Closed",
            Self::LineBreaker | Self::LineBreakerLamp => "Open",
            Self::SetSpeed => return describe_set_speed(self.value(train, 0.0)),
            Self::Unused { title, .. } if !title.is_empty() => INOPERATIVE,
            Self::Unused { .. } => "",
            Self::Wipers => match controls.wipers {
                WiperSpeed::Off => "Off",
                WiperSpeed::Slow => "Slow",
                WiperSpeed::Fast => "Fast",
            },
            Self::EmergencyBrake
            | Self::EmergencyBrakeLamp
            | Self::Headlights
            | Self::CabLight
            | Self::WheelSlideLamp
            | Self::ClosedSignalLamp
            | Self::KvbSpeedLamp
            | Self::KvbBrakeLamp
            | Self::KvbGroundLamp
            | Self::KvbTrainLamp
            | Self::KvbPassLamp => on_or_off(self.is_on(train)),
            Self::Acknowledge
            | Self::PassClosedSignal
            | Self::InformationScreen
            | Self::KvbScreen
            | Self::ClockHours
            | Self::ClockMinutes
            | Self::ClockSeconds
            | Self::DigitalSpeed
            | Self::LampTest
            | Self::SetSpeedUp
            | Self::SetSpeedDown
            | Self::ControlAt { .. }
            | Self::Control(_)
            | Self::Value(_) => "",
        };
        text.to_owned()
    }

    /// Of a button or a switch.
    pub fn click(&self, train: &Train) -> PartUse {
        let controls = train.controls();
        match self {
            Self::EmergencyBrake if self.is_on(train) => PartUse::Change(ControlChange {
                air_brake: Some(BrakeHandle::Hold),
                ..Default::default()
            }),
            Self::EmergencyBrake => PartUse::Press(Action::EmergencyBrake),
            Self::Horn => PartUse::Change(horn_change(HornChange::High)),
            Self::Acknowledge => PartUse::Change(acknowledge_change(true)),
            Self::PassClosedSignal => PartUse::Change(pass_change(true)),
            Self::LeftDoors => PartUse::Press(Action::LeftDoors),
            Self::RightDoors => PartUse::Press(Action::RightDoors),
            Self::Pantograph => PartUse::Press(Action::Pantograph),
            Self::Headlights => PartUse::Press(Action::Headlights),
            Self::Wipers => PartUse::Press(Action::Wipers),
            Self::SetSpeedUp => PartUse::Press(Action::SetSpeedUp),
            Self::SetSpeedDown => PartUse::Press(Action::SetSpeedDown),
            Self::LineBreaker => PartUse::Change(ControlChange {
                line_breaker_closed: Some(!controls.line_breaker_closed),
                ..Default::default()
            }),
            Self::CabLight => PartUse::Change(ControlChange {
                cab_light_on: Some(!controls.cab_light_on),
                ..Default::default()
            }),
            _ => PartUse::Nothing,
        }
    }

    /// Dragged to this position, from 0 to 1.
    pub fn drag(&self, position: f64) -> PartUse {
        let position = self.snap(position);
        PartUse::Change(match self {
            Self::PowerLever => ControlChange {
                power: Some(position * 2.0 - 1.0),
                ..Default::default()
            },
            Self::BrakeLever => ControlChange {
                air_brake: Some(match (position * 3.0).round() as u8 {
                    0 => BrakeHandle::Release,
                    1 => BrakeHandle::Hold,
                    2 => BrakeHandle::Apply,
                    _ => BrakeHandle::Emergency,
                }),
                ..Default::default()
            },
            Self::Reverser => ControlChange {
                direction: Some(match (position * 2.0).round() as u8 {
                    0 => Reverser::Reverse,
                    1 => Reverser::Neutral,
                    _ => Reverser::Forward,
                }),
                ..Default::default()
            },
            Self::Horn if position < 0.5 => horn_change(HornChange::Low),
            Self::Horn => horn_change(HornChange::High),
            _ => return PartUse::Nothing,
        })
    }

    /// The nearest place where the part can stay.
    pub fn snap(&self, position: f64) -> f64 {
        match self {
            Self::PowerLever if (position - 0.5).abs() < ZERO_NOTCH => 0.5,
            // One percent on each side.
            Self::PowerLever => (position * 200.0).round() / 200.0,
            Self::BrakeLever => (position * 3.0).round() / 3.0,
            Self::Reverser => (position * 2.0).round() / 2.0,
            Self::Horn => f64::from(position >= 0.4),
            _ => position,
        }
    }

    /// The position after some notches of the wheel, positive away from the driver.
    pub fn turn(&self, train: &Train, notches: i32) -> f64 {
        let notch_count = match self {
            // A tenth of the traction or of the electric brake at a time.
            Self::PowerLever => 20.0,
            Self::BrakeLever => 3.0,
            _ => 2.0,
        };
        let notch = (self.position(train, false) * notch_count).round() + f64::from(notches);
        (notch / notch_count).clamp(0.0, 1.0)
    }

    /// When the player lets go: what springs back by itself, as when a key is released.
    pub fn let_go(&self, train: &Train, was_moved: bool) -> PartUse {
        let brake = train.controls().brake;
        match self {
            Self::Horn => PartUse::Change(horn_change(HornChange::Off)),
            Self::Acknowledge => PartUse::Change(acknowledge_change(false)),
            Self::PassClosedSignal => PartUse::Change(pass_change(false)),
            Self::BrakeLever
                if was_moved
                    && !has_staying_handle(train)
                    && matches!(brake, BrakeHandle::Release | BrakeHandle::Apply) =>
            {
                PartUse::Change(ControlChange {
                    air_brake: Some(BrakeHandle::Hold),
                    ..Default::default()
                })
            }
            _ => PartUse::Nothing,
        }
    }
}

/// A `PartFunction` with what the train declares about its control or value.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(transparent)]
pub struct BoundFunction {
    pub represents: PartFunction,
    /// Missing for the parts that the game knows by itself.
    #[serde(skip)]
    declared: Option<Declared>,
}

#[derive(Clone, Debug, PartialEq)]
enum Declared {
    Control {
        name: String,
        title: String,
        kind: ControlKind,
    },
    /// See `PartFunction::ControlAt`.
    Place {
        name: String,
        title: String,
        place: f64,
    },
    Lamp {
        name: String,
        title: String,
    },
    Gauge {
        name: String,
        title: String,
        unit: String,
    },
}

impl From<PartFunction> for BoundFunction {
    fn from(represents: PartFunction) -> Self {
        Self {
            represents,
            declared: None,
        }
    }
}

impl BoundFunction {
    /// Fails on a name that the train does not declare, or a part that cannot show it.
    pub fn new(
        represents: PartFunction,
        declaration: &VehicleDeclaration,
        is_moving: bool,
        has_value_range: bool,
    ) -> anyhow::Result<Self> {
        let declared = match &represents {
            PartFunction::Control(name) => {
                let control = declaration
                    .controls
                    .iter()
                    .find(|control| control.name == *name)
                    .with_context(|| format!("represents: the train has no control {name}"))?;
                Some(Declared::Control {
                    name: name.clone(),
                    title: control.title.clone(),
                    kind: control.kind.clone(),
                })
            }
            PartFunction::ControlAt { name, place } => {
                let control = declaration
                    .controls
                    .iter()
                    .find(|control| control.name == *name)
                    .with_context(|| format!("represents: the train has no control {name}"))?;
                let ControlKind::Switch { positions } = &control.kind else {
                    bail!("represents: {name} is not a switch");
                };
                let position = positions
                    .get(*place as usize)
                    .filter(|_| *place > 0)
                    .with_context(|| format!("represents: {name} has no place {place}"))?;
                Some(Declared::Place {
                    name: name.clone(),
                    title: format!("{}, {position}", control.title),
                    place: f64::from(*place),
                })
            }
            PartFunction::Value(name) => {
                let value = declaration
                    .values
                    .iter()
                    .find(|value| value.name == *name)
                    .with_context(|| format!("represents: the train has no value {name}"))?;
                let (name, title) = (name.clone(), value.title.clone());
                Some(match &value.kind {
                    ValueKind::Flag | ValueKind::Lamp => {
                        ensure!(!has_value_range, "value_range: {name} is not a number");
                        Declared::Lamp { name, title }
                    }
                    ValueKind::Number { unit } => {
                        ensure!(
                            is_moving,
                            "movement: {name} is a number, shown by a gauge that moves"
                        );
                        ensure!(
                            has_value_range,
                            "value_range: expected the values at both ends of the movement, as (start, end)"
                        );
                        Declared::Gauge {
                            name,
                            title,
                            unit: unit.clone(),
                        }
                    }
                    ValueKind::Text => {
                        bail!("represents: {name} is a text, which no part can show")
                    }
                })
            }
            _ => None,
        };
        Ok(Self {
            represents,
            declared,
        })
    }

    pub fn kind(&self) -> PartKind {
        match &self.declared {
            None => self.represents.kind(),
            Some(Declared::Control { kind, .. }) => match kind {
                ControlKind::Lever { .. } => PartKind::Lever,
                ControlKind::Switch { positions } if positions.len() > 2 => PartKind::Lever,
                ControlKind::Switch { .. } | ControlKind::Button => PartKind::Button,
            },
            Some(Declared::Place { .. }) => PartKind::Button,
            Some(Declared::Lamp { .. }) => PartKind::Lamp,
            Some(Declared::Gauge { .. }) => PartKind::Gauge,
        }
    }

    pub fn title(&self, train: &Train) -> &str {
        match &self.declared {
            None if self.represents == PartFunction::PowerLever
                && has_direct_brake_on_power_lever(train) =>
            {
                "Power and direct brake"
            }
            None => self.represents.title(),
            Some(
                Declared::Control { title, .. }
                | Declared::Place { title, .. }
                | Declared::Lamp { title, .. }
                | Declared::Gauge { title, .. },
            ) => title,
        }
    }

    pub fn position(&self, train: &Train, is_held: bool) -> f64 {
        match &self.declared {
            None => self.represents.position(train, is_held),
            Some(Declared::Control { name, kind, .. }) => {
                let position = train.position(name).unwrap_or(0.0);
                match kind {
                    ControlKind::Lever { lowest, highest } if highest > lowest => {
                        (position - lowest) / (highest - lowest)
                    }
                    ControlKind::Lever { .. } => 0.0,
                    ControlKind::Switch { positions } => position / last_notch(positions),
                    ControlKind::Button if is_held => 1.0,
                    ControlKind::Button => position,
                }
            }
            Some(_) => f64::from(self.is_on(train)),
        }
    }

    pub fn is_on(&self, train: &Train) -> bool {
        match &self.declared {
            None => self.represents.is_on(train),
            Some(Declared::Control { .. }) => self.position(train, false) > 0.0,
            Some(Declared::Place { name, place, .. }) => train.position(name) == Some(*place),
            Some(Declared::Lamp { name, .. }) => {
                let vehicle = train.leading_vehicle();
                vehicle.flag(name) || vehicle.lamp(name) != CabLamp::Off
            }
            Some(Declared::Gauge { .. }) => false,
        }
    }

    pub fn is_flashing(&self, train: &Train) -> bool {
        match &self.declared {
            None => self.represents.is_flashing(train),
            Some(Declared::Lamp { name, .. }) => {
                train.leading_vehicle().lamp(name) == CabLamp::Flashing
            }
            Some(_) => false,
        }
    }

    pub fn value(&self, train: &Train, day_seconds: f64) -> f64 {
        match &self.declared {
            None => self.represents.value(train, day_seconds),
            Some(Declared::Gauge { name, .. }) => {
                train.leading_vehicle().number(name).unwrap_or(0.0)
            }
            Some(_) => 0.0,
        }
    }

    pub fn describe(&self, train: &Train) -> String {
        match &self.declared {
            None => self.represents.describe(train),
            Some(Declared::Control { name, kind, .. }) => match kind {
                ControlKind::Lever { .. } if name == control_names::SET_SPEED => {
                    describe_set_speed(train.position(name).unwrap_or(0.0))
                }
                ControlKind::Lever { .. } => {
                    format!("{:.0} %", self.position(train, false) * 100.0)
                }
                ControlKind::Switch { positions } => {
                    let index = train.position(name).unwrap_or(0.0) as usize;
                    let mut letters = positions.get(index).map_or("", String::as_str).chars();
                    letters.next().map_or_else(String::new, |first| {
                        first.to_uppercase().chain(letters).collect()
                    })
                }
                ControlKind::Button => String::new(),
            },
            Some(Declared::Lamp { .. } | Declared::Place { .. }) => {
                if self.is_on(train) { "On" } else { "Off" }.to_owned()
            }
            Some(Declared::Gauge { unit, .. }) => {
                format!("{} {unit}", one_decimal(self.value(train, 0.0)))
            }
        }
    }

    pub fn click(&self, train: &Train) -> PartUse {
        match &self.declared {
            None => self.represents.click(train),
            Some(Declared::Control { name, kind, .. }) => {
                let position = match kind {
                    ControlKind::Button => 1.0,
                    ControlKind::Switch { positions } if positions.len() == 2 => {
                        1.0 - train.position(name).unwrap_or(0.0)
                    }
                    _ => return PartUse::Nothing,
                };
                move_to(name, position)
            }
            Some(Declared::Place { name, place, .. }) => {
                move_to(name, if self.is_on(train) { 0.0 } else { *place })
            }
            Some(_) => PartUse::Nothing,
        }
    }

    pub fn drag(&self, position: f64) -> PartUse {
        match &self.declared {
            None => self.represents.drag(position),
            Some(Declared::Control { name, kind, .. }) => match kind {
                ControlKind::Lever { lowest, highest } => {
                    let mut target = lowest + position * (highest - lowest);
                    if name == control_names::SET_SPEED {
                        target = (target / SET_SPEED_STEP).round() * SET_SPEED_STEP;
                    }
                    move_to(name, target.clamp(*lowest, *highest))
                }
                ControlKind::Switch { positions } => {
                    move_to(name, (position * last_notch(positions)).round())
                }
                ControlKind::Button => PartUse::Nothing,
            },
            Some(_) => PartUse::Nothing,
        }
    }

    pub fn snap(&self, position: f64) -> f64 {
        match &self.declared {
            None => self.represents.snap(position),
            Some(Declared::Control {
                kind: ControlKind::Switch { positions },
                ..
            }) => (position * last_notch(positions)).round() / last_notch(positions),
            Some(Declared::Control {
                name,
                kind: ControlKind::Lever { lowest, highest },
                ..
            }) if name == control_names::SET_SPEED => {
                let count = set_speed_steps(*lowest, *highest);
                (position * count).round() / count
            }
            Some(_) => position,
        }
    }

    pub fn turn(&self, train: &Train, notches: i32) -> f64 {
        let notch_count = match &self.declared {
            None => return self.represents.turn(train, notches),
            Some(Declared::Control {
                kind: ControlKind::Switch { positions },
                ..
            }) => last_notch(positions),
            Some(Declared::Control {
                name,
                kind: ControlKind::Lever { lowest, highest },
                ..
            }) if name == control_names::SET_SPEED => set_speed_steps(*lowest, *highest),
            // A twentieth of the travel of a lever.
            Some(_) => 20.0,
        };
        let notch = (self.position(train, false) * notch_count).round() + f64::from(notches);
        (notch / notch_count).clamp(0.0, 1.0)
    }

    pub fn let_go(&self, train: &Train, was_moved: bool) -> PartUse {
        match &self.declared {
            None => self.represents.let_go(train, was_moved),
            Some(Declared::Control {
                name,
                kind: ControlKind::Button,
                ..
            }) => move_to(name, 0.0),
            Some(_) => PartUse::Nothing,
        }
    }
}

/// Never zero so that it can divide.
fn set_speed_steps(lowest: f64, highest: f64) -> f64 {
    ((highest - lowest) / SET_SPEED_STEP).max(1.0)
}

fn describe_set_speed(kilometres_per_hour: f64) -> String {
    if kilometres_per_hour > 0.0 {
        format!("{kilometres_per_hour:.0} km/h")
    } else {
        "Not set".to_owned()
    }
}

fn two_places() -> u32 {
    2
}

/// Of a switch, never zero so that it can divide.
fn last_notch(positions: &[String]) -> f64 {
    positions.len().saturating_sub(1).max(1) as f64
}

fn move_to(control: &str, position: f64) -> PartUse {
    PartUse::Move {
        control: control.to_owned(),
        position,
    }
}

fn acknowledge_change(is_held: bool) -> ControlChange {
    ControlChange {
        acknowledge: Some(is_held),
        ..Default::default()
    }
}

fn pass_change(is_held: bool) -> ControlChange {
    ControlChange {
        pass_closed_signal: Some(is_held),
        ..Default::default()
    }
}

fn horn_change(horn: HornChange) -> ControlChange {
    ControlChange {
        horn: Some(horn),
        ..Default::default()
    }
}
