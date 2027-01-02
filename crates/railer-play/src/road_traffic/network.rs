//! The lanes that cars drive on, built once from the roads near the track.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use glam::DVec2;
use railer_scenery::terrain::{GroundSurface, Road};

use super::cars::RoadPlace;

/// Metres. Narrower roads carry no traffic.
const NARROWEST_ROAD: f64 = 4.5;
/// Metres per second.
const MAIN_ROAD_SPEED: f64 = 70.0 / 3.6;
const OTHER_ROAD_SPEED: f64 = 45.0 / 3.6;
const SLOWEST_BEND_SPEED: f64 = 3.0;
/// Metres per second squared.
const LATERAL_ACCELERATION: f64 = 2.0;
const BEND_BRAKING: f64 = 1.5;
/// Metres between the samples of the speed of a lane.
const SPEED_STEP: f64 = 4.0;
/// Metres. Longest piece of a lane.
const LONGEST_PIECE: f64 = 4.0;
/// Metres on each side of a corner of a road that are rounded, at most.
const CORNER_TANGENT: f64 = 6.0;
const CORNER_STEPS: usize = 8;
/// Metres cut from a lane where it meets others, for the curve that joins them.
const JUNCTION_TRIM: f64 = 6.0;
const CONNECTOR_STEPS: usize = 10;
/// Metres. Shorter pieces are dropped.
const SHORTEST_PIECE: f64 = 0.05;
/// Cosine of the largest angle between a lane and the road of a level crossing: 35 degrees.
const CROSSING_ALIGNMENT: f64 = 0.819;
const CROSSING_CELL: f64 = 50.0;
/// Metres of lane that are filled with cars together.
const CHUNK_LENGTH: f64 = 100.0;
pub(super) const CHUNK_CELL: f64 = 200.0;

/// A level crossing, as the cars see it. Positions are x and z in the world.
#[derive(Clone, Copy, Debug)]
pub struct CrossingPlace {
    pub id: u32,
    pub position: DVec2,
    /// Along the road, of length 1.
    pub direction: DVec2,
    /// Metres from the middle to the stop line.
    pub half_length: f64,
    pub half_width: f64,
}

/// Where a lane crosses the rails, in metres from its start. It can reach before and after the lane.
#[derive(Clone, Copy, Debug)]
pub(super) struct LaneZone {
    pub id: u32,
    pub stop: f64,
    pub end: f64,
}

/// Metres: the longest car with room before and behind it.
const SHORTEST_WAITING_LANE: f64 = 14.0;

/// A lane of a road, or the curve that joins two lanes.
#[derive(Debug)]
pub(super) struct Segment {
    points: Vec<DVec2>,
    /// From the start to each point.
    distances: Vec<f64>,
    /// Every `speed_step` metres, in metres per second.
    speeds: Vec<f64>,
    speed_step: f64,
    pub next: Vec<usize>,
    /// The lanes that lead to this lane, or to this curve.
    pub feeders: Vec<usize>,
    pub zones: Vec<LaneZone>,
    /// For a curve across a junction.
    pub junction: Option<usize>,
    /// For a lane too short for a car to wait on it: the junction that it is a part of.
    pub link: Option<usize>,
    pub is_main: bool,
    /// Of the road, in metres per second, before the bends.
    pub limit: f64,
    /// Empty for a curve.
    pub chunks: Range<usize>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Chunk {
    pub lane: usize,
    pub start: f64,
    pub end: f64,
    pub middle: DVec2,
}

pub struct RoadNetwork {
    pub(super) segments: Vec<Segment>,
    /// The curves of each junction, and the short lanes inside it.
    pub(super) junctions: Vec<Vec<usize>>,
    pub(super) chunks: Vec<Chunk>,
    /// The chunks whose middle is in each square of `CHUNK_CELL`.
    pub(super) chunk_cells: BTreeMap<(i32, i32), Vec<usize>>,
}

impl Segment {
    fn new(mut points: Vec<DVec2>, limit: f64, is_main: bool) -> Self {
        // A road that is almost a point still needs a direction.
        if points.len() < 2 {
            points.push(points[0] + DVec2::new(0.1, 0.0));
        }
        let mut distances = Vec::with_capacity(points.len());
        let mut length = 0.0;
        distances.push(0.0);
        for pair in points.windows(2) {
            length += pair[0].distance(pair[1]);
            distances.push(length);
        }
        let mut segment = Self {
            points,
            distances,
            speeds: Vec::new(),
            speed_step: SPEED_STEP,
            next: Vec::new(),
            feeders: Vec::new(),
            link: None,
            zones: Vec::new(),
            junction: None,
            is_main,
            limit,
            chunks: 0..0,
        };
        segment.compute_speeds();
        segment
    }

    /// Slower in bends, and before them.
    fn compute_speeds(&mut self) {
        let count = (self.length() / SPEED_STEP).ceil().max(1.0) as usize;
        let step = self.length() / count as f64;
        let directions: Vec<DVec2> = (0..count)
            .map(|index| {
                let from = self.position_at(step * index as f64);
                let to = self.position_at(step * (index + 1) as f64);
                (to - from).normalize_or_zero()
            })
            .collect();
        let mut speeds = vec![self.limit; count + 1];
        for (index, pair) in directions.windows(2).enumerate() {
            let curvature = pair[0].angle_to(pair[1]).abs() / step;
            if curvature > 0.0 {
                let speed = (LATERAL_ACCELERATION / curvature).sqrt();
                speeds[index + 1] = speed.clamp(SLOWEST_BEND_SPEED, self.limit);
            }
        }
        for index in (0..count).rev() {
            let reachable = (speeds[index + 1].powi(2) + 2.0 * BEND_BRAKING * step).sqrt();
            speeds[index] = speeds[index].min(reachable);
        }
        self.speeds = speeds;
        self.speed_step = step;
    }

    pub fn length(&self) -> f64 {
        self.distances[self.distances.len() - 1]
    }

    /// The piece that holds this distance, and how far in it, from 0 to 1.
    fn locate(&self, distance: f64) -> (usize, f64) {
        let after = self
            .distances
            .partition_point(|known| *known <= distance)
            .clamp(1, self.distances.len() - 1);
        let (start, end) = (self.distances[after - 1], self.distances[after]);
        let share = if end > start {
            ((distance - start) / (end - start)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (after - 1, share)
    }

    pub fn position_at(&self, distance: f64) -> DVec2 {
        let (piece, share) = self.locate(distance);
        self.points[piece].lerp(self.points[piece + 1], share)
    }

    pub fn direction_at(&self, distance: f64) -> DVec2 {
        let (piece, _) = self.locate(distance);
        (self.points[piece + 1] - self.points[piece]).normalize_or_zero()
    }

    pub fn speed_at(&self, distance: f64) -> f64 {
        let last = self.speeds.len() - 1;
        let place = (distance / self.speed_step).clamp(0.0, last as f64);
        let index = (place as usize).min(last.saturating_sub(1));
        let share = place - index as f64;
        let next = self.speeds[(index + 1).min(last)];
        self.speeds[index] + (next - self.speeds[index]) * share
    }

    /// Metres from the start to the point of the lane that is the closest to a place.
    fn closest_distance(&self, place: DVec2) -> (f64, f64) {
        let mut best = (0.0, f64::INFINITY);
        for (index, pair) in self.points.windows(2).enumerate() {
            let (point, share) = closest_on_line(place, pair[0], pair[1]);
            let gap = place.distance(point);
            if gap < best.1 {
                let start = self.distances[index];
                best = (start + (self.distances[index + 1] - start) * share, gap);
            }
        }
        best
    }
}

impl RoadNetwork {
    /// Keeps whole the roads that come within `reach` metres of a track point. Positions are x and z in
    /// the world.
    pub fn new(
        roads: &[Road],
        crossings: &[CrossingPlace],
        track_points: &[DVec2],
        reach: f64,
    ) -> Self {
        let kept = roads_near(roads, track_points, reach);
        // The roads that start or end at each place, with true for their end.
        let mut nodes: BTreeMap<(i64, i64), Vec<(usize, bool)>> = BTreeMap::new();
        for (index, (_, shape)) in kept.iter().enumerate() {
            nodes.entry(key(shape[0])).or_default().push((index, false));
            let last = shape[shape.len() - 1];
            nodes.entry(key(last)).or_default().push((index, true));
        }
        let mut crossing_cells: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
        for (index, crossing) in crossings.iter().enumerate() {
            let place = cell(crossing.position, CROSSING_CELL);
            crossing_cells.entry(place).or_default().push(index);
        }

        // Lane `2 * road` goes along the road, lane `2 * road + 1` comes back.
        let mut segments = Vec::with_capacity(kept.len() * 2);
        for (road, shape) in &kept {
            let centre = round_corners(shape);
            let reversed: Vec<DVec2> = centre.iter().rev().copied().collect();
            let is_joined = |end: DVec2| nodes.get(&key(end)).is_some_and(|roads| roads.len() > 1);
            for centre in [centre, reversed] {
                let joins = [centre[0], centre[centre.len() - 1]].map(is_joined);
                segments.push(lane(road, &centre, joins, crossings, &crossing_cells));
            }
        }

        let mut junctions: Vec<Vec<usize>> = Vec::new();
        for ends in nodes.values().filter(|ends| ends.len() > 1) {
            let junction = (ends.len() > 2).then_some(junctions.len());
            let mut curves = Vec::new();
            for &(road, is_end) in ends {
                let incoming = 2 * road + usize::from(!is_end);
                for &(other, is_other_end) in ends {
                    let outgoing = 2 * other + usize::from(is_other_end);
                    // No U turn.
                    if outgoing == incoming ^ 1 {
                        continue;
                    }
                    let mut curve = connector(&segments[incoming], &segments[outgoing]);
                    curve.junction = junction;
                    curve.next = vec![outgoing];
                    curve.feeders = vec![incoming];
                    let number = segments.len();
                    segments.push(curve);
                    segments[incoming].next.push(number);
                    segments[outgoing].feeders.push(incoming);
                    curves.push(number);
                }
            }
            if junction.is_some() {
                junctions.push(curves);
            }
        }

        merge_close_junctions(&mut segments, &mut junctions, kept.len() * 2);

        let mut chunks = Vec::new();
        let mut chunk_cells: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
        for (number, segment) in segments.iter_mut().take(kept.len() * 2).enumerate() {
            let count = (segment.length() / CHUNK_LENGTH).ceil().max(1.0) as usize;
            let length = segment.length() / count as f64;
            let first = chunks.len();
            for index in 0..count {
                let start = length * index as f64;
                let middle = segment.position_at(start + length / 2.0);
                chunk_cells
                    .entry(cell(middle, CHUNK_CELL))
                    .or_default()
                    .push(chunks.len());
                chunks.push(Chunk {
                    lane: number,
                    start,
                    end: start + length,
                    middle,
                });
            }
            segment.chunks = first..chunks.len();
        }
        Self {
            segments,
            junctions,
            chunks,
            chunk_cells,
        }
    }
}

impl RoadNetwork {
    /// Without any road that carries traffic.
    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }

    /// x and z in the world.
    pub fn position(&self, place: RoadPlace) -> DVec2 {
        self.segments[place.segment].position_at(place.distance)
    }

    pub fn segment_length(&self, segment: usize) -> f64 {
        self.segments[segment].length()
    }
}

/// Junctions so close that no car can stand between them are crossed in one go. Two cars could otherwise
/// each have one of them and wait for the other.
fn merge_close_junctions(
    segments: &mut [Segment],
    junctions: &mut [Vec<usize>],
    lane_count: usize,
) {
    for lane in 0..lane_count {
        let junction_of = |curves: &[usize]| curves.iter().find_map(|&one| segments[one].junction);
        let after = junction_of(&segments[lane].next);
        // The lane that comes back leaves by the same junction.
        let before = junction_of(&segments[lane ^ 1].next);
        let (Some(before), Some(after)) = (before, after) else {
            continue;
        };
        // Nor on either side of the rails: two cars that come from both sides would each have a junction
        // and wait for the other one.
        let length = segments[lane].length();
        let mut zones: Vec<[f64; 2]> = segments[lane]
            .zones
            .iter()
            .map(|zone| [zone.stop, zone.end])
            .collect();
        zones.sort_by(|first, second| first[0].total_cmp(&second[0]));
        let mut free_from = 0.0_f64;
        let mut longest_stand = 0.0_f64;
        for [stop, end] in zones {
            longest_stand = longest_stand.max(stop - free_from);
            free_from = free_from.max(end);
        }
        if longest_stand.max(length - free_from) > SHORTEST_WAITING_LANE {
            continue;
        }
        let (kept, merged) = (before.min(after), before.max(after));
        if kept != merged {
            let moved = std::mem::take(&mut junctions[merged]);
            for &member in &moved {
                let segment = &mut segments[member];
                for known in [&mut segment.junction, &mut segment.link] {
                    if known.is_some() {
                        *known = Some(kept);
                    }
                }
            }
            junctions[kept].extend(moved);
        }
        segments[lane].link = Some(kept);
        junctions[kept].push(lane);
    }
}

pub(super) fn cell(place: DVec2, size: f64) -> (i32, i32) {
    let cell = (place / size).floor();
    (cell.x as i32, cell.y as i32)
}

/// To the centimetre, as in the file of paving.
fn key(place: DVec2) -> (i64, i64) {
    (
        (place.x * 100.0).round() as i64,
        (place.y * 100.0).round() as i64,
    )
}

/// The point of a line that is the closest to a place, and its share of the way along the line.
fn closest_on_line(place: DVec2, start: DVec2, end: DVec2) -> (DVec2, f64) {
    let along = end - start;
    let length_squared = along.length_squared();
    let share = if length_squared > 0.0 {
        ((place - start).dot(along) / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (start + along * share, share)
}

/// Without points that follow each other at the same place. Both ends stay.
fn without_repeats(points: impl IntoIterator<Item = DVec2>) -> Vec<DVec2> {
    let mut kept: Vec<DVec2> = Vec::new();
    let mut last = None;
    for point in points {
        if kept
            .last()
            .is_none_or(|known| known.distance(point) > SHORTEST_PIECE)
        {
            kept.push(point);
        }
        last = Some(point);
    }
    if kept.len() > 1
        && let (Some(end), Some(known)) = (last, kept.last_mut())
    {
        *known = end;
    }
    kept
}

/// The roads that can carry traffic and come near the track, each with its shape.
fn roads_near<'a>(
    roads: &'a [Road],
    track_points: &[DVec2],
    reach: f64,
) -> Vec<(&'a Road, Vec<DVec2>)> {
    let size = 2.0 * reach.max(50.0);
    let mut grid: BTreeMap<(i32, i32), Vec<DVec2>> = BTreeMap::new();
    for point in track_points {
        grid.entry(cell(*point, size)).or_default().push(*point);
    }
    let is_near = |start: DVec2, end: DVec2| {
        let count = (start.distance(end) / (size / 2.0)).ceil().max(1.0) as usize;
        (0..count).any(|index| {
            let from = start.lerp(end, index as f64 / count as f64);
            let to = start.lerp(end, (index + 1) as f64 / count as f64);
            let (east, south) = cell(from.midpoint(to), size);
            (east - 1..=east + 1).any(|east| {
                (south - 1..=south + 1).any(|south| {
                    grid.get(&(east, south)).is_some_and(|points| {
                        points.iter().any(|point| {
                            point.distance(closest_on_line(*point, from, to).0) <= reach
                        })
                    })
                })
            })
        })
    };
    roads
        .iter()
        .filter(|road| {
            road.width >= NARROWEST_ROAD
                && road.lane_count > 1
                && road.surface != GroundSurface::Gravel
        })
        .map(|road| (road, without_repeats(road.shape.iter().copied())))
        .filter(|(_, shape)| {
            shape.len() > 1 && shape.windows(2).any(|pair| is_near(pair[0], pair[1]))
        })
        .collect()
}

/// Replaces each corner of the line with a curve, so that the heading changes little by little.
fn round_corners(points: &[DVec2]) -> Vec<DVec2> {
    let mut rounded = vec![points[0]];
    for corner in points.windows(3) {
        let [before, middle, after] = [corner[0], corner[1], corner[2]];
        let tangent = |end: DVec2| {
            let length = middle.distance(end);
            middle.lerp(end, (CORNER_TANGENT / length).min(0.5))
        };
        let (from, to) = (tangent(before), tangent(after));
        rounded.extend((0..=CORNER_STEPS).map(|step| {
            let share = step as f64 / CORNER_STEPS as f64;
            from.lerp(middle, share).lerp(middle.lerp(to, share), share)
        }));
    }
    rounded.push(points[points.len() - 1]);
    without_repeats(rounded)
}

/// The line moved to the right of who follows it.
fn offset_to_right(points: &[DVec2], offset: f64) -> Vec<DVec2> {
    let direction = |from: usize| (points[from + 1] - points[from]).normalize_or_zero();
    let last = points.len() - 1;
    (0..=last)
        .map(|index| {
            let before = direction(index.saturating_sub(1).min(last - 1));
            let after = direction(index.min(last - 1));
            // With north at -z, `perp` points to the right.
            let normal = (before.perp() + after.perp()).normalize_or(after.perp());
            let stretch = 1.0 / normal.dot(after.perp()).max(0.5);
            points[index] + normal * offset * stretch
        })
        .collect()
}

/// With no piece longer than `LONGEST_PIECE`.
fn resample(points: &[DVec2]) -> Vec<DVec2> {
    let mut result = vec![points[0]];
    for pair in points.windows(2) {
        let count = (pair[0].distance(pair[1]) / LONGEST_PIECE).ceil().max(1.0) as usize;
        result.extend((1..=count).map(|index| pair[0].lerp(pair[1], index as f64 / count as f64)));
    }
    without_repeats(result)
}

/// The part of the line between two distances from its start.
fn cut(line: &Segment, start: f64, end: f64) -> Vec<DVec2> {
    let inside = line
        .points
        .iter()
        .zip(&line.distances)
        .filter(|(_, distance)| **distance > start && **distance < end)
        .map(|(point, _)| *point);
    let points = std::iter::once(line.position_at(start))
        .chain(inside)
        .chain(std::iter::once(line.position_at(end)));
    without_repeats(points)
}

/// `joins` tells whether other roads continue from the start and from the end of the lane.
fn lane(
    road: &Road,
    centre: &[DVec2],
    joins: [bool; 2],
    crossings: &[CrossingPlace],
    crossing_cells: &BTreeMap<(i32, i32), Vec<usize>>,
) -> Segment {
    let limit = if road.is_main {
        MAIN_ROAD_SPEED
    } else {
        OTHER_ROAD_SPEED
    };
    let points = resample(&offset_to_right(centre, road.width / 4.0));
    let whole = Segment::new(points, limit, road.is_main);
    let length = whole.length();
    let [start_trim, end_trim] = joins.map(|is_joined| {
        if is_joined {
            JUNCTION_TRIM.min(0.4 * length)
        } else {
            0.0
        }
    });

    let mut near: BTreeSet<usize> = BTreeSet::new();
    for point in &whole.points {
        let (east, south) = cell(*point, CROSSING_CELL);
        for east in east - 1..=east + 1 {
            for south in south - 1..=south + 1 {
                near.extend(crossing_cells.get(&(east, south)).into_iter().flatten());
            }
        }
    }
    let mut zones: Vec<LaneZone> = near
        .into_iter()
        .filter_map(|index| {
            let crossing = &crossings[index];
            let (distance, gap) = whole.closest_distance(crossing.position);
            let alignment = whole.direction_at(distance).dot(crossing.direction).abs();
            (gap <= crossing.half_width && alignment >= CROSSING_ALIGNMENT).then_some(LaneZone {
                id: crossing.id,
                stop: distance - crossing.half_length - start_trim,
                end: distance + crossing.half_length - start_trim,
            })
        })
        .collect();
    zones.sort_by(|first, second| first.stop.total_cmp(&second.stop));

    let mut lane = if start_trim > 0.0 || end_trim > 0.0 {
        let points = cut(&whole, start_trim, length - end_trim);
        Segment::new(points, limit, road.is_main)
    } else {
        whole
    };
    lane.zones = zones;
    lane
}

/// A curve from the end of a lane to the start of another one.
fn connector(from: &Segment, to: &Segment) -> Segment {
    let (start, end) = (from.position_at(from.length()), to.position_at(0.0));
    let handle = 0.4 * start.distance(end);
    let first = start + from.direction_at(from.length()) * handle;
    let second = end - to.direction_at(0.0) * handle;
    let points = without_repeats((0..=CONNECTOR_STEPS).map(|step| {
        let share = step as f64 / CONNECTOR_STEPS as f64;
        let [a, b, c] = [
            start.lerp(first, share),
            first.lerp(second, share),
            second.lerp(end, share),
        ];
        a.lerp(b, share).lerp(b.lerp(c, share), share)
    }));
    let points = if points.len() > 1 {
        points
    } else {
        vec![start, start + from.direction_at(from.length()) * 0.1]
    };
    Segment::new(points, from.limit.min(to.limit), from.is_main && to.is_main)
}
