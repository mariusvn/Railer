use serde::{Deserialize, Serialize};

/// What the driver does, applied to every vehicle of the train.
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

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WiperSpeed {
    #[default]
    Off,
    Slow,
    Fast,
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
    /// Along the path.
    Forward,
    #[default]
    Neutral,
    Reverse,
}
