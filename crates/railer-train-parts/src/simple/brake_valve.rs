//! The driver's brake valve, and the emergency valve of the safety systems: they set the pressure
//! asked of the brake pipe.

use railer_train::names::pipes::{FULL_SERVICE_PIPE_BAR, RELEASED_PIPE_BAR};

use super::Brake;
use crate::checks::approach;

/// Calibrated on the full service stops of docs/vehicles/z27500.md.
const APPLICATION_BAR_PER_SECOND: f64 = 0.25;
/// Estimated, like the emergency rate.
const RELEASE_BAR_PER_SECOND: f64 = 0.5;
const EMERGENCY_BAR_PER_SECOND: f64 = 5.0;
/// Metres per second.
pub const PRESSURE_WAVE_SPEED: f64 = 250.0;

/// The equalising reservoir one step later.
pub fn next_reservoir_bar(reservoir_bar: f64, brake: Brake, step_seconds: f64) -> f64 {
    let (target_bar, bar_per_second) = match brake {
        Brake::Release => (RELEASED_PIPE_BAR, RELEASE_BAR_PER_SECOND),
        Brake::Hold => (reservoir_bar, 0.0),
        // After an emergency the pressure is already lower, and must not rise.
        Brake::Apply => (
            reservoir_bar.min(FULL_SERVICE_PIPE_BAR),
            APPLICATION_BAR_PER_SECOND,
        ),
        Brake::Emergency => (0.0, EMERGENCY_BAR_PER_SECOND),
    };
    approach(reservoir_bar, target_bar, bar_per_second * step_seconds)
}
