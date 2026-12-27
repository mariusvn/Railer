//! Everything the simulation knows. Modules read and change it, and never call one another.

use std::collections::BTreeMap;

use crate::format::track::NodeId;
use crate::modules::MODULES;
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
}

pub struct World {
    pub track: Track,
    pub trains: BTreeMap<TrainId, Train>,
    /// Friction between wheels and rails at rest, as a share of the weight. Set from outside, before
    /// a step.
    pub rail_adhesion: f64,
    /// Sent during the current step, in order.
    pub events: Vec<Event>,
}

impl World {
    pub fn new(track: Track) -> Self {
        Self {
            track,
            trains: BTreeMap::new(),
            rail_adhesion: DRY_RAIL_ADHESION,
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
