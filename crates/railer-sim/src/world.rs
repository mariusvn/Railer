//! Everything the simulation knows. Modules read and change it, and never call one another.

use std::collections::BTreeMap;

use crate::format::track::NodeId;
use crate::modules::MODULES;
use crate::track::Track;
use crate::train::{Train, TrainId};

pub const STEP_SECONDS: f64 = 0.01;
/// Of dry rails, at rest.
const DRY_RAIL_ADHESION: f64 = 0.33;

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
    /// Friction between wheels and rails at rest, as a share of the weight.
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
