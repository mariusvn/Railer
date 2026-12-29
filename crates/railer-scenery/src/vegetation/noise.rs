//! Values that only depend on a place, so that a route always grows the same plants.

use glam::DVec2;

/// Well mixed bits, after SplitMix64.
pub fn hash(values: [i64; 4]) -> u64 {
    values
        .into_iter()
        .fold(0x9E37_79B9_7F4A_7C15_u64, |state, value| {
            let mut bits = (state ^ value as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
            bits = (bits ^ (bits >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            bits = (bits ^ (bits >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            bits ^ (bits >> 31)
        })
}

/// A new value, from 0 to 1 excluded, each time it is called.
pub struct RandomValues(u64);

impl RandomValues {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn draw(&mut self) -> f64 {
        self.0 = hash([self.0 as i64, 0, 0, 0]);
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }
}

/// Smooth noise from 0 to 1. `cell_size` is in metres.
pub fn smooth_noise(position: DVec2, cell_size: f64, seed: i64) -> f64 {
    let place = position / cell_size;
    let cell = place.floor();
    let progress = place - cell;
    let progress = progress * progress * (3.0 - 2.0 * progress);
    let corner = |east: i64, south: i64| {
        let bits = hash([cell.x as i64 + east, cell.y as i64 + south, seed, 0]);
        (bits >> 11) as f64 / (1_u64 << 53) as f64
    };
    let mix = |start: f64, end: f64, share: f64| start + (end - start) * share;
    let north = mix(corner(0, 0), corner(1, 0), progress.x);
    let south = mix(corner(0, 1), corner(1, 1), progress.x);
    mix(north, south, progress.y)
}
