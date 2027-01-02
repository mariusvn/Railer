//! Choices that look random, and are the same each time the same question is asked.

/// Spreads its input over every bit: SplitMix64, by Steele, Lea and Flood.
fn mixed(value: u64) -> u64 {
    let value = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

/// A number that depends on all those given.
pub fn roll(question: &[u64]) -> u64 {
    question.iter().fold(0, |seed, part| mixed(seed ^ part))
}

/// From 0 to 1, without it.
pub fn share(question: &[u64]) -> f64 {
    (roll(question) >> 11) as f64 / (1_u64 << 53) as f64
}

pub fn between(question: &[u64], low: f64, high: f64) -> f64 {
    low + (high - low) * share(question)
}

/// Below `count`, which must not be 0.
pub fn pick(question: &[u64], count: usize) -> usize {
    (share(question) * count as f64) as usize
}
