//! Parts that move without any effect on the train: only the image needs them.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::WiperSpeed;
use crate::world::STEP_SECONDS;

// Estimated, like the other durations of this file.
/// There and back.
const SLOW_WIPER_CYCLE_SECONDS: f64 = 1.8;
const FAST_WIPER_CYCLE_SECONDS: f64 = 1.1;
/// Slices of the sweep of the wipers, from where they are parked to the other side.
pub const WIPER_PLACE_COUNT: usize = 64;

/// Each one from 0, at rest, to 1.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct PartPositions {
    pub left_doors: f64,
    pub right_doors: f64,
    /// Up to the contact wire.
    pub pantograph: f64,
    pub wipers: f64,
    pub rear_wipers: f64,
}

/// What a vehicle publishes about its moving parts. Missing keeps the part where it is.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PublishedParts {
    pub left_doors: Option<f64>,
    pub right_doors: Option<f64>,
    /// Of the pantograph.
    pub pantograph: Option<f64>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct MovingParts {
    pub(crate) is_rear_cab_active: bool,
    previous: PartPositions,
    current: PartPositions,
    /// Share of the current cycle.
    wiper_phase: f64,
    seconds: f64,
    /// When the wipers last went over each slice of their sweep, on the clock of `seconds`.
    #[serde(serialize_with = "write_places", deserialize_with = "read_places")]
    wiped_at: [f64; WIPER_PLACE_COUNT],
}

/// serde only knows arrays of up to 32.
pub(crate) fn write_places<S: Serializer, const COUNT: usize>(
    places: &[f64; COUNT],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    places.as_slice().serialize(serializer)
}

pub(crate) fn read_places<'de, D: Deserializer<'de>, const COUNT: usize>(
    deserializer: D,
) -> Result<[f64; COUNT], D::Error> {
    Vec::deserialize(deserializer)?
        .try_into()
        .map_err(|_| D::Error::custom("wrong number of values"))
}

impl Default for MovingParts {
    fn default() -> Self {
        Self {
            is_rear_cab_active: false,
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
        published: PublishedParts,
        wipers: WiperSpeed,
        is_leading_vehicle: bool,
    ) {
        self.previous = self.current;
        self.copy(published);

        self.seconds += STEP_SECONDS;
        // Wipers that are switched off finish their cycle.
        let is_wiping = wipers != WiperSpeed::Off && is_leading_vehicle;
        let is_moving = is_wiping || self.wiper_phase > 0.0;
        if is_moving {
            self.wiper_phase += STEP_SECONDS
                / match wipers {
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

    /// Straight to where the parts are, for a train that was just placed.
    pub(super) fn settle(&mut self, published: PublishedParts) {
        self.copy(published);
        self.previous = self.current;
    }

    fn copy(&mut self, published: PublishedParts) {
        let current = &mut self.current;
        current.left_doors = published.left_doors.unwrap_or(current.left_doors);
        current.right_doors = published.right_doors.unwrap_or(current.right_doors);
        current.pantograph = published.pantograph.unwrap_or(current.pantograph);
    }

    /// `progress` goes from 0, the previous step, to 1, the current one.
    pub fn interpolated(&self, progress: f64) -> PartPositions {
        let between = |part: fn(&PartPositions) -> f64| {
            let (previous, current) = (part(&self.previous), part(&self.current));
            previous + (current - previous) * progress
        };
        let wipers = between(|parts| parts.wipers);
        let (wipers, rear_wipers) = if self.is_rear_cab_active {
            (0.0, wipers)
        } else {
            (wipers, 0.0)
        };
        PartPositions {
            left_doors: between(|parts| parts.left_doors),
            right_doors: between(|parts| parts.right_doors),
            pantograph: between(|parts| parts.pantograph),
            wipers,
            rear_wipers,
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
            for _ in 0..(seconds / STEP_SECONDS).round() as usize {
                parts.step(PublishedParts::default(), wipers, true);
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
