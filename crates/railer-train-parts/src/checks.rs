//! Checks of the settings of a vehicle, and what several parts compute.

use anyhow::ensure;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Binary, so that every number comes back bit for bit, infinities included.
pub fn to_saved_bytes(state: &impl Serialize) -> Option<Vec<u8>> {
    postcard::to_allocvec(state).ok()
}

pub fn from_saved_bytes<State: DeserializeOwned>(bytes: &[u8]) -> Result<State, String> {
    match postcard::take_from_bytes(bytes) {
        Ok((state, [])) => Ok(state),
        Ok(_) => Err("the saved state is longer than expected".to_owned()),
        Err(error) => Err(format!("unreadable saved state: {error}")),
    }
}

pub fn ensure_not_negative(name: &str, value: f64) -> anyhow::Result<()> {
    ensure!(
        value.is_finite() && value >= 0.0,
        "{name}: expected 0 or a number above it, got {value}"
    );
    Ok(())
}

pub fn ensure_positive(name: &str, value: f64) -> anyhow::Result<()> {
    ensure!(
        value.is_finite() && value > 0.0,
        "{name}: expected a number above 0, got {value}"
    );
    Ok(())
}

/// Moves a value towards its target by at most `largest_change`.
pub fn approach(value: f64, target: f64, largest_change: f64) -> f64 {
    value + (target - value).clamp(-largest_change, largest_change)
}
