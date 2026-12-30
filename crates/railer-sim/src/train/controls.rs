use railer_train::names::controls;
use serde::{Deserialize, Serialize};

/// What the driver does: a typed view of the controls of the leading vehicle.
#[derive(Clone, Copy, Debug, Default)]
pub struct DriverControls {
    /// From -1, full electric brake, to 1, full traction.
    pub power: f64,
    pub brake: BrakeHandle,
    pub reverser: Reverser,
    pub pantograph_raised: bool,
    pub line_breaker_closed: bool,
    /// For as long as it sounds.
    pub horn: Option<HornTone>,
    pub headlights_on: bool,
    pub wipers: WiperSpeed,
    pub cab_light_on: bool,
    /// For as long as the driver holds the button that acknowledges a closed signal.
    pub acknowledge: bool,
    /// The same, for the one that lets a train at a stand pass a closed signal, or start again after
    /// one.
    pub pass_closed_signal: bool,
}

impl DriverControls {
    /// The position of each control, under its common name.
    pub(super) fn positions(&self) -> [(&'static str, f64); 11] {
        let brake = match self.brake {
            BrakeHandle::Release => 0.0,
            BrakeHandle::Hold => 1.0,
            BrakeHandle::Apply => 2.0,
            BrakeHandle::Emergency => 3.0,
        };
        let direction = match self.reverser {
            Reverser::Reverse => 0.0,
            Reverser::Neutral => 1.0,
            Reverser::Forward => 2.0,
        };
        let horn = match self.horn {
            None => 0.0,
            Some(HornTone::Low) => 1.0,
            Some(HornTone::High) => 2.0,
        };
        let wipers = match self.wipers {
            WiperSpeed::Off => 0.0,
            WiperSpeed::Slow => 1.0,
            WiperSpeed::Fast => 2.0,
        };
        [
            (controls::POWER, self.power),
            (controls::AIR_BRAKE, brake),
            (controls::DIRECTION, direction),
            (controls::PANTOGRAPH, f64::from(self.pantograph_raised)),
            (controls::LINE_BREAKER, f64::from(self.line_breaker_closed)),
            (controls::HORN, horn),
            (controls::HEADLIGHTS, f64::from(self.headlights_on)),
            (controls::WIPERS, wipers),
            (controls::CAB_LIGHT, f64::from(self.cab_light_on)),
            (controls::ACKNOWLEDGE, f64::from(self.acknowledge)),
            (
                controls::PASS_CLOSED_SIGNAL,
                f64::from(self.pass_closed_signal),
            ),
        ]
    }

    /// A control that is missing keeps its default.
    pub(super) fn from_positions(position: impl Fn(&str) -> Option<f64>) -> Self {
        let is_on = |name| position(name) == Some(1.0);
        Self {
            power: position(controls::POWER).unwrap_or_default(),
            brake: match position(controls::AIR_BRAKE) {
                Some(1.0) => BrakeHandle::Hold,
                Some(2.0) => BrakeHandle::Apply,
                Some(3.0) => BrakeHandle::Emergency,
                _ => BrakeHandle::Release,
            },
            reverser: position(controls::DIRECTION)
                .map_or(Reverser::Neutral, Reverser::from_position),
            pantograph_raised: is_on(controls::PANTOGRAPH),
            line_breaker_closed: is_on(controls::LINE_BREAKER),
            horn: match position(controls::HORN) {
                Some(1.0) => Some(HornTone::Low),
                Some(2.0) => Some(HornTone::High),
                _ => None,
            },
            headlights_on: is_on(controls::HEADLIGHTS),
            wipers: position(controls::WIPERS).map_or(WiperSpeed::Off, WiperSpeed::from_position),
            cab_light_on: is_on(controls::CAB_LIGHT),
            acknowledge: is_on(controls::ACKNOWLEDGE),
            pass_closed_signal: is_on(controls::PASS_CLOSED_SIGNAL),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WiperSpeed {
    #[default]
    Off,
    Slow,
    Fast,
}

impl WiperSpeed {
    pub(super) fn from_position(position: f64) -> Self {
        match position {
            1.0 => Self::Slow,
            2.0 => Self::Fast,
            _ => Self::Off,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HornTone {
    Low,
    High,
}

/// Raises or lowers the pressure of the brake pipe for as long as it is held in a position.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BrakeHandle {
    #[default]
    Release,
    Hold,
    Apply,
    Emergency,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reverser {
    /// In the direction of travel.
    Forward,
    #[default]
    Neutral,
    Reverse,
}

impl Reverser {
    pub(super) fn from_position(position: f64) -> Self {
        match position {
            0.0 => Self::Reverse,
            2.0 => Self::Forward,
            _ => Self::Neutral,
        }
    }
}
