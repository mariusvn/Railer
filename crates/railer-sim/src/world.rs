//! Everything the simulation knows. Modules read and change it, and never call one another.

use std::collections::BTreeMap;

use crate::format::signalling::{AspectIndex, SignallingFile};
use crate::format::track::{NodeId, SignId, SignalId};
use crate::level_crossing::LevelCrossing;
use crate::modules::MODULES;
use crate::signals::{Signalling, SwitchPosition};
use crate::track::Track;
use crate::train::{Train, TrainId};

pub const STEP_SECONDS: f64 = 0.01;
/// Of dry rails, at rest.
pub const DRY_RAIL_ADHESION: f64 = 0.33;

/// Share of the weight that the rails can take at this speed, in metres per second. The curve of
/// docs/vehicles/z27500.md, section 4.
pub fn adhesion_at(rail_adhesion: f64, speed: f64) -> f64 {
    let kilometres_per_hour = speed.abs() * 3.6;
    rail_adhesion * (8.0 + 0.1 * kilometres_per_hour) / (8.0 + 0.2 * kilometres_per_hour)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// Axles are counted from the front of the train, starting at 0.
    AxleCrossedNode {
        train: TrainId,
        axle: usize,
        node: NodeId,
    },
    /// The front axle of a train that moves forward passed a signal facing it. Only with signalling
    /// rules.
    SignalPassed {
        train: TrainId,
        signal: SignalId,
        /// As the axle met it, before the signal closed behind it.
        aspect: AspectIndex,
    },
    /// The same for a sign, with or without signalling rules.
    SignPassed { train: TrainId, sign: SignId },
    /// It has just reached this position.
    SwitchMoved {
        node: NodeId,
        position: SwitchPosition,
    },
    /// The way of a train is locked from this signal on.
    RouteSet { train: TrainId, signal: SignalId },
}

pub struct World {
    pub track: Track,
    pub trains: BTreeMap<TrainId, Train>,
    pub signalling: Signalling,
    /// Added from outside: they come from the scenery.
    pub level_crossings: Vec<LevelCrossing>,
    /// Friction between wheels and rails at rest, as a share of the weight. Set from outside, before
    /// a step.
    pub rail_adhesion: f64,
    /// Of the overhead line, over every track. Set from outside, before a step.
    // shortcut: every track is electrified, until routes describe their overhead line.
    pub line_voltage_volts: f64,
    /// Sent during the current step, in order.
    pub events: Vec<Event>,
}

impl World {
    /// Signals show nothing, and no switch moves.
    pub fn new(track: Track) -> Self {
        let signalling = Signalling::new(&track, None);
        Self::with(track, signalling)
    }

    pub fn with_signalling(track: Track, rules: SignallingFile) -> Self {
        let signalling = Signalling::new(&track, Some(rules));
        Self::with(track, signalling)
    }

    fn with(track: Track, signalling: Signalling) -> Self {
        Self {
            track,
            signalling,
            level_crossings: Vec::new(),
            trains: BTreeMap::new(),
            rail_adhesion: DRY_RAIL_ADHESION,
            line_voltage_volts: 1500.0,
            events: Vec::new(),
        }
    }

    /// Advances by `STEP_SECONDS`. Modules always run in the same order, so the same situation
    /// always gives the same result.
    pub fn step(&mut self) {
        self.events.clear();
        for module in MODULES {
            module(self);
        }
    }
}
