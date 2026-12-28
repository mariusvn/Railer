use serde::{Deserialize, Deserializer, Serialize};

/// What the track tells a train that passes. Distances start at the front of the train.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub enum TracksideMessage {
    /// From the contact ramp between the rails, at a signal that is repeated in the cab.
    Crocodile {
        is_signal_closed: bool,
    },
    SignalBalises(SignalBalises),
    SpeedBalises(SpeedZone),
}

/// Speeds are in kilometres per hour.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct SignalBalises {
    /// Missing on an open signal.
    pub stop: Option<StopRule>,
    /// Through the switches after the signal.
    pub speed_zone: Option<SpeedZone>,
    /// Missing at the end of the signalled track.
    pub next: Option<NextSignalBalises>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct NextSignalBalises {
    pub distance: f64,
    /// Before the signal, on average.
    pub rise_per_metre: f64,
    /// To have at this signal.
    pub kilometres_per_hour: Option<f64>,
    /// To keep up to this signal when it may be closed.
    pub approach_kilometres_per_hour: Option<f64>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct SpeedZone {
    pub kilometres_per_hour: f64,
    /// Zero or less when the zone starts here.
    pub start_distance: f64,
    /// JSON has no infinity: a zone without end arrives as `null`.
    #[serde(deserialize_with = "infinite_if_null")]
    pub end_distance: f64,
    /// Before the zone, on average.
    pub rise_per_metre: f64,
}

fn infinite_if_null<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
    Ok(Option::deserialize(deserializer)?.unwrap_or(f64::INFINITY))
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum StopRule {
    /// Never pass it without an order.
    Absolute,
    /// Stop, then go on slowly enough to stop before anything seen on the track.
    ThenOnSight,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
pub enum CabLamp {
    #[default]
    Off,
    Steady,
    Flashing,
}
