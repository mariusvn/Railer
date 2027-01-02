//! Chooses the tiles that are needed with all their details, those whose details are forgotten, and
//! how far the distant ones are kept.

use std::collections::BTreeMap;

use glam::{DVec2, DVec3};
use railer_sim::track::{Path, Track};

use railer_scenery::terrain::{DISTANT_RANGE, TileCoordinates};
use railer_scenery::vegetation::LOW_PLANT_RANGE;

/// Tiles are ready this long before the train arrives.
const SECONDS_AHEAD: f64 = 60.0;
/// Metres of the path always needed on both sides: a train can leave a station either way.
const LEAST_PATH_LENGTH: f64 = 2000.0;
const POINT_SPACING: f64 = 100.0;
/// Metres that a camera away from the path can move before it needs other tiles.
const CAMERA_MARGIN: f64 = 1000.0;
/// Metres from the camera. Farther, the distant tiles cost more memory than they show.
pub const DISTANT_LOAD_RADIUS: f64 = 40_000.0;
/// Beyond the load radius, so that a tile is not loaded and forgotten in turn.
const DISTANT_FORGET_RADIUS: f64 = 45_000.0;

/// What the details follow: always the camera, and the way it will go when it is known.
pub struct Viewer<'a> {
    pub camera: DVec3,
    pub way: Option<Way<'a>>,
}

pub struct Way<'a> {
    pub path: &'a Path,
    pub track: &'a Track,
    /// Along the path.
    pub distance: f64,
    /// Metres per second, negative towards the start of the path.
    pub speed: f64,
}

pub fn horizontal(position: DVec3) -> DVec2 {
    DVec2::new(position.x, position.z)
}

/// Whether the distant version of a tile is to be there, `distance` metres from the camera.
pub fn keeps_distant(is_loaded: bool, distance: f64) -> bool {
    let radius = if is_loaded {
        DISTANT_FORGET_RADIUS
    } else {
        DISTANT_LOAD_RADIUS
    };
    distance < radius
}

/// Metres to go before the details of each needed tile can be seen. A tile that never comes closer
/// than `LOW_PLANT_RANGE` is not needed: its distant version looks the same.
pub fn needed_tiles(viewer: &Viewer<'_>) -> BTreeMap<TileCoordinates, f64> {
    let mut needed: BTreeMap<TileCoordinates, f64> = BTreeMap::new();
    let mut need = |tile, metres: f64| {
        let known = needed.entry(tile).or_insert(metres);
        *known = known.min(metres);
    };
    let camera = horizontal(viewer.camera);
    for tile in tiles_within(camera, DISTANT_RANGE + CAMERA_MARGIN) {
        need(tile, (tile.distance_to(camera) - DISTANT_RANGE).max(0.0));
    }
    let Some(way) = &viewer.way else {
        return needed;
    };
    let ahead = (way.speed.abs() * SECONDS_AHEAD).max(LEAST_PATH_LENGTH);
    let (before, after) = if way.speed >= 0.0 {
        (LEAST_PATH_LENGTH, ahead)
    } else {
        (ahead, LEAST_PATH_LENGTH)
    };
    let step_count = |length: f64| (length / POINT_SPACING) as i32;
    for step in -step_count(before)..=step_count(after) {
        let metres = f64::from(step) * POINT_SPACING;
        let place = way.distance + metres;
        if (0.0..=way.path.length()).contains(&place) {
            let position = horizontal(way.path.pose_at(way.track, place).position);
            for tile in tiles_within(position, LOW_PLANT_RANGE) {
                need(tile, metres.abs());
            }
        }
    }
    needed
}

fn tiles_within(position: DVec2, range: f64) -> impl Iterator<Item = TileCoordinates> {
    let first = TileCoordinates::containing(position - range);
    let last = TileCoordinates::containing(position + range);
    (first.south..=last.south)
        .flat_map(move |south| {
            (first.east..=last.east).map(move |east| TileCoordinates { east, south })
        })
        .filter(move |tile| tile.distance_to(position) < range)
}

/// So that the others fit in `budget`, in bytes. The farthest ones from the camera go first, and
/// needed ones stay whatever they take.
pub fn tiles_to_forget(
    detailed_tiles: &[(TileCoordinates, u64)],
    needed: &BTreeMap<TileCoordinates, f64>,
    camera: DVec2,
    budget: u64,
) -> Vec<TileCoordinates> {
    let mut total: u64 = detailed_tiles.iter().map(|(_, bytes)| bytes).sum();
    let mut candidates: Vec<&(TileCoordinates, u64)> = detailed_tiles
        .iter()
        .filter(|(tile, _)| !needed.contains_key(tile))
        .collect();
    candidates.sort_by(|(first, _), (second, _)| {
        second
            .distance_to(camera)
            .total_cmp(&first.distance_to(camera))
    });
    candidates
        .into_iter()
        .take_while(|(_, bytes)| {
            let is_too_much = total > budget;
            total -= bytes;
            is_too_much
        })
        .map(|(tile, _)| *tile)
        .collect()
}

#[cfg(test)]
mod tests {
    use railer_sim::format::track::{SegmentId, TrackFile};
    use railer_sim::track::{Direction, TrackPosition};

    use super::*;

    const LINE: &str = "(
        version: 1,
        segments: [(
            id: 1,
            start: (east: 500, north: 0, height: 5, heading_degrees: 0),
            layout: [Straight(length: 30000)],
            profile: [Gradient(length: 30000, per_mille: 0)],
        )],
        nodes: [(id: 1, kind: TrackEnd(Start(1))), (id: 2, kind: TrackEnd(End(1)))],
    )";

    #[test]
    fn tiles_are_needed_ahead_of_the_train_and_on_both_sides_of_a_stop() {
        let file: TrackFile = railer_sim::format::parse(LINE).unwrap();
        let track = Track::new(&file).unwrap();
        let origin = TrackPosition {
            segment: SegmentId(1),
            distance: 0.0,
        };
        let path = Path::find(&track, origin, Direction::Forward, &[]).unwrap();
        // The line goes north, along the middle of the tiles.
        let needed_at = |speed: f64| {
            let distance = 10_450.0;
            needed_tiles(&Viewer {
                camera: path.pose_at(&track, distance).position,
                way: Some(Way {
                    path: &path,
                    track: &track,
                    distance,
                    speed,
                }),
            })
        };
        let kilometres = |needed: &BTreeMap<TileCoordinates, f64>| {
            let souths = needed.keys().map(|tile| -tile.south - 1);
            (souths.clone().min().unwrap(), souths.max().unwrap())
        };
        assert_eq!(kilometres(&needed_at(0.0)), (7, 13));
        let at_full_speed = needed_at(400.0 / 3.6);
        assert_eq!(kilometres(&at_full_speed), (7, 17));
        assert_eq!(kilometres(&needed_at(-400.0 / 3.6)), (2, 13));

        let metres_to = |south| at_full_speed[&TileCoordinates { east: 0, south }];
        assert_eq!(metres_to(-11), 0.0);
        assert!(metres_to(-13) < metres_to(-14));
        assert!(metres_to(-14) < metres_to(-17));
    }

    #[test]
    fn distant_tiles_are_not_loaded_and_forgotten_in_turn() {
        assert!(keeps_distant(false, 39_000.0));
        assert!(!keeps_distant(false, 42_000.0));
        assert!(keeps_distant(true, 42_000.0));
        assert!(!keeps_distant(true, 46_000.0));
    }

    #[test]
    fn the_farthest_details_are_forgotten_first_and_needed_ones_never() {
        let tile = |south| TileCoordinates { east: 0, south };
        let detailed: Vec<(TileCoordinates, u64)> =
            [1, 5, 3, 9].map(|south| (tile(south), 10)).to_vec();
        let needed = BTreeMap::from([(tile(9), 0.0)]);
        let forget = |budget| tiles_to_forget(&detailed, &needed, DVec2::ZERO, budget);
        assert!(forget(40).is_empty());
        assert_eq!(forget(39), [tile(5)]);
        assert_eq!(forget(20), [tile(5), tile(3)]);
        assert_eq!(forget(0), [tile(5), tile(3), tile(1)]);
    }
}
