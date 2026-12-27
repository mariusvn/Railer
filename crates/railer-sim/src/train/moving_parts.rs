//! Parts that move without any effect on the train: only the image needs them.

use super::{Doors, DriverControls};
use crate::equipment::approach;
use crate::format::track::Side;
use crate::world::STEP_SECONDS;

// Estimated, like the other durations of this file.
const PANTOGRAPH_RISE_SECONDS: f64 = 6.0;
const PANTOGRAPH_LOWERING_SECONDS: f64 = 4.0;
/// There and back.
const WIPER_CYCLE_SECONDS: f64 = 1.6;

/// Each one from 0, at rest, to 1.
#[derive(Clone, Copy, Debug, Default)]
pub struct PartPositions {
    pub left_doors: f64,
    pub right_doors: f64,
    /// Up to the contact wire.
    pub pantograph: f64,
    pub wipers: f64,
}

#[derive(Default)]
pub struct MovingParts {
    previous: PartPositions,
    current: PartPositions,
    /// Share of the current cycle.
    wiper_phase: f64,
}

impl MovingParts {
    pub(crate) fn step(
        &mut self,
        controls: &DriverControls,
        doors: Option<&Doors>,
        is_leading_vehicle: bool,
    ) {
        self.previous = self.current;
        if let Some(doors) = doors {
            self.current.left_doors = doors.openness(Side::Left);
            self.current.right_doors = doors.openness(Side::Right);
        }

        let (target, travel_seconds) = if controls.pantograph_raised {
            (1.0, PANTOGRAPH_RISE_SECONDS)
        } else {
            (0.0, PANTOGRAPH_LOWERING_SECONDS)
        };
        let largest_change = STEP_SECONDS / travel_seconds;
        self.current.pantograph = approach(self.current.pantograph, target, largest_change);

        // Wipers that are switched off finish their cycle.
        let is_wiping = controls.wipers_on && is_leading_vehicle;
        if is_wiping || self.wiper_phase > 0.0 {
            self.wiper_phase += STEP_SECONDS / WIPER_CYCLE_SECONDS;
            if self.wiper_phase >= 1.0 {
                self.wiper_phase = if is_wiping {
                    self.wiper_phase - 1.0
                } else {
                    0.0
                };
            }
        }
        self.current.wipers = (1.0 - (self.wiper_phase * std::f64::consts::TAU).cos()) / 2.0;
    }

    /// Straight to where the controls lead, for a train that was just placed.
    pub(super) fn settle(&mut self, controls: &DriverControls) {
        self.current.pantograph = f64::from(controls.pantograph_raised);
        self.previous = self.current;
    }

    /// `progress` goes from 0, the previous step, to 1, the current one.
    pub fn interpolated(&self, progress: f64) -> PartPositions {
        let between = |part: fn(&PartPositions) -> f64| {
            let (previous, current) = (part(&self.previous), part(&self.current));
            previous + (current - previous) * progress
        };
        PartPositions {
            left_doors: between(|parts| parts.left_doors),
            right_doors: between(|parts| parts.right_doors),
            pantograph: between(|parts| parts.pantograph),
            wipers: between(|parts| parts.wipers),
        }
    }
}
