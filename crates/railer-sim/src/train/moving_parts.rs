//! Parts that move without any effect on the train: only the image needs them.

use super::{Doors, DriverControls, WiperSpeed};
use crate::equipment::approach;
use crate::format::track::Side;
use crate::world::STEP_SECONDS;

// Estimated, like the other durations of this file.
const PANTOGRAPH_RISE_SECONDS: f64 = 6.0;
const PANTOGRAPH_LOWERING_SECONDS: f64 = 4.0;
/// There and back.
const SLOW_WIPER_CYCLE_SECONDS: f64 = 1.8;
const FAST_WIPER_CYCLE_SECONDS: f64 = 1.1;
/// Slices of the sweep of the wipers, from where they are parked to the other side.
pub const WIPER_PLACE_COUNT: usize = 64;

/// Each one from 0, at rest, to 1.
#[derive(Clone, Copy, Debug, Default)]
pub struct PartPositions {
    pub left_doors: f64,
    pub right_doors: f64,
    /// Up to the contact wire.
    pub pantograph: f64,
    pub wipers: f64,
}

pub struct MovingParts {
    previous: PartPositions,
    current: PartPositions,
    /// Share of the current cycle.
    wiper_phase: f64,
    seconds: f64,
    /// When the wipers last went over each slice of their sweep, on the clock of `seconds`.
    wiped_at: [f64; WIPER_PLACE_COUNT],
}

impl Default for MovingParts {
    fn default() -> Self {
        Self {
            previous: PartPositions::default(),
            current: PartPositions::default(),
            wiper_phase: 0.0,
            seconds: 0.0,
            wiped_at: [f64::NEG_INFINITY; WIPER_PLACE_COUNT],
        }
    }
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

        self.seconds += STEP_SECONDS;
        // Wipers that are switched off finish their cycle.
        let is_wiping = controls.wipers != WiperSpeed::Off && is_leading_vehicle;
        let is_moving = is_wiping || self.wiper_phase > 0.0;
        if is_moving {
            self.wiper_phase += STEP_SECONDS
                / match controls.wipers {
                    WiperSpeed::Off | WiperSpeed::Slow => SLOW_WIPER_CYCLE_SECONDS,
                    WiperSpeed::Fast => FAST_WIPER_CYCLE_SECONDS,
                };
            if self.wiper_phase >= 1.0 {
                self.wiper_phase = if is_wiping {
                    self.wiper_phase - 1.0
                } else {
                    0.0
                };
            }
        }
        self.current.wipers = (1.0 - (self.wiper_phase * std::f64::consts::TAU).cos()) / 2.0;
        if is_moving {
            let place_of = |position: f64| {
                ((position * WIPER_PLACE_COUNT as f64) as usize).min(WIPER_PLACE_COUNT - 1)
            };
            let (before, after) = (
                place_of(self.previous.wipers),
                place_of(self.current.wipers),
            );
            self.wiped_at[before.min(after)..=before.max(after)].fill(self.seconds);
        }
    }

    /// Share of the current cycle, there and back: they turn round at 0.5 and at 1. Zero when parked.
    pub fn wiper_phase(&self) -> f64 {
        self.wiper_phase
    }

    /// Sweeps per second, never negative.
    pub fn wiper_speed(&self) -> f64 {
        (self.current.wipers - self.previous.wipers).abs() / STEP_SECONDS
    }

    /// For each slice of the sweep of the wipers. Infinite where they never went.
    pub fn seconds_since_wiped(&self) -> [f64; WIPER_PLACE_COUNT] {
        self.wiped_at.map(|wiped_at| self.seconds - wiped_at)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wipers_leave_no_gap_and_park_when_switched_off() {
        let mut parts = MovingParts::default();
        let mut run = |wipers, seconds: f64| {
            let controls = DriverControls {
                wipers,
                ..Default::default()
            };
            for _ in 0..(seconds / STEP_SECONDS).round() as usize {
                parts.step(&controls, None, true);
            }
            (parts.current.wipers, parts.seconds_since_wiped())
        };
        let (_, never_wiped) = run(WiperSpeed::Off, 1.0);
        assert!(never_wiped.iter().all(|seconds| seconds.is_infinite()));

        for (speed, cycle_seconds) in [
            (WiperSpeed::Slow, SLOW_WIPER_CYCLE_SECONDS),
            (WiperSpeed::Fast, FAST_WIPER_CYCLE_SECONDS),
        ] {
            let (_, wiped) = run(speed, 10.0);
            assert!(wiped.iter().all(|seconds| *seconds <= cycle_seconds));
        }

        let (position, wiped) = run(WiperSpeed::Off, 30.0);
        assert_eq!(position, 0.0);
        assert!(wiped.iter().all(|seconds| *seconds > 25.0));
    }
}
