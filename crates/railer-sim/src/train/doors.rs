use serde::{Deserialize, Serialize};

use crate::format::ensure_positive;
use crate::format::track::Side;
use crate::world::STEP_SECONDS;

/// All the doors of one side move together.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DoorSettings {
    pub opening_seconds: f64,
    pub closing_seconds: f64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub enum DoorState {
    /// And locked.
    Closed,
    Opening,
    Open,
    Closing,
}

/// The two sides of a vehicle.
pub struct Doors {
    settings: DoorSettings,
    left: DoorLeaves,
    right: DoorLeaves,
}

#[derive(Clone, Copy, Default)]
struct DoorLeaves {
    is_asked_open: bool,
    /// From 0, closed and locked, to 1.
    openness: f64,
}

impl DoorSettings {
    pub(crate) fn validate(&self) -> anyhow::Result<()> {
        ensure_positive("opening_seconds", self.opening_seconds)?;
        ensure_positive("closing_seconds", self.closing_seconds)
    }
}

impl Doors {
    pub(super) fn new(settings: DoorSettings) -> Self {
        Self {
            settings,
            left: DoorLeaves::default(),
            right: DoorLeaves::default(),
        }
    }

    pub fn state(&self, side: Side) -> DoorState {
        let leaves = match side {
            Side::Left => self.left,
            Side::Right => self.right,
        };
        match leaves.is_asked_open {
            true if leaves.openness >= 1.0 => DoorState::Open,
            true => DoorState::Opening,
            false if leaves.openness <= 0.0 => DoorState::Closed,
            false => DoorState::Closing,
        }
    }

    /// From 0, closed and locked, to 1.
    pub fn openness(&self, side: Side) -> f64 {
        match side {
            Side::Left => self.left.openness,
            Side::Right => self.right.openness,
        }
    }

    /// From 0 to 2.
    pub(crate) fn moving_sides(&self) -> u8 {
        [Side::Left, Side::Right]
            .into_iter()
            .map(|side| {
                u8::from(matches!(
                    self.state(side),
                    DoorState::Opening | DoorState::Closing
                ))
            })
            .sum()
    }

    pub(super) fn ask(&mut self, side: Side, is_open: bool) {
        match side {
            Side::Left => self.left.is_asked_open = is_open,
            Side::Right => self.right.is_asked_open = is_open,
        }
    }

    pub(crate) fn step(&mut self) {
        for leaves in [&mut self.left, &mut self.right] {
            let change = if leaves.is_asked_open {
                STEP_SECONDS / self.settings.opening_seconds
            } else {
                -STEP_SECONDS / self.settings.closing_seconds
            };
            leaves.openness = (leaves.openness + change).clamp(0.0, 1.0);
        }
    }
}
