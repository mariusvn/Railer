//! Cars on the roads near the track: they drive on the right, follow each other, give way at junctions
//! and stop at level crossings.
//!
//! Everything is deterministic: the same seed and the same steps give the same cars. Nothing is drawn
//! here.
//!
//! Left out: overtaking, several lanes in one direction, traffic lights, roundabouts and road signs,
//! and any reaction to the train away from level crossings. Narrow, one lane and gravel roads carry no
//! traffic. A junction lets one car through at a time.

mod cars;
mod network;

pub use cars::{ACTIVE_RANGE, CAR_STEP_SECONDS, CarKind, CarView, Conditions, RoadTraffic};
pub use network::{CrossingPlace, RoadNetwork};

/// Share of the traffic of the busiest hour at each hour of the day.
const DENSITY_BY_HOUR: [(f64, f64); 13] = [
    (0.0, 0.08),
    (3.0, 0.03),
    (5.0, 0.12),
    (6.0, 0.35),
    (8.0, 1.0),
    (9.5, 0.6),
    (12.0, 0.7),
    (14.0, 0.55),
    (16.0, 0.75),
    (17.5, 1.0),
    (19.0, 0.7),
    (21.0, 0.35),
    (24.0, 0.08),
];

/// How busy the roads are, from 0 to 1. `clock_seconds` counts from any midnight.
pub fn density_at(clock_seconds: f64) -> f64 {
    let hour = (clock_seconds / 3600.0).rem_euclid(24.0);
    DENSITY_BY_HOUR
        .windows(2)
        .find(|pair| hour <= pair[1].0)
        .map_or(DENSITY_BY_HOUR[0].1, |pair| {
            let [(from, low), (to, high)] = [pair[0], pair[1]];
            low + (high - low) * ((hour - from) / (to - from))
        })
}
