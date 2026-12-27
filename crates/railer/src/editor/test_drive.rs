//! Drives on the route as it is in the editor, saved or not.

use anyhow::{Context, ensure};
use railer_sim::format::track::{PlatformId, SegmentId};
use railer_sim::track::{Direction, Path, Track, TrackPosition};
use railer_sim::trip::{PlatformCall, Trip};
use serde::Deserialize;

use super::document::RouteContent;
use crate::catalogue::load_consist;
use crate::simulation::{LoadedVehicle, load_vehicles};

/// Between the front of the train and the end of the platform, as at the start of a trip.
const PLATFORM_MARGIN: f64 = 2.0;
/// Track prepared ahead when the test has no destination.
const FREE_LENGTH: f64 = 50_000.0;
const OVERRUN_LENGTH: f64 = 1000.0;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestDriveRequest {
    /// File of `content/consists`, without its extension.
    pub train: String,
    pub start: TestStart,
    /// Whether the train leaves towards the end of its segment. A start and a destination that are
    /// both platforms give the direction themselves.
    #[serde(default = "yes")]
    pub is_forward: bool,
    /// Without it, the train follows the through branch of each switch.
    #[serde(default)]
    pub destination: Option<PlatformId>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum TestStart {
    Platform(PlatformId),
    /// The front of the train stands there.
    Track {
        segment: SegmentId,
        distance: f64,
    },
}

fn yes() -> bool {
    true
}

/// Everything the simulation needs, built without touching any file of the route.
pub struct TestDrive {
    pub track: Track,
    pub trip: Trip,
    pub front_distance: f64,
    pub vehicles: Vec<LoadedVehicle>,
}

impl TestDrive {
    pub fn prepare(content: &RouteContent, request: &TestDriveRequest) -> anyhow::Result<Self> {
        let track = Track::new(&content.track).context("the track is not ready for a train")?;
        let consist = load_consist(&request.train)?;
        let vehicles = load_vehicles(consist.vehicle_names())?;
        let train_length = vehicles
            .iter()
            .map(|vehicle| vehicle.file.shape.length)
            .sum();
        let (trip, front_distance) = find_trip(&track, request, train_length)?;
        Ok(Self {
            track,
            trip,
            front_distance,
            vehicles,
        })
    }
}

fn find_trip(
    track: &Track,
    request: &TestDriveRequest,
    train_length: f64,
) -> anyhow::Result<(Trip, f64)> {
    if let (TestStart::Platform(origin), Some(destination)) = (request.start, request.destination) {
        let calls = [origin, destination].map(|platform| PlatformCall {
            platform,
            is_stop: true,
        });
        let trip = Trip::find(track, &calls, train_length)?;
        let front_distance = trip
            .start_distance()
            .context("this trip has no origin platform")?;
        return Ok((trip, front_distance));
    }

    let platform = |id: PlatformId| {
        track
            .platform(id)
            .with_context(|| format!("platform {} does not exist", id.0))
    };
    let direction = if request.is_forward {
        Direction::Forward
    } else {
        Direction::Backward
    };
    let origin = match request.start {
        TestStart::Track { segment, distance } => TrackPosition { segment, distance },
        TestStart::Platform(id) => {
            let platform = platform(id)?;
            TrackPosition {
                segment: platform.segment,
                distance: match direction {
                    Direction::Forward => platform.end_distance - PLATFORM_MARGIN,
                    Direction::Backward => platform.start_distance + PLATFORM_MARGIN,
                },
            }
        }
    };
    let destination = request
        .destination
        .map(|id| {
            let platform = platform(id)?;
            anyhow::Ok(TrackPosition {
                segment: platform.segment,
                distance: f64::midpoint(platform.start_distance, platform.end_distance),
            })
        })
        .transpose()?;
    let mut path = Path::find(track, origin, direction, destination.as_slice())?;

    let segment_length = track
        .segment(origin.segment)
        .context("the start is not on the track")?
        .length();
    let entrance_distance = match direction {
        Direction::Forward => origin.distance,
        Direction::Backward => segment_length - origin.distance,
    };
    let added_length = path.extend_behind(track, train_length - entrance_distance);
    let front_distance = entrance_distance + added_length;
    ensure!(
        front_distance >= train_length,
        "the train is {train_length:.0} m long, and there is only {front_distance:.0} m of track behind the start"
    );
    let length_ahead = if destination.is_none() {
        FREE_LENGTH
    } else {
        OVERRUN_LENGTH
    };
    path.extend_ahead(track, length_ahead);

    let mut trip = Trip::along(track, path);
    if let TestStart::Platform(origin) = request.start {
        trip.stops = trip
            .platforms
            .iter()
            .filter(|platform| platform.platform == origin)
            .take(1)
            .copied()
            .collect();
    }
    Ok((trip, front_distance))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::test_support::sample_content;

    const TRAIN_LENGTH: f64 = 72.8;

    #[test]
    fn a_test_starts_anywhere_in_both_directions() {
        let track = Track::new(&sample_content("Test").track).unwrap();
        let find = |start: TestStart, is_forward: bool, train_length: f64| {
            let request = TestDriveRequest {
                train: String::new(),
                start,
                is_forward,
                destination: None,
            };
            find_trip(&track, &request, train_length)
        };
        let on_loop = TestStart::Track {
            segment: SegmentId(3),
            distance: 60.0,
        };
        for is_forward in [true, false] {
            let (trip, front_distance) = find(on_loop, is_forward, TRAIN_LENGTH).unwrap();
            let (position, direction) = trip.path.locate(&track, front_distance);
            assert_eq!(position.segment, SegmentId(3));
            assert!((position.distance - 60.0).abs() < 1e-9);
            assert_eq!(direction == Direction::Forward, is_forward);
            assert!(front_distance >= TRAIN_LENGTH);
        }
        let platform = TestStart::Platform(PlatformId(1));
        let (trip, _) = find(platform, true, TRAIN_LENGTH).unwrap();
        assert_eq!(trip.stops[0].platform, PlatformId(1));
        // The line starts just behind this platform.
        assert!(find(platform, true, 400.0).is_err());
    }
}
