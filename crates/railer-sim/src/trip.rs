//! A trip: from one platform to another, by way of chosen platforms, or a shunting one to a place
//! without any.

use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};

use crate::format::track::{PlatformId, SegmentId, Side};
use crate::format::yard::Siding;
use crate::track::{Direction, Path, PathPlatform, PathSection, Track, TrackPosition};
use crate::train::TrainId;

/// Between the front of the train and the end of the platform, when it starts.
const START_MARGIN: f64 = 2.0;
/// Between the front of a train and a stop signal inside the platform. Estimated.
const SIGNAL_MARGIN: f64 = 5.0;
/// Track kept past the last platform, for a train that stops too late.
const OVERRUN_LENGTH: f64 = 1000.0;

/// A platform the train goes along.
#[derive(Clone, Copy, Debug)]
pub struct PlatformCall {
    pub platform: PlatformId,
    pub is_stop: bool,
}

/// A stretch of a segment without a platform, where a shunting trip goes.
#[derive(Clone, Copy, Debug)]
pub struct ShuntingPlace {
    pub segment: SegmentId,
    /// From the start of the segment, as for a siding.
    pub start_distance: f64,
    pub end_distance: f64,
}

impl From<&Siding> for ShuntingPlace {
    fn from(siding: &Siding) -> Self {
        Self {
            segment: siding.segment,
            start_distance: siding.start_distance,
            end_distance: siding.end_distance,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct ShuntingEnd {
    /// Along the path, where the front of the train stops at the latest.
    pub end_distance: f64,
    /// The train without a driver that stands there.
    pub joins: Option<TrainId>,
}

/// The way of a train to a place, before it is known where on it the trip ends.
pub(crate) struct WayToPlace {
    pub path: Path,
    pub front_distance: f64,
    /// Both ends of the place along the path, in the order the train meets them.
    pub near_distance: f64,
    pub far_distance: f64,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Trip {
    pub path: Path,
    /// The origin first, if the train stands at a platform, and the destination last. Empty when the
    /// train only follows a path. A stop ends before a stop signal that stands inside its platform,
    /// when the train has room there.
    pub stops: Vec<PathPlatform>,
    /// Not so for a train that was standing away from any platform.
    starts_at_origin: bool,
    /// All those along the path, stops or not. Stops end at the same place as in `stops`.
    pub platforms: Vec<PathPlatform>,
    pub speed_limits: Vec<PathSection<Option<f64>>>,
    pub gradients: Vec<PathSection<f64>>,
    /// Such a trip has no stops.
    pub shunting: Option<ShuntingEnd>,
}

/// Where a train stands, along the path it follows.
pub struct StandingTrain<'a> {
    pub path: &'a Path,
    pub rear_distance: f64,
    pub front_distance: f64,
}

/// A trip for a train that is already on the track.
pub struct NextTrip {
    pub trip: Trip,
    /// Of the front of the train, along the new path.
    pub front_distance: f64,
}

/// A lower limit further on.
#[derive(Clone, Copy, Debug)]
pub struct LowerLimit {
    pub start_distance: f64,
    pub kilometres_per_hour: f64,
}

/// Where a train stands along the platform of one of its stops.
#[derive(Clone, Copy, Debug)]
pub struct StopAssessment {
    /// In `Trip::stops`.
    pub stop_index: usize,
    /// Metres left between the front of the train and the end of the stop. Negative past it.
    pub distance_to_end: f64,
    pub is_whole_train_at_platform: bool,
}

impl Trip {
    /// Without any stop.
    pub fn along(track: &Track, path: Path) -> Self {
        Self {
            stops: Vec::new(),
            starts_at_origin: true,
            platforms: path.platforms(track),
            speed_limits: path.speed_limits(track),
            gradients: path.gradients(track),
            shunting: None,
            path,
        }
    }

    /// The shortest way, as `Path::find` judges it, along these platforms, in this order. The first
    /// and the last ones are stops.
    pub fn find(track: &Track, calls: &[PlatformCall], train_length: f64) -> anyhow::Result<Self> {
        ensure!(
            calls.len() >= 2,
            "expected an origin and a destination platform"
        );
        let positions = calls
            .iter()
            .map(|call| {
                let platform = track
                    .platform(call.platform)
                    .with_context(|| format!("platform {} does not exist", call.platform.0))?;
                Ok(TrackPosition {
                    segment: platform.segment,
                    distance: (platform.start_distance + platform.end_distance) / 2.0,
                })
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let find_path = |direction| Path::find(track, positions[0], direction, &positions[1..]);
        let mut path = match (
            find_path(Direction::Forward),
            find_path(Direction::Backward),
        ) {
            (Ok(forward), Ok(backward)) if backward.cost(track) < forward.cost(track) => backward,
            (Ok(path), _) | (Err(_), Ok(path)) => path,
            (Err(error), Err(_)) => return Err(error),
        };

        let mut met_platforms = path.platforms(track).into_iter();
        let mut stops = Vec::new();
        for (index, call) in calls.iter().enumerate() {
            let met = met_platforms
                .find(|met| met.platform == call.platform)
                .with_context(|| format!("platform {} is not on the way", call.platform.0))?;
            if call.is_stop || index == 0 || index == calls.len() - 1 {
                stops.push(met);
            }
        }

        end_before_signals(track, &path, &mut stops, train_length);

        let missing_length = train_length + START_MARGIN - stops[0].end_distance;
        let added_length = path.extend_behind(track, missing_length);
        for stop in &mut stops {
            stop.start_distance += added_length;
            stop.end_distance += added_length;
        }
        ensure!(
            added_length >= missing_length,
            "the train is {train_length:.0} m long, and only {:.0} m of track lead to the end of the first platform",
            stops[0].end_distance
        );
        Ok(Self::with_stops(track, path, stops))
    }

    /// The cheapest way to one of the destinations for a train that is already on the track, going
    /// on in its direction of travel. It stops at the given stations on the way.
    pub fn find_onwards(
        track: &Track,
        train: &StandingTrain,
        destinations: &[PlatformId],
        stations_between: &[&str],
    ) -> anyhow::Result<NextTrip> {
        let is_under_train = |platform: &PathPlatform, rear: f64, front: f64| {
            platform.start_distance < front && rear < platform.end_distance
        };
        let standing = train
            .path
            .platforms(track)
            .into_iter()
            .rfind(|platform| is_under_train(platform, train.rear_distance, train.front_distance))
            .map(|platform| platform.platform);

        let (position, direction) = train.path.locate(track, train.front_distance);
        let mut best: Option<(u64, PlatformId, Path)> = None;
        let mut failure = None;
        for &destination in destinations {
            if Some(destination) == standing {
                continue;
            }
            let platform = track
                .platform(destination)
                .with_context(|| format!("platform {} does not exist", destination.0))?;
            let middle = TrackPosition {
                segment: platform.segment,
                distance: (platform.start_distance + platform.end_distance) / 2.0,
            };
            match Path::find(track, position, direction, &[middle]) {
                Ok(path) => {
                    let cost = path.cost(track);
                    if best
                        .as_ref()
                        .is_none_or(|(best_cost, ..)| cost < *best_cost)
                    {
                        best = Some((cost, destination, path));
                    }
                }
                Err(error) => failure = Some(error),
            }
        }
        let Some((_, destination, mut path)) = best else {
            return Err(failure.unwrap_or_else(|| anyhow::anyhow!("no destination platform")));
        };

        let front_distance = join_standing(track, &mut path, train)?;
        let train_length = train.front_distance - train.rear_distance;
        let rear_distance = front_distance - train_length;

        let station_of =
            |id: PlatformId| track.platform(id).map(|platform| platform.station.as_str());
        let met_platforms = path.platforms(track);
        let mut stops: Vec<PathPlatform> = met_platforms
            .iter()
            .find(|met| {
                Some(met.platform) == standing && is_under_train(met, rear_distance, front_distance)
            })
            .copied()
            .into_iter()
            .collect();
        let starts_at_origin = !stops.is_empty();
        for met in met_platforms {
            if met.end_distance <= front_distance || Some(met.platform) == standing {
                continue;
            }
            let station = station_of(met.platform);
            if met.platform == destination {
                stops.push(met);
                break;
            }
            if stations_between
                .iter()
                .any(|&wanted| station == Some(wanted))
                && stops
                    .iter()
                    .all(|stop| station_of(stop.platform) != station)
            {
                stops.push(met);
            }
        }
        ensure!(
            stops
                .last()
                .is_some_and(|last| last.platform == destination),
            "platform {} is not on the way",
            destination.0
        );
        for &wanted in stations_between {
            ensure!(
                stops
                    .iter()
                    .any(|stop| station_of(stop.platform) == Some(wanted)),
                "station {wanted} is not on the way"
            );
        }

        end_before_signals(track, &path, &mut stops, train_length);
        let mut trip = Self::with_stops(track, path, stops);
        trip.starts_at_origin = starts_at_origin;
        Ok(NextTrip {
            trip,
            front_distance,
        })
    }

    /// Going on in the direction of travel, without ever turning back, through these points in order.
    pub(crate) fn way_to_place(
        track: &Track,
        train: &StandingTrain,
        waypoints: &[TrackPosition],
        place: &ShuntingPlace,
    ) -> anyhow::Result<WayToPlace> {
        let segment_length = track
            .segment(place.segment)
            .with_context(|| format!("segment {} does not exist", place.segment.0))?
            .length();
        let (position, direction) = train.path.locate(track, train.front_distance);
        // In the segment of the front, the middle may already be behind it.
        let last_segment = waypoints
            .last()
            .map_or(position.segment, |last| last.segment);
        let target_distance = if place.segment != last_segment {
            (place.start_distance + place.end_distance) / 2.0
        } else if direction == Direction::Forward {
            place.end_distance
        } else {
            place.start_distance
        };
        let target = TrackPosition {
            segment: place.segment,
            distance: target_distance,
        };
        let points: Vec<TrackPosition> = waypoints.iter().copied().chain([target]).collect();
        let mut path = Path::find(track, position, direction, &points)
            .ok()
            .context("no way without turning back; go past the switches first")?;
        let front_distance = join_standing(track, &mut path, train)?;
        let last = path.segments().last().context("the way is empty")?;
        let last_distance = path.length() - segment_length;
        let (near, far) = match last.direction {
            Direction::Forward => (place.start_distance, place.end_distance),
            Direction::Backward => (
                segment_length - place.end_distance,
                segment_length - place.start_distance,
            ),
        };
        Ok(WayToPlace {
            path,
            front_distance,
            near_distance: last_distance + near,
            far_distance: last_distance + far,
        })
    }

    /// A trip without stops along a way that ends at this place of it.
    pub(crate) fn shunting_along(track: &Track, mut path: Path, end: ShuntingEnd) -> Self {
        path.extend_ahead(track, OVERRUN_LENGTH);
        path.destination = Some(end.end_distance);
        path.joins = end.joins;
        Self {
            shunting: Some(end),
            starts_at_origin: false,
            ..Self::along(track, path)
        }
    }

    /// A shunting trip as the planning of runs sees it: a stop at its end, that keeps its last
    /// sections for the train. Missing for the other trips.
    pub(crate) fn with_stop_at_shunting_end(&self) -> Option<Self> {
        let end_distance = self.shunting?.end_distance;
        let mut trip = self.clone();
        trip.stops = vec![PathPlatform {
            // Of no platform: only the distances count for a run.
            platform: PlatformId(0),
            start_distance: end_distance,
            end_distance,
            side: Side::Left,
        }];
        Some(trip)
    }

    /// No faster than this from a distance on, whatever the line allows.
    pub(crate) fn limit_from(&mut self, from_distance: f64, kilometres_per_hour: f64) {
        let index = self
            .speed_limits
            .partition_point(|section| section.end_distance <= from_distance);
        if let Some(section) = self.speed_limits.get_mut(index)
            && section.start_distance < from_distance
        {
            let before = PathSection {
                end_distance: from_distance,
                ..*section
            };
            section.start_distance = from_distance;
            self.speed_limits.insert(index, before);
        }
        for section in &mut self.speed_limits {
            if section.start_distance >= from_distance {
                section.value = Some(
                    section
                        .value
                        .map_or(kilometres_per_hour, |limit| limit.min(kilometres_per_hour)),
                );
            }
        }
    }

    /// Extends the path past the destination, which is the last stop.
    fn with_stops(track: &Track, mut path: Path, stops: Vec<PathPlatform>) -> Self {
        path.extend_ahead(track, OVERRUN_LENGTH);
        path.destination = stops.last().map(|last| last.end_distance);
        let mut trip = Self::along(track, path);
        for stop in &stops {
            for platform in &mut trip.platforms {
                if platform.platform == stop.platform
                    && (platform.start_distance - stop.start_distance).abs() < 1.0
                {
                    platform.end_distance = stop.end_distance;
                }
            }
        }
        trip.stops = stops;
        trip
    }

    /// Where the front of the train stands at the start.
    pub fn start_distance(&self) -> Option<f64> {
        self.stops
            .first()
            .map(|origin| origin.end_distance - START_MARGIN)
    }

    /// The lowest limit under a train: a higher one only counts once its rear has passed.
    pub fn speed_limit(&self, rear_distance: f64, front_distance: f64) -> Option<f64> {
        self.speed_limits
            .iter()
            .filter(|section| {
                section.start_distance <= front_distance && section.end_distance > rear_distance
            })
            .filter_map(|section| section.value)
            .min_by(f64::total_cmp)
    }

    /// The next limit below the given one.
    pub fn lower_limit_ahead(
        &self,
        front_distance: f64,
        kilometres_per_hour: f64,
    ) -> Option<LowerLimit> {
        self.speed_limits
            .iter()
            .filter(|section| section.start_distance > front_distance)
            .find_map(|section| {
                let limit = section.value.filter(|limit| *limit < kilometres_per_hour)?;
                Some(LowerLimit {
                    start_distance: section.start_distance,
                    kilometres_per_hour: limit,
                })
            })
    }

    /// The first stop, the origin aside, whose end is still ahead.
    pub fn next_stop(&self, front_distance: f64) -> Option<&PathPlatform> {
        self.stops
            .iter()
            .skip(usize::from(self.starts_at_origin))
            .find(|stop| stop.end_distance > front_distance)
    }

    /// Those whose end is still ahead, the origin aside.
    pub fn stops_ahead(&self, front_distance: f64) -> &[PathPlatform] {
        let origin_count = usize::from(self.starts_at_origin);
        let passed = self
            .stops
            .partition_point(|stop| stop.end_distance <= front_distance);
        &self.stops[passed.max(origin_count).min(self.stops.len())..]
    }

    /// For a train that stands still.
    pub fn assess_stop(&self, rear_distance: f64, front_distance: f64) -> Option<StopAssessment> {
        let (stop_index, stop) = self.stops.iter().enumerate().find(|(_, stop)| {
            stop.start_distance < front_distance && rear_distance < stop.end_distance
        })?;
        Some(StopAssessment {
            stop_index,
            distance_to_end: stop.end_distance - front_distance,
            is_whole_train_at_platform: stop.start_distance <= rear_distance
                && front_distance <= stop.end_distance,
        })
    }
}

/// Puts under a new path the track under the train, and returns where its front stands on it. The
/// path starts in the segment of the front, so that the train does not move.
fn join_standing(track: &Track, path: &mut Path, train: &StandingTrain) -> anyhow::Result<f64> {
    let (position, direction) = train.path.locate(track, train.front_distance);
    let segment_length = track
        .segment(position.segment)
        .context("the segment of the front does not exist")?
        .length();
    let entrance_distance = path.join_behind(train.path, train.rear_distance, train.front_distance);
    Ok(entrance_distance
        + match direction {
            Direction::Forward => position.distance,
            Direction::Backward => segment_length - position.distance,
        })
}

/// Ends each stop before a protected signal that stands inside its platform, when the train has room
/// there.
fn end_before_signals(track: &Track, path: &Path, stops: &mut [PathPlatform], train_length: f64) {
    let protected_stops = path.protected_stops(track);
    for stop in stops {
        let first_place = stop.start_distance + train_length + SIGNAL_MARGIN;
        if let Some(signal_distance) = protected_stops
            .iter()
            .copied()
            .filter(|distance| (first_place..=stop.end_distance).contains(distance))
            .max_by(f64::total_cmp)
        {
            stop.end_distance = signal_distance - SIGNAL_MARGIN;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path as FilePath;

    use super::*;
    use crate::format::track::{SegmentId, Side, TrackFile};
    use crate::format::vehicle::VehicleFile;
    use crate::format::{parse, read_file};
    use crate::train::{
        BrakeHandle, DoorState, DrivenBy, DriverControls, Handling, Reverser, StartState, Train,
        TrainId, TrainStart,
    };
    use crate::world::World;
    use railer_train::names::controls;

    const WEST_END: u32 = 1;
    const LOOP_TRACK_1: u32 = 2;
    const LOOP_TRACK_2: u32 = 3;
    const EAST_END: u32 = 4;
    const TRAIN_LENGTH: f64 = 72.8;

    fn content(path: &str) -> std::path::PathBuf {
        FilePath::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../content")
            .join(path)
    }

    fn test_track() -> Track {
        Track::new(&read_file(&content("routes/test_route/track.ron")).unwrap()).unwrap()
    }

    fn trip(track: &Track, platforms: &[u32], train_length: f64) -> anyhow::Result<Trip> {
        let calls: Vec<PlatformCall> = platforms
            .iter()
            .map(|&platform| PlatformCall {
                platform: PlatformId(platform),
                is_stop: true,
            })
            .collect();
        Trip::find(track, &calls, train_length)
    }

    #[test]
    fn a_trip_goes_through_the_chosen_branch() {
        let track = test_track();
        for (platforms, chosen_branch) in [
            ([WEST_END, LOOP_TRACK_1, EAST_END], 2),
            ([WEST_END, LOOP_TRACK_2, EAST_END], 3),
            ([EAST_END, LOOP_TRACK_2, WEST_END], 3),
        ] {
            let trip = trip(&track, &platforms, TRAIN_LENGTH).unwrap();
            let is_met = |segment| {
                trip.path
                    .segments()
                    .any(|step| step.segment == SegmentId(segment))
            };
            assert!(is_met(chosen_branch) && !is_met(5 - chosen_branch));
            assert_eq!(trip.stops.len(), 3);
            assert!(trip.stops.is_sorted_by_key(|stop| stop.end_distance));
            assert!(trip.start_distance().unwrap() >= TRAIN_LENGTH);
        }

        // The platform of track 1 stands on the left when going east, so on the right coming back.
        let side = |platforms: &[u32]| trip(&track, platforms, TRAIN_LENGTH).unwrap().stops[1].side;
        assert_eq!(side(&[WEST_END, LOOP_TRACK_1, EAST_END]), Side::Left);
        assert_eq!(side(&[EAST_END, LOOP_TRACK_1, WEST_END]), Side::Right);

        // A long train cannot leave from the end of the line, but the loop has enough track behind.
        assert!(trip(&track, &[WEST_END, EAST_END], 634.4).is_err());
        let long_trip = trip(&track, &[LOOP_TRACK_1, EAST_END], 634.4).unwrap();
        assert!(long_trip.start_distance().unwrap() >= 634.4);
    }

    /// Two tracks going north, 1 and 3 to 4 on the left, 5 to 6 and 7 on the right for the trains
    /// going south. A crossover leads from the right one to the left one near each end: 2 at 500 m,
    /// 8 at 2,000 m, which saves 6 cm.
    const TWO_TRACKS: &str = r#"(
        version: 1,
        segments: [
            (
                id: 1,
                start: (east: 0, north: 0, height: 0, heading_degrees: 0),
                layout: [Straight(length: 599.850728)],
                profile: [Gradient(length: 599.850728, per_mille: 0)],
            ),
            (
                id: 2,
                start: (east: 4.796588, north: 500, height: 0, heading_degrees: 0),
                layout: [Arc(length: 40, radius: -500), Straight(length: 20), Arc(length: 40, radius: 500)],
                profile: [Gradient(length: 100, per_mille: 0)],
            ),
            (
                id: 3,
                start: (east: 0, north: 599.850728, height: 0, heading_degrees: 0),
                layout: [Straight(length: 1540.002667)],
                profile: [Gradient(length: 1540.002667, per_mille: 0)],
            ),
            (
                id: 4,
                start: (east: 0, north: 2139.853395, height: 0, heading_degrees: 0),
                layout: [Straight(length: 500)],
                profile: [Gradient(length: 500, per_mille: 0)],
            ),
            (
                id: 5,
                start: (east: 4.796588, north: 0, height: 0, heading_degrees: 0),
                layout: [Straight(length: 500)],
                profile: [Gradient(length: 500, per_mille: 0)],
            ),
            (
                id: 6,
                start: (east: 4.796588, north: 500, height: 0, heading_degrees: 0),
                layout: [Straight(length: 1500)],
                profile: [Gradient(length: 1500, per_mille: 0)],
            ),
            (
                id: 7,
                start: (east: 4.796588, north: 2000, height: 0, heading_degrees: 0),
                layout: [Straight(length: 500)],
                profile: [Gradient(length: 500, per_mille: 0)],
            ),
            (
                id: 8,
                start: (east: 4.796588, north: 2000, height: 0, heading_degrees: 0),
                layout: [Arc(length: 20, radius: -500), Straight(length: 99.944006), Arc(length: 20, radius: 500)],
                profile: [Gradient(length: 139.944006, per_mille: 0)],
            ),
        ],
        nodes: [
            (id: 1, kind: TrackEnd(Start(1))),
            (id: 2, kind: Switch(stem: Start(3), through: End(1), diverging: End(2))),
            (id: 3, kind: Switch(stem: Start(4), through: End(3), diverging: End(8))),
            (id: 4, kind: TrackEnd(End(4))),
            (id: 5, kind: TrackEnd(Start(5))),
            (id: 6, kind: Switch(stem: End(5), through: Start(6), diverging: Start(2))),
            (id: 7, kind: Switch(stem: End(6), through: Start(7), diverging: Start(8))),
            (id: 8, kind: TrackEnd(End(7))),
        ],
        speed_limits: [],
        platforms: [
            (
                id: 1, station: "South", track: "2", segment: 5,
                start_distance: 100, end_distance: 400, side: Right, height: 0.55,
            ),
            (
                id: 2, station: "North", track: "1", segment: 4,
                start_distance: 100, end_distance: 400, side: Left, height: 0.55,
            ),
        ],
        signals: [
            (id: 1, name: "S1", kind: Block, segment: 3, distance: 700, direction: Forward, mount: Left),
            (id: 2, name: "S2", kind: Block, segment: 5, distance: 450, direction: Backward, mount: Left),
            (id: 4, name: "S4", kind: Block, segment: 6, distance: 700, direction: Backward, mount: Left),
            (id: 6, name: "S6", kind: Block, segment: 7, distance: 250, direction: Backward, mount: Left),
        ],
    )"#;

    #[test]
    fn a_train_on_the_wrong_track_crosses_over_at_the_first_chance() {
        let track = Track::new(&parse::<TrackFile>(TWO_TRACKS).unwrap()).unwrap();
        // North is against the usual direction of the platform it leaves, and the only way.
        let trip = trip(&track, &[1, 2], TRAIN_LENGTH).unwrap();
        let segments: Vec<u32> = trip.path.segments().map(|step| step.segment.0).collect();
        assert_eq!(segments, [5, 2, 3, 4]);
    }

    #[test]
    fn a_trip_goes_on_from_where_the_train_stands() {
        let track = test_track();
        let first = trip(&track, &[WEST_END, LOOP_TRACK_1], TRAIN_LENGTH).unwrap();
        let front_distance = first.stops[1].end_distance - START_MARGIN;
        let train = StandingTrain {
            path: &first.path,
            rear_distance: front_distance - TRAIN_LENGTH,
            front_distance,
        };
        let onwards = |stations: &[&str]| {
            Trip::find_onwards(&track, &train, &[PlatformId(EAST_END)], stations)
        };

        let next = onwards(&[]).unwrap();
        let (before, direction_before) = first.path.locate(&track, front_distance);
        let (after, direction_after) = next.trip.path.locate(&track, next.front_distance);
        assert_eq!(
            (after.segment, direction_after),
            (before.segment, direction_before)
        );
        assert!((after.distance - before.distance).abs() < 1e-6);
        let stops: Vec<u32> = next.trip.stops.iter().map(|stop| stop.platform.0).collect();
        assert_eq!(stops, [LOOP_TRACK_1, EAST_END]);
        let next_stop = next.trip.next_stop(next.front_distance).unwrap();
        assert_eq!(next_stop.platform, PlatformId(EAST_END));

        let error = onwards(&["Nowhere"]).err().unwrap();
        assert!(error.to_string().contains("Nowhere"));
    }

    #[test]
    fn a_higher_limit_waits_for_the_rear_of_the_train() {
        let track = test_track();
        let trip = trip(&track, &[WEST_END, LOOP_TRACK_2, EAST_END], TRAIN_LENGTH).unwrap();
        // 40 km/h in the diverging branch, from 300 to 700 m, then 100 km/h up to 1160 m.
        let limit = |front: f64| trip.speed_limit(front - TRAIN_LENGTH, front);
        assert_eq!(limit(299.0), None);
        assert_eq!(limit(301.0), Some(40.0));
        assert_eq!(limit(700.0 + TRAIN_LENGTH - 1.0), Some(40.0));
        assert_eq!(limit(700.0 + TRAIN_LENGTH + 1.0), Some(100.0));
        assert_eq!(limit(1160.0 + TRAIN_LENGTH + 1.0), None);
        let lower_limit = trip.lower_limit_ahead(200.0, 160.0).unwrap();
        assert_eq!(lower_limit.kilometres_per_hour, 40.0);
        assert!((lower_limit.start_distance - 300.0).abs() < 1e-6);
    }

    #[test]
    fn doors_refuse_to_open_at_speed_and_hold_the_train() {
        let track = test_track();
        let trip = trip(&track, &[WEST_END, EAST_END], TRAIN_LENGTH).unwrap();
        let vehicle: VehicleFile = read_file(&content("vehicles/z27500/vehicle.ron")).unwrap();
        let mut world = World::new(track);
        let id = TrainId(1);
        let mut train = Train::new(
            trip.path.clone(),
            trip.start_distance().unwrap(),
            &[&vehicle],
            &TrainStart {
                driven_by: DrivenBy::Player,
                state: StartState::Cold,
                handling: Handling::Manual,
                speed: 0.0,
                is_service_brake_applied: false,
            },
        )
        .unwrap();
        let driving = DriverControls {
            power: 1.0,
            brake: BrakeHandle::Release,
            reverser: Reverser::Forward,
            pantograph_raised: true,
            line_breaker_closed: true,
            ..Default::default()
        };
        train.set_controls(&driving).unwrap();
        train.move_control(controls::DOORS_LEFT, 1.0).unwrap();
        world.trains.insert(id, train);

        let run = |world: &mut World, seconds: u32| {
            for _ in 0..seconds * 100 {
                world.step();
            }
        };
        run(&mut world, 1);
        assert_eq!(
            world.trains[&id].door_state(Side::Left),
            Some(DoorState::Opening)
        );
        run(&mut world, 20);
        let train = world.trains.get_mut(&id).unwrap();
        assert_eq!(train.door_state(Side::Left), Some(DoorState::Open));
        assert_eq!(train.speed(), 0.0);
        let assessment = trip
            .assess_stop(train.rear_distance(), train.front_distance())
            .unwrap();
        assert_eq!(assessment.stop_index, 0);
        assert!((assessment.distance_to_end - START_MARGIN).abs() < 0.01);

        train.move_control(controls::DOORS_LEFT, 0.0).unwrap();
        run(&mut world, 30);
        let train = world.trains.get_mut(&id).unwrap();
        assert!(train.speed() > 5.0 / 3.6, "{}", train.speed());
        train.move_control(controls::DOORS_RIGHT, 1.0).unwrap();
        run(&mut world, 1);
        let train = world.trains.get_mut(&id).unwrap();
        assert_eq!(train.door_state(Side::Right), Some(DoorState::Closed));
        assert!(train.take_refusal().is_some());
    }
}
