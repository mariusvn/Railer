//! Where the roads are: which ones a car can take without going over the rails, and how high they are,
//! on the ground, on the deck of a bridge or over a level crossing.

use std::collections::BTreeMap;

use glam::{DVec2, DVec3, Vec3, dvec2};
use railer_renderer::level_crossings::crossing_id;
use railer_scenery::platform_mesh::TrackChords;
use railer_scenery::terrain::Road;
use railer_scenery::vegetation::{bounds, contains};
use railer_sim::format::structure::{Carried, Structure};
use railer_sim::format::track::{SegmentId, StructureKind, StructureSection};
use railer_sim::track::Track;

use super::cars::RoadPlace;
use super::network::{CrossingPlace, RoadNetwork};
use crate::scenery_objects::{LoadedObject, RoadPiece, object_instance};
use crate::walking::floor_height;

/// Metres from the axis of a track: closer, a road crosses it or runs on it.
const ON_TRACK: f64 = 2.2;
/// Metres between two looks at a road, near a track then away from any.
const NEAR_STEP: f64 = 2.0;
const FAR_STEP: f64 = 20.0;
/// Metres around a level crossing or the middle of a road bridge where a road may meet the track.
const CROSSING_REACH: f64 = 14.0;
const LEAST_BRIDGE_REACH: f64 = 25.0;

/// Metres from the outer rails to the feet of the barriers, and from there to the stop line.
const BARRIER_DISTANCE: f64 = 4.0;
const STOP_BEFORE_BARRIER: f64 = 1.6;
/// Metres from the middle of a modelled level crossing, whose rails are not described.
const MODELLED_STOP: [f64; 2] = [6.5, 10.0];
const MODELLED_HALF_WIDTH: f64 = 4.0;

/// Metres between two heights.
const STEP: f64 = 2.0;
const STEPS_PER_PIECE: usize = 32;
/// How much higher than just before a surface can be, and still be the road.
const LARGEST_RISE: f64 = 0.7;
/// Metres from the viewer where the ground has all its details.
const DETAILED_RANGE: f64 = 300.0;
/// In one image.
const MOST_NEW_PIECES: usize = 12;
/// Looked at before the one of a car, enough for a long bridge.
const PIECES_BEFORE: usize = 7;

/// Those of the placed objects.
pub fn crossing_places(objects: &[LoadedObject]) -> Vec<CrossingPlace> {
    objects
        .iter()
        .filter_map(|LoadedObject { object, shape }| {
            let rig = shape.level_crossing.as_ref()?;
            let instance = object_instance(object, shape, |_| 0.0);
            let ends = rig.road();
            let middle: Vec3 = (ends[0] + ends[1]) * 0.5;
            let (half_length, half_width) = match object.structure.as_deref() {
                Some(Structure::LevelCrossing(crossing)) => {
                    let middle = f64::from(middle.z);
                    let half_width = crossing.road_width / 2.0;
                    let farthest = crossing
                        .tracks
                        .iter()
                        .map(|track| {
                            let skew = track.skew_degrees.to_radians().tan().abs() * half_width;
                            (track.forward - middle).abs() + skew
                        })
                        .fold(0.0, f64::max);
                    (
                        farthest + BARRIER_DISTANCE + STOP_BEFORE_BARRIER,
                        half_width + 1.0,
                    )
                }
                _ => {
                    let half_length = f64::from(ends[0].distance(ends[1])) / 2.0;
                    let [least, most] = MODELLED_STOP;
                    (half_length.clamp(least, most), MODELLED_HALF_WIDTH)
                }
            };
            let position = instance.position + (instance.orientation * middle).as_dvec3();
            let along: Vec3 = ends[1] - ends[0];
            let direction = (instance.orientation * along).as_dvec3();
            Some(CrossingPlace {
                id: crossing_id(&instance),
                position: dvec2(position.x, position.z),
                direction: dvec2(direction.x, direction.z).normalize_or(DVec2::X),
                half_length,
                half_width,
            })
        })
        .collect()
}

/// Where a road goes over the track, with the metres around it that this covers. x and z in the world.
fn road_bridges(objects: &[LoadedObject]) -> Vec<(DVec2, f64)> {
    objects
        .iter()
        .filter(|loaded| match loaded.object.structure.as_deref() {
            Some(Structure::Bridge(bridge)) => matches!(bridge.carries, Carried::Road { .. }),
            Some(_) => false,
            None => {
                let name = &loaded.object.model;
                name.ends_with("bridge")
                    && !name.ends_with("rail_bridge")
                    && !name.ends_with("footbridge")
            }
        })
        .map(|LoadedObject { object, shape }| {
            let [east, north] = object.position;
            (dvec2(east, -north), shape.radius.max(LEAST_BRIDGE_REACH))
        })
        .collect()
}

/// Leaves out the roads that meet the rails without a bridge or a level crossing: a car would drive through
/// trains. Those on a platform are left out too. `structures` are those of the track.
pub fn roads_clear_of_track<'a>(
    roads: impl Iterator<Item = &'a Road>,
    (track, platforms): (&Track, &[Vec<DVec2>]),
    chords: &TrackChords,
    structures: &[StructureSection],
    crossings: &[CrossingPlace],
    objects: &[LoadedObject],
) -> Vec<Road> {
    let mut allowed = road_bridges(objects);
    allowed.extend(
        crossings
            .iter()
            .map(|crossing| (crossing.position, CROSSING_REACH)),
    );
    let is_allowed = |place: DVec2| {
        allowed
            .iter()
            .any(|(middle, reach)| middle.distance(place) < *reach)
    };
    let platforms: Vec<(DVec2, DVec2, &Vec<DVec2>)> = platforms
        .iter()
        .map(|outline| {
            let (low, high) = bounds(outline);
            (low, high, outline)
        })
        .collect();
    roads
        .filter(|road| {
            let (low, high) = bounds(&road.shape);
            let near_platforms: Vec<&Vec<DVec2>> = platforms
                .iter()
                .filter(|(first, last, _)| last.cmpge(low).all() && first.cmple(high).all())
                .map(|(_, _, outline)| *outline)
                .collect();
            let is_on_platform = |place| {
                near_platforms
                    .iter()
                    .any(|outline| contains(outline, place))
            };
            let mut next = 0.0;
            road.shape.windows(2).all(|ends| {
                let length = ends[0].distance(ends[1]);
                while next < length {
                    let place = ends[0].lerp(ends[1], next / length);
                    let beside =
                        chords.tracks_beside(track, DVec3::new(place.x, 0.0, place.y), FAR_STEP);
                    let is_blocked = beside.iter().any(|beside| {
                        beside.offset.abs() < ON_TRACK
                            && !is_apart(structures, beside.segment, beside.distance)
                    }) || is_on_platform(place);
                    if is_blocked && !is_allowed(place) {
                        return false;
                    }
                    next += if beside.is_empty() {
                        FAR_STEP - ON_TRACK
                    } else {
                        NEAR_STEP
                    };
                }
                next -= length;
                true
            })
        })
        .cloned()
        .collect()
}

/// Whether the track is on a bridge or in a tunnel there: the road passes below or above.
fn is_apart(structures: &[StructureSection], segment: SegmentId, distance: f64) -> bool {
    structures.iter().any(|structure| {
        structure.segment == segment
            && structure.kind != StructureKind::Covered
            && (structure.start_distance - 3.0..=structure.end_distance + 3.0).contains(&distance)
    })
}

/// What a road lies on.
pub trait RoadGround {
    /// Of the ground at x and z. Nothing before it is loaded.
    fn ground_height(&self, place: DVec2) -> Option<f64>;
    /// Adds the floors of the objects along a road.
    fn add_floors_along(&self, road: &RoadPiece<'_>, floors: &mut Vec<[DVec3; 3]>);
}

struct HeightPiece {
    /// Every `STEP` metres, both ends included.
    heights: Vec<f64>,
    is_detailed: bool,
}

/// The heights of the roads around the cars, found once for each piece of road.
#[derive(Default)]
pub struct RoadHeights {
    /// By segment of the network, then along it.
    pieces: BTreeMap<(usize, usize), HeightPiece>,
}

impl RoadHeights {
    fn key(place: RoadPlace) -> (usize, usize) {
        let piece = (place.distance / (STEP * STEPS_PER_PIECE as f64)).max(0.0) as usize;
        (place.segment, piece)
    }

    /// Nothing for a place that `prepare` has not reached yet.
    pub fn height(&self, place: RoadPlace) -> Option<f64> {
        let (segment, piece) = Self::key(place);
        let heights = &self.pieces.get(&(segment, piece))?.heights;
        let step = (place.distance / STEP - (piece * STEPS_PER_PIECE) as f64).max(0.0);
        let index = (step as usize).min(heights.len().saturating_sub(2));
        let share = (step - index as f64).min(1.0);
        let next = heights.get(index + 1).unwrap_or(&heights[index]);
        Some(heights[index] + (next - heights[index]) * share)
    }

    /// Once for each image, with the places of the cars.
    pub fn prepare(
        &mut self,
        network: &RoadNetwork,
        places: impl Iterator<Item = RoadPlace>,
        viewer: DVec2,
        ground: &impl RoadGround,
    ) {
        let mut wanted: Vec<(f64, (usize, usize))> = places
            .filter_map(|place| {
                let key = Self::key(place);
                let distance = network.position(place).distance(viewer);
                let is_near = distance < DETAILED_RANGE;
                let is_known = self
                    .pieces
                    .get(&key)
                    .is_some_and(|piece| piece.is_detailed || !is_near);
                (!is_known).then_some((distance, key))
            })
            .collect();
        wanted.sort_by(|(first, first_key), (second, second_key)| {
            first.total_cmp(second).then(first_key.cmp(second_key))
        });
        wanted.dedup_by_key(|(_, key)| *key);
        let mut count = 0;
        for (distance, key) in wanted {
            if count >= MOST_NEW_PIECES {
                break;
            }
            let is_detailed = distance < DETAILED_RANGE;
            // A car may start on a bridge: only what comes before tells that the road is up there.
            let mut way = vec![key];
            while way.len() < PIECES_BEFORE
                && let Some(before) = Self::key_before(network, way[way.len() - 1])
                && !self.pieces.contains_key(&before)
                && !way.contains(&before)
            {
                way.push(before);
            }
            for key in way.into_iter().rev() {
                count += 1;
                if let Some(heights) = self.find_heights(network, key, ground) {
                    self.pieces.insert(
                        key,
                        HeightPiece {
                            heights,
                            is_detailed,
                        },
                    );
                }
            }
        }
    }

    /// The piece that leads to this one, in the same segment or at the end of one that comes to it.
    fn key_before(
        network: &RoadNetwork,
        (segment, piece): (usize, usize),
    ) -> Option<(usize, usize)> {
        if let Some(before) = piece.checked_sub(1) {
            return Some((segment, before));
        }
        let feeder = *network.segments[segment].feeders.first()?;
        let length = network.segment_length(feeder);
        // The last one has at least one step.
        let last = ((length - STEP).max(0.0) / (STEP * STEPS_PER_PIECE as f64)) as usize;
        Some((feeder, last))
    }

    fn find_heights(
        &self,
        network: &RoadNetwork,
        (segment, piece): (usize, usize),
        ground: &impl RoadGround,
    ) -> Option<Vec<f64>> {
        let start = (piece * STEPS_PER_PIECE) as f64 * STEP;
        let length = network.segment_length(segment);
        let places: Vec<DVec2> = (0..=STEPS_PER_PIECE)
            .map(|step| start + step as f64 * STEP)
            .take_while(|distance| *distance < length + STEP)
            .map(|distance| {
                network.position(RoadPlace {
                    segment,
                    distance: distance.min(length),
                })
            })
            .collect();
        let middle = places[places.len() / 2];
        let middle_height = ground.ground_height(middle)?;
        let mut floors = Vec::new();
        let road = RoadPiece {
            middle: DVec3::new(middle.x, middle_height, middle.y),
            reach: STEP * STEPS_PER_PIECE as f64 * 0.6,
            places: &places,
        };
        ground.add_floors_along(&road, &mut floors);
        // The road goes on from the piece before, which may be on a bridge.
        let mut last = Self::key_before(network, (segment, piece))
            .and_then(|before| self.pieces.get(&before))
            .and_then(|before| before.heights.last().copied());
        let mut heights = Vec::with_capacity(places.len());
        for place in &places {
            let ground_height = ground.ground_height(*place)?;
            let limit = last.unwrap_or(ground_height) + LARGEST_RISE;
            let position = DVec3::new(place.x, ground_height, place.y);
            let height = floors
                .iter()
                .filter_map(|triangle| floor_height(triangle, position))
                .filter(|height| *height <= limit)
                .fold(ground_height.min(limit.max(ground_height)), f64::max);
            last = Some(height);
            heights.push(height);
        }
        Some(smoothed(&heights))
    }
}

/// A car does not feel each step between two triangles. Both ends stay.
fn smoothed(heights: &[f64]) -> Vec<f64> {
    (0..heights.len())
        .map(|index| {
            let reach = index.min(heights.len() - 1 - index).min(2);
            let around = &heights[index - reach..=index + reach];
            around.iter().sum::<f64>() / around.len() as f64
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use railer_scenery::terrain::GroundSurface;
    use railer_scenery::terrain::test_support::test_route;

    use super::*;

    /// The track of the test route goes north from the origin, on the ground.
    #[test]
    fn a_road_meets_the_rails_only_at_a_level_crossing() {
        let (_, track, _) = test_route();
        let chords = TrackChords::new(&track);
        let road = |from: [f64; 2], to: [f64; 2]| Road {
            shape: vec![DVec2::from(from), DVec2::from(to)],
            surface: GroundSurface::Asphalt,
            width: 6.0,
            lane_count: 2,
            is_main: false,
        };
        let across = road([-80.0, -150.0], [90.0, -150.0]);
        let roads = [
            road([-80.0, -50.0], [90.0, -50.0]),
            across.clone(),
            road([20.0, 0.0], [20.0, -200.0]),
        ];
        let crossing = CrossingPlace {
            id: 1,
            position: dvec2(0.0, -150.0),
            direction: DVec2::X,
            half_length: 6.0,
            half_width: 3.0,
        };
        let kept =
            roads_clear_of_track(roads.iter(), (&track, &[]), &chords, &[], &[crossing], &[]);
        assert_eq!(kept, [across, roads[2].clone()]);
        let none = roads_clear_of_track(roads.iter(), (&track, &[]), &chords, &[], &[], &[]);
        assert_eq!(none, [roads[2].clone()]);
    }
}
