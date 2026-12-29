//! How sound travels from a source to the listener.

use glam::{DQuat, DVec3};

/// Metres per second, in air at 20 °C.
pub const SPEED_OF_SOUND: f64 = 343.0;
/// Metres. The levels of the sound files are those heard at this distance.
const REFERENCE_DISTANCE: f64 = 5.0;
/// Closer than this, a wheel or a horn is no longer a point.
const NEAREST_DISTANCE: f64 = 3.0;
/// Of ISO 9613-1 at 20 °C and 70% humidity: loss in decibels per metre at 4 kHz, and how it grows
/// with the frequency.
const AIR_LOSS_AT_4_KILOHERTZ: f64 = 0.023;
const AIR_LOSS_EXPONENT: f64 = 1.74;
/// The loss of a low-pass filter at its cutoff frequency, in decibels.
const CUTOFF_LOSS: f64 = 3.0;
pub const HIGHEST_CUTOFF: f64 = 20_000.0;
const LOWEST_CUTOFF: f64 = 300.0;
/// A free camera can fly faster than sound.
const DOPPLER_RANGE: (f64, f64) = (0.5, 2.0);

pub struct Ear {
    pub position: DVec3,
    /// X right, Y up, -Z forward.
    pub orientation: DQuat,
    /// Unknown just after the camera jumped.
    pub velocity: Option<DVec3>,
}

pub struct HeardSource {
    /// In the axes of the listener.
    pub relative_position: DVec3,
    pub distance: f64,
    /// Factor on the pitch.
    pub doppler: f64,
}

impl Ear {
    pub fn hear(&self, position: DVec3, velocity: DVec3) -> HeardSource {
        let offset = position - self.position;
        let direction = offset.normalize_or_zero();
        let doppler = self.velocity.map_or(1.0, |ear_velocity| {
            let approach_speed = ear_velocity.dot(direction);
            let receding_speed = velocity.dot(direction);
            (SPEED_OF_SOUND + approach_speed) / (SPEED_OF_SOUND + receding_speed)
        });
        HeardSource {
            relative_position: self.orientation.inverse() * offset,
            distance: offset.length(),
            doppler: doppler.clamp(DOPPLER_RANGE.0, DOPPLER_RANGE.1),
        }
    }
}

/// Amplitude in free field: 6 dB less each time the distance doubles.
pub fn distance_gain(distance: f64) -> f64 {
    REFERENCE_DISTANCE / distance.max(NEAREST_DISTANCE)
}

/// In hertz, of the low-pass filter closest to what the air absorbs over this distance.
pub fn air_cutoff(distance: f64) -> f64 {
    let loss_at_4_kilohertz = AIR_LOSS_AT_4_KILOHERTZ * distance.max(NEAREST_DISTANCE);
    let cutoff = 4_000.0 * (CUTOFF_LOSS / loss_at_4_kilohertz).powf(1.0 / AIR_LOSS_EXPONENT);
    cutoff.clamp(LOWEST_CUTOFF, HIGHEST_CUTOFF)
}
