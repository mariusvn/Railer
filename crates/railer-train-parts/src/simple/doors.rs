//! All the doors of one side move together.

use serde::{Deserialize, Serialize};

use crate::checks::ensure_positive;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DoorSettings {
    pub opening_seconds: f64,
    pub closing_seconds: f64,
}

impl DoorSettings {
    pub fn validate(&self) -> anyhow::Result<()> {
        ensure_positive("opening_seconds", self.opening_seconds)?;
        ensure_positive("closing_seconds", self.closing_seconds)
    }
}

/// What changes, for a saved game.
#[derive(Deserialize, Serialize)]
pub struct DoorsMemory {
    is_asked_open: [bool; 2],
    openness: [f64; 2],
}

/// The two sides of a vehicle, left first.
pub struct Doors {
    settings: DoorSettings,
    is_asked_open: [bool; 2],
    /// From 0, closed and locked, to 1.
    pub openness: [f64; 2],
}

impl Doors {
    pub fn new(settings: DoorSettings) -> Self {
        Self {
            settings,
            is_asked_open: [false; 2],
            openness: [0.0; 2],
        }
    }

    pub fn memory(&self) -> DoorsMemory {
        DoorsMemory {
            is_asked_open: self.is_asked_open,
            openness: self.openness,
        }
    }

    pub fn restore_memory(&mut self, memory: DoorsMemory) {
        self.is_asked_open = memory.is_asked_open;
        self.openness = memory.openness;
    }

    pub fn ask(&mut self, is_asked_open: [bool; 2]) {
        self.is_asked_open = is_asked_open;
    }

    /// From 0 to 2.
    pub fn moving_sides(&self) -> u8 {
        (0..2)
            .map(|side| {
                u8::from(if self.is_asked_open[side] {
                    self.openness[side] < 1.0
                } else {
                    self.openness[side] > 0.0
                })
            })
            .sum()
    }

    pub fn are_closed(&self) -> bool {
        (0..2).all(|side| !self.is_asked_open[side] && self.openness[side] <= 0.0)
    }

    pub fn step(&mut self, step_seconds: f64) {
        for (openness, is_asked_open) in self.openness.iter_mut().zip(self.is_asked_open) {
            let change = if is_asked_open {
                step_seconds / self.settings.opening_seconds
            } else {
                -step_seconds / self.settings.closing_seconds
            };
            *openness = (*openness + change).clamp(0.0, 1.0);
        }
    }
}
