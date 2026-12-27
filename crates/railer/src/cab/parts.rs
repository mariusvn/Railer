//! What the parts of a cab stand for: their position and their state, read from the train, and what
//! they do when they are used.

use railer_sim::equipment::CabLamp;
use railer_sim::format::track::Side;
use railer_sim::train::{BrakeHandle, DoorState, HornTone, Reverser, Train, WiperSpeed};
use serde::{Deserialize, Serialize};

use crate::actions::Action;
use crate::driving::{ControlChange, HornChange};
use crate::interface::one_decimal;

/// Share of the travel of the power lever around its middle where it falls into its zero notch.
const ZERO_NOTCH: f64 = 0.02;
/// Metres per second, from which the lamp lights. Estimated.
const LIT_WHEEL_SLIP: f64 = 0.3;

/// The names of `represents` in `cab.ron`.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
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
#[derive(Clone, Copy, Debug)]
pub enum PartUse {
    Press(Action),
    Change(ControlChange),
    /// Nothing to act on yet.
    Nothing,
}

impl PartFunction {
    pub fn kind(self) -> PartKind {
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
            | Self::CabLight => PartKind::Button,
            Self::Speed
            | Self::SetSpeed
            | Self::MainReservoirPressure
            | Self::BrakePipePressure
            | Self::EqualisingReservoirPressure
            | Self::BrakeCylinderPressure
            | Self::LineVoltage
            | Self::Effort => PartKind::Gauge,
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
            Self::InformationScreen | Self::KvbScreen => PartKind::Screen,
        }
    }

    pub fn title(self) -> &'static str {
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
        }
    }

    /// Of a lever or a button, from 0 at the start of its movement to 1 at its end.
    ///
    /// Power lever: full electric brake to full traction. Brake lever: release, hold, apply,
    /// emergency. Reverser: reverse to forward. Horn: low to high, at rest in the middle. Wipers: off,
    /// slow, fast. Buttons and switches: off to on, raised pantograph and closed line breaker being on.
    pub fn position(self, train: &Train, is_held: bool) -> f64 {
        let controls = &train.controls;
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
            _ => f64::from(self.is_on(train)),
        }
    }

    /// Of a button, a switch or a lamp.
    pub fn is_on(self, train: &Train) -> bool {
        let controls = &train.controls;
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
            Self::LineBreakerLamp => !controls.line_breaker_closed,
            Self::WheelSlideLamp => train.vehicles[0].status.wheel_slip > LIT_WHEEL_SLIP,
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
    pub fn is_flashing(self, train: &Train) -> bool {
        self.safety_lamp(train) == CabLamp::Flashing
    }

    /// Off for the parts that are not one of these lamps.
    fn safety_lamp(self, train: &Train) -> CabLamp {
        let speed_control = train.speed_control();
        let lit = |is_on: bool| if is_on { CabLamp::Steady } else { CabLamp::Off };
        match self {
            Self::ClosedSignalLamp => train
                .signal_repetition()
                .map_or(CabLamp::Off, |state| state.lamp),
            Self::KvbSpeedLamp => lit(speed_control.is_some_and(|state| state.is_alarm_on)),
            Self::KvbBrakeLamp => {
                lit(speed_control.is_some_and(|state| state.emergency_cause.is_some()))
            }
            Self::KvbPassLamp => speed_control.map_or(CabLamp::Off, |state| state.pass_button_lamp),
            _ => CabLamp::Off,
        }
    }

    /// Shown by a gauge: km/h, bar, volts, and kN for the effort, negative with the electric brake.
    pub fn value(self, train: &Train) -> f64 {
        let vehicle = &train.vehicles[0];
        let status = &vehicle.status;
        match self {
            Self::Speed => train.speed().abs() * 3.6,
            Self::MainReservoirPressure => status.main_reservoir_bar,
            Self::BrakePipePressure => vehicle.brake_pipe_bar,
            Self::EqualisingReservoirPressure => train.equalising_reservoir_bar,
            Self::BrakeCylinderPressure => {
                status.motor_cylinder_bar.max(status.trailer_cylinder_bar)
            }
            Self::LineVoltage => status.line_voltage_volts,
            Self::Effort => {
                (status.traction_effort_newtons - status.electric_brake_effort_newtons) / 1000.0
            }
            // There is no cruise control yet, and the other parts show no value.
            _ => 0.0,
        }
    }

    /// Written in the label of the part. Empty when there is nothing to say.
    pub fn describe(self, train: &Train) -> String {
        let controls = &train.controls;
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
                } else {
                    format!("Electric brake {percentage:.0} %")
                };
            }
            Self::Speed => return format!("{:.0} km/h", self.value(train)),
            Self::LineVoltage => return format!("{:.0} V", self.value(train)),
            Self::Effort => return format!("{} kN", one_decimal(self.value(train))),
            Self::MainReservoirPressure
            | Self::BrakePipePressure
            | Self::EqualisingReservoirPressure
            | Self::BrakeCylinderPressure => {
                return format!("{} bar", one_decimal(self.value(train)));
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
            Self::SetSpeed => "Not set",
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
            | Self::KvbScreen => "",
        };
        text.to_owned()
    }

    /// Of a button or a switch.
    pub fn click(self, train: &Train) -> PartUse {
        let controls = &train.controls;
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
    pub fn drag(self, position: f64) -> PartUse {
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
    pub fn snap(self, position: f64) -> f64 {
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
    pub fn turn(self, train: &Train, notches: i32) -> f64 {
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
    pub fn let_go(self, train: &Train, was_moved: bool) -> PartUse {
        let brake = train.controls.brake;
        match self {
            Self::Horn => PartUse::Change(horn_change(HornChange::Off)),
            Self::Acknowledge => PartUse::Change(acknowledge_change(false)),
            Self::PassClosedSignal => PartUse::Change(pass_change(false)),
            Self::BrakeLever
                if was_moved && matches!(brake, BrakeHandle::Release | BrakeHandle::Apply) =>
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
