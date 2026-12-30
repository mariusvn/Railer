//! The times of a trip, worked out before it starts.

use crate::format::track::PlatformId;
use crate::track::PathPlatform;
use crate::trip::Trip;
use serde::{Deserialize, Serialize};

/// Average up to speed, in m/s². Estimated.
const ACCELERATION: f64 = 0.4;
/// In m/s². Estimated.
pub(crate) const BRAKING: f64 = 0.5;
/// At each intermediate stop. Estimated.
pub(crate) const DWELL_SECONDS: f64 = 60.0;
/// Added to the running time. Estimated.
const RUNNING_MARGIN: f64 = 1.05;

pub struct RunningSettings {
    pub maximum_speed_kilometres_per_hour: f64,
    pub train_length: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct PlatformTime {
    pub platform: PlatformId,
    /// Seconds after the departure; when the train stops, its arrival.
    pub arrival_seconds: f64,
    /// Equal to the arrival when it does not stop.
    pub departure_seconds: f64,
    pub is_stop: bool,
}

/// The stops and the platforms ahead of a train, up to the last stop, the nearest first.
fn ahead(trip: &Trip, front_distance: f64) -> (Vec<&PathPlatform>, Vec<&PathPlatform>) {
    let stops: Vec<_> = trip
        .stops
        .iter()
        .filter(|stop| stop.start_distance > front_distance)
        .collect();
    let last_distance = stops.last().map_or(f64::INFINITY, |stop| stop.end_distance);
    let mut platforms: Vec<_> = trip
        .platforms
        .iter()
        .filter(|platform| {
            platform.start_distance > front_distance && platform.end_distance <= last_distance
        })
        .collect();
    platforms.sort_by(|a, b| a.end_distance.total_cmp(&b.end_distance));
    (stops, platforms)
}

/// Between two points, where the speed limit is constant.
#[derive(Clone, Deserialize, Serialize)]
struct Stretch {
    start_distance: f64,
    end_distance: f64,
    entry_speed: f64,
    exit_speed: f64,
    peak_speed: f64,
    /// Running time from the start of the trip to the start of the stretch, dwell times excluded.
    start_seconds: f64,
    /// Margin included.
    seconds: f64,
}

impl Stretch {
    fn seconds_at(&self, distance: f64) -> f64 {
        let (entry, exit, peak) = (self.entry_speed, self.exit_speed, self.peak_speed);
        let travelled = distance - self.start_distance;
        let remaining = self.end_distance - distance;
        let accelerating_length = (peak * peak - entry * entry) / (2.0 * ACCELERATION);
        let braking_length = (peak * peak - exit * exit) / (2.0 * BRAKING);
        let seconds = if travelled <= accelerating_length {
            ((entry * entry + 2.0 * ACCELERATION * travelled).sqrt() - entry) / ACCELERATION
        } else if remaining >= braking_length {
            (peak - entry) / ACCELERATION + (travelled - accelerating_length) / peak
        } else {
            let speed = (exit * exit + 2.0 * BRAKING * remaining).sqrt();
            return self.start_seconds + self.seconds - (speed - exit) / BRAKING * RUNNING_MARGIN;
        };
        self.start_seconds + seconds * RUNNING_MARGIN
    }
}

/// How a train runs from where it stands to its last stop, when nothing holds it.
#[derive(Clone, Deserialize, Serialize)]
pub struct RunningProfile {
    stretches: Vec<Stretch>,
}

impl RunningProfile {
    pub fn new(trip: &Trip, front_distance: f64, settings: &RunningSettings) -> Self {
        let (stops, platforms) = ahead(trip, front_distance);
        let Some(end_distance) = platforms
            .last()
            .map(|platform| platform.end_distance)
            .into_iter()
            .chain(stops.last().map(|stop| stop.end_distance))
            .max_by(f64::total_cmp)
        else {
            return Self {
                stretches: Vec::new(),
            };
        };

        // A limit holds from the moment the front enters it until the rear has left it.
        let limits: Vec<(f64, f64, f64)> = trip
            .speed_limits
            .iter()
            .filter_map(|section| {
                let end = section.end_distance + settings.train_length;
                section
                    .value
                    .map(|limit| (section.start_distance, end, limit))
            })
            .collect();

        // Between two consecutive points the limit is constant, so each stretch is solved exactly.
        let mut points: Vec<f64> = limits
            .iter()
            .flat_map(|&(start, end, _)| [start, end])
            .chain(platforms.iter().map(|platform| platform.end_distance))
            .filter(|&point| point > front_distance && point < end_distance)
            .chain([front_distance, end_distance])
            .collect();
        points.sort_by(f64::total_cmp);
        points.dedup();

        let maximum_speeds: Vec<f64> = points
            .windows(2)
            .map(|stretch| {
                let middle = (stretch[0] + stretch[1]) / 2.0;
                limits
                    .iter()
                    .filter(|&&(start, end, _)| start <= middle && middle < end)
                    .fold(
                        settings.maximum_speed_kilometres_per_hour,
                        |lowest, limit| lowest.min(limit.2),
                    )
                    / 3.6
            })
            .collect();

        let is_stop_at = |point: f64| stops.iter().any(|stop| stop.end_distance == point);
        let mut speeds: Vec<f64> = (0..points.len())
            .map(|index| {
                if index == 0 || is_stop_at(points[index]) {
                    return 0.0;
                }
                let after = maximum_speeds.get(index).copied().unwrap_or(f64::INFINITY);
                maximum_speeds[index - 1].min(after)
            })
            .collect();
        for index in 1..points.len() {
            let length = points[index] - points[index - 1];
            let reachable = (speeds[index - 1].powi(2) + 2.0 * ACCELERATION * length).sqrt();
            speeds[index] = speeds[index].min(reachable);
        }
        for index in (0..points.len() - 1).rev() {
            let length = points[index + 1] - points[index];
            let brakeable = (speeds[index + 1].powi(2) + 2.0 * BRAKING * length).sqrt();
            speeds[index] = speeds[index].min(brakeable);
        }

        let mut stretches = Vec::with_capacity(points.len().saturating_sub(1));
        let mut start_seconds = 0.0;
        for index in 1..points.len() {
            let length = points[index] - points[index - 1];
            let (entry, exit) = (speeds[index - 1], speeds[index]);
            let peak = ((2.0 * ACCELERATION * BRAKING * length
                + BRAKING * entry * entry
                + ACCELERATION * exit * exit)
                / (ACCELERATION + BRAKING))
                .sqrt()
                .min(maximum_speeds[index - 1]);
            let cruise_length = length
                - (peak * peak - entry * entry) / (2.0 * ACCELERATION)
                - (peak * peak - exit * exit) / (2.0 * BRAKING);
            let running_seconds = (peak - entry) / ACCELERATION
                + (peak - exit) / BRAKING
                + cruise_length.max(0.0) / peak;
            let seconds = running_seconds * RUNNING_MARGIN;
            stretches.push(Stretch {
                start_distance: points[index - 1],
                end_distance: points[index],
                entry_speed: entry,
                exit_speed: exit,
                peak_speed: peak,
                start_seconds,
                seconds,
            });
            start_seconds += seconds;
        }
        Self { stretches }
    }

    /// Running time from the start to a distance along the path, without the dwell times.
    pub fn seconds_at(&self, distance: f64) -> f64 {
        let index = self
            .stretches
            .partition_point(|stretch| stretch.end_distance < distance);
        match self.stretches.get(index) {
            Some(stretch) => stretch.seconds_at(distance.max(stretch.start_distance)),
            None => self
                .stretches
                .last()
                .map_or(0.0, |last| last.start_seconds + last.seconds),
        }
    }
}

/// One per platform met from the front of the train on, in order, up to the last stop. The one the
/// train stands at is not among them, even when its front is far from the end.
pub fn plan(trip: &Trip, front_distance: f64, settings: &RunningSettings) -> Vec<PlatformTime> {
    let (stops, platforms) = ahead(trip, front_distance);
    let profile = RunningProfile::new(trip, front_distance, settings);
    let mut times = Vec::with_capacity(platforms.len());
    let mut remaining_platforms = platforms.into_iter().peekable();
    let mut seconds = 0.0;
    for (index, stretch) in profile.stretches.iter().enumerate() {
        seconds += stretch.seconds;

        let arrival_seconds = seconds;
        let is_stop = stops
            .iter()
            .any(|stop| stop.end_distance == stretch.end_distance);
        if is_stop && index < profile.stretches.len() - 1 {
            seconds += DWELL_SECONDS;
        }
        while let Some(platform) =
            remaining_platforms.next_if(|platform| platform.end_distance <= stretch.end_distance)
        {
            times.push(PlatformTime {
                platform: platform.platform,
                arrival_seconds,
                departure_seconds: seconds,
                is_stop,
            });
        }
    }
    times
}

#[cfg(test)]
mod tests {
    use std::path::Path as FilePath;

    use super::*;
    use crate::format::read_file;
    use crate::track::Track;
    use crate::trip::PlatformCall;

    #[test]
    fn a_stop_on_the_way_costs_time() {
        let track_file = FilePath::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../content/routes/vic_mireval_sete/track.ron");
        let track = Track::new(&read_file(&track_file).unwrap()).unwrap();
        let settings = RunningSettings {
            maximum_speed_kilometres_per_hour: 160.0,
            train_length: 72.8,
        };
        let times = |stops_at_frontignan: bool| {
            // From Vic-Mireval, by Frontignan, to whichever track of Sète the line leads to.
            let trip = [5, 6, 7, 8]
                .into_iter()
                .find_map(|sete| {
                    let calls = [(2, true), (3, stops_at_frontignan), (sete, true)].map(
                        |(platform, is_stop)| PlatformCall {
                            platform: PlatformId(platform),
                            is_stop,
                        },
                    );
                    Trip::find(&track, &calls, settings.train_length).ok()
                })
                .unwrap();
            plan(&trip, trip.start_distance().unwrap(), &settings)
        };

        let (with_stop, without_stop) = (times(true), times(false));
        assert!(with_stop.is_sorted_by(|a, b| a.departure_seconds < b.arrival_seconds));
        let duration = |times: &[PlatformTime]| times.last().unwrap().arrival_seconds;
        assert!(duration(&with_stop) - duration(&without_stop) > DWELL_SECONDS + 10.0);
        for times in [&with_stop, &without_stop] {
            assert!(
                (360.0..900.0).contains(&duration(times)),
                "{}",
                duration(times)
            );
        }
    }
}
