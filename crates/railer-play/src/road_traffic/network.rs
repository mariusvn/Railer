//! The lanes that cars drive on, built once from the roads near the track.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use glam::DVec2;
use railer_scenery::terrain::{GroundSurface, Road};

use super::cars::RoadPlace;

/// Metres. Narrower roads carry no traffic: these are paths and cycle tracks.
const NARROWEST_ROAD: f64 = 2.8;
/// Metres. On narrower roads two cars do not pass each other, and on a wider one they do, even when it is
/// said to have a single lane.
const NARROWEST_TWO_WAY_ROAD: f64 = 4.5;
const SURE_TWO_WAY_WIDTH: f64 = 5.0;
/// Of `reach`: a road that ends farther from the track goes on out of sight.
const OUTER_SHARE: f64 = 0.6;
/// Metres per second.
const MAIN_ROAD_SPEED: f64 = 70.0 / 3.6;
const OTHER_ROAD_SPEED: f64 = 45.0 / 3.6;
const ONE_WAY_SPEED: f64 = 30.0 / 3.6;
/// Cars per kilometre and direction at the busiest hour.
const MAIN_ROAD_CARS: f64 = 9.0;
const OTHER_ROAD_CARS: f64 = 4.0;
const ONE_WAY_CARS: f64 = 2.5;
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
/// The same where roads meet at a sharp angle, at most: until two cars can pass between them.
const LONGEST_TRIM: f64 = 32.0;
const TRIM_STEP: f64 = 2.0;
const PASSING_WIDTH: f64 = 2.5;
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
    /// Cars per kilometre at the busiest hour. None on a curve, nor the wrong way of a street.
    pub busiest: f64,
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
            busiest: 0.0,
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
        let kept = choose_ways(roads_near(roads, track_points, reach), track_points, reach);
        // The roads that start or end at each place, with true for their end.
        let mut nodes: BTreeMap<(i64, i64), Vec<(usize, bool)>> = BTreeMap::new();
        for (index, KeptRoad { shape, .. }) in kept.iter().enumerate() {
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
        for KeptRoad { road, shape, ways } in &kept {
            let centre = round_corners(shape);
            let reversed: Vec<DVec2> = centre.iter().rev().copied().collect();
            let number = segments.len() / 2;
            let [start, end] = [false, true].map(|is_end| {
                let place = if is_end { shape.len() - 1 } else { 0 };
                let roads = nodes.get(&key(shape[place])).map_or(&[][..], Vec::as_slice);
                junction_trim(&kept, (number, is_end), roads)
            });
            for (centre, trims) in [(centre, [start, end]), (reversed, [end, start])] {
                segments.push(lane(
                    (road, *ways == Ways::Both),
                    &centre,
                    trims,
                    crossings,
                    &crossing_cells,
                ));
            }
        }

        let mut junctions: Vec<Vec<usize>> = Vec::new();
        // The junction at the start of each lane.
        let mut starts: Vec<Option<usize>> = vec![None; kept.len() * 2];
        let mut is_open: Vec<bool> = (0..kept.len() * 2)
            .map(|lane| kept[lane / 2].ways.allows(lane))
            .collect();
        for ends in nodes.values().filter(|ends| ends.len() > 1) {
            let junction = (ends.len() > 2).then_some(junctions.len());
            let mut curves = Vec::new();
            for &(road, is_end) in ends {
                let incoming = 2 * road + usize::from(!is_end);
                if !is_open[incoming] {
                    continue;
                }
                for &(other, is_other_end) in ends {
                    let outgoing = 2 * other + usize::from(is_other_end);
                    // No U turn.
                    if outgoing == incoming ^ 1 || !is_open[outgoing] {
                        continue;
                    }
                    starts[outgoing] = junction;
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

        let track = Grid::new(track_points, reach.max(50.0));
        close_dead_ends(&mut segments, &mut is_open, |end| {
            !track.is_near(end, OUTER_SHARE * reach)
        });
        merge_close_junctions(&mut segments, &mut junctions, &starts);

        let mut chunks = Vec::new();
        let mut chunk_cells: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
        for (number, segment) in segments.iter_mut().take(kept.len() * 2).enumerate() {
            if !is_open[number] {
                continue;
            }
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

/// Nobody turns back at the end of a road: a car would stop there for ever, then others behind it. So no car
/// goes where every way ends near the track. Those that end far from it go on out of sight.
fn close_dead_ends(
    segments: &mut [Segment],
    is_open: &mut [bool],
    is_outside: impl Fn(DVec2) -> bool,
) {
    let mut ended: Vec<usize> = (0..is_open.len())
        .filter(|&lane| is_open[lane] && segments[lane].next.is_empty())
        .filter(|&lane| !is_outside(segments[lane].points[segments[lane].points.len() - 1]))
        .collect();
    while let Some(lane) = ended.pop() {
        is_open[lane] = false;
        for feeder in std::mem::take(&mut segments[lane].feeders) {
            let mut next = std::mem::take(&mut segments[feeder].next);
            next.retain(|&curve| segments[curve].next[0] != lane);
            if next.is_empty() && is_open[feeder] {
                ended.push(feeder);
            }
            segments[feeder].next = next;
        }
    }
}

/// Junctions so close that no car can stand between them are crossed in one go. Two cars could otherwise
/// each have one of them and wait for the other.
fn merge_close_junctions(
    segments: &mut [Segment],
    junctions: &mut [Vec<usize>],
    starts: &[Option<usize>],
) {
    // Of each junction, the one that it became a part of.
    let mut moved_to: Vec<Option<usize>> = vec![None; junctions.len()];
    for (lane, start) in starts.iter().enumerate() {
        let junction_of = |curves: &[usize]| curves.iter().find_map(|&one| segments[one].junction);
        let after = junction_of(&segments[lane].next);
        // One of its curves may have been given to another junction since.
        let before = start.map(|start| {
            let mut merged = start;
            while let Some(next) = moved_to[merged] {
                merged = next;
            }
            merged
        });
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
            moved_to[merged] = Some(kept);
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

/// Where cars go on a road.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Ways {
    Both,
    /// From the start of its shape to the end.
    Along,
    Back,
}

impl Ways {
    /// Lanes are numbered by two: along the road, then back.
    fn allows(self, lane: usize) -> bool {
        match self {
            Self::Both => true,
            Self::Along => lane.is_multiple_of(2),
            Self::Back => !lane.is_multiple_of(2),
        }
    }
}

struct KeptRoad<'a> {
    road: &'a Road,
    shape: Vec<DVec2>,
    ways: Ways,
}

/// The data does not say which way a street goes. Each narrow one gets a way such that cars can always go on:
/// in a loop of streets, one can follow all those found first then come back by the others (Robbins, 1939).
/// Those without any loop are left out, since no car could come back from them.
fn choose_ways<'a>(
    roads: Vec<(&'a Road, Vec<DVec2>)>,
    track_points: &[DVec2],
    reach: f64,
) -> Vec<KeptRoad<'a>> {
    const OUTSIDE: usize = 0;
    let mut numbers: BTreeMap<(i64, i64), usize> = BTreeMap::new();
    let mut places = vec![DVec2::ZERO];
    let mut ends: Vec<[usize; 2]> = roads
        .iter()
        .map(|(_, shape)| {
            [shape[0], shape[shape.len() - 1]].map(|place| {
                *numbers.entry(key(place)).or_insert_with(|| {
                    places.push(place);
                    places.len() - 1
                })
            })
        })
        .collect();
    let mut degrees = vec![0; places.len()];
    for node in ends.iter().flatten() {
        degrees[*node] += 1;
    }
    let track = Grid::new(track_points, reach.max(50.0));
    // Far from the track, the roads of the whole country join those that end.
    for node in 1..places.len() {
        if degrees[node] == 1 && !track.is_near(places[node], OUTER_SHARE * reach) {
            ends.push([node, OUTSIDE]);
        }
    }
    let mut roads_of: Vec<Vec<usize>> = vec![Vec::new(); places.len()];
    for (road, [from, to]) in ends.iter().enumerate() {
        roads_of[*from].push(road);
        roads_of[*to].push(road);
    }

    // Depth first. `lowest` is the first node that the ones found after a node lead back to.
    let mut orders = vec![0_usize; places.len()];
    let mut lowest = vec![0_usize; places.len()];
    let mut chosen: Vec<Option<Ways>> = vec![None; ends.len()];
    let mut is_alone = vec![false; ends.len()];
    let mut count = 0;
    for first in 0..places.len() {
        if orders[first] > 0 {
            continue;
        }
        count += 1;
        (orders[first], lowest[first]) = (count, count);
        // The node, the road that led there, and how many of its roads were seen.
        let mut stack: Vec<(usize, Option<usize>, usize)> = vec![(first, None, 0)];
        while let Some((node, arrival, seen)) = stack.last_mut() {
            let (node, arrival) = (*node, *arrival);
            let Some(&road) = roads_of[node].get(*seen) else {
                stack.pop();
                if let (Some(road), Some((before, ..))) = (arrival, stack.last()) {
                    lowest[*before] = lowest[*before].min(lowest[node]);
                    is_alone[road] = lowest[node] > orders[*before];
                }
                continue;
            };
            *seen += 1;
            if chosen[road].is_some() {
                continue;
            }
            let [from, to] = ends[road];
            let (way, next) = if from == node {
                (Ways::Along, to)
            } else {
                (Ways::Back, from)
            };
            chosen[road] = Some(way);
            if orders[next] == 0 {
                count += 1;
                (orders[next], lowest[next]) = (count, count);
                stack.push((next, Some(road), 0));
            } else {
                lowest[node] = lowest[node].min(orders[next]);
            }
        }
    }
    roads
        .into_iter()
        .enumerate()
        .filter_map(|(index, (road, shape))| {
            let ways = if is_two_way(road) {
                Ways::Both
            } else {
                chosen[index].filter(|_| !is_alone[index])?
            };
            Some(KeptRoad { road, shape, ways })
        })
        .collect()
}

fn is_two_way(road: &Road) -> bool {
    road.width >= SURE_TWO_WAY_WIDTH || road.lane_count > 1 && road.width >= NARROWEST_TWO_WAY_ROAD
}

/// To find the points near a place.
struct Grid {
    size: f64,
    cells: BTreeMap<(i32, i32), Vec<DVec2>>,
}

impl Grid {
    fn new(points: &[DVec2], size: f64) -> Self {
        let mut cells: BTreeMap<(i32, i32), Vec<DVec2>> = BTreeMap::new();
        for point in points {
            cells.entry(cell(*point, size)).or_default().push(*point);
        }
        Self { size, cells }
    }

    /// `reach` is not more than the size of a cell.
    fn is_near(&self, place: DVec2, reach: f64) -> bool {
        let (east, south) = cell(place, self.size);
        (east - 1..=east + 1)
            .flat_map(|east| (south - 1..=south + 1).map(move |south| (east, south)))
            .filter_map(|cell| self.cells.get(&cell))
            .flatten()
            .any(|point| point.distance(place) <= reach)
    }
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
        .filter(|road| road.width >= NARROWEST_ROAD && road.surface != GroundSurface::Gravel)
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

/// Metres to cut from an end of a road, among those that meet there.
fn junction_trim(kept: &[KeptRoad<'_>], own: (usize, bool), roads: &[(usize, bool)]) -> f64 {
    let from_end = |(road, is_end): (usize, bool), distance: f64| {
        let shape = &kept[road].shape;
        let mut left = distance;
        let mut place = shape[if is_end { shape.len() - 1 } else { 0 }];
        for index in 1..shape.len() {
            let next = shape[if is_end {
                shape.len() - 1 - index
            } else {
                index
            }];
            let length = place.distance(next);
            if length >= left {
                return place.lerp(next, left / length);
            }
            left -= length;
            place = next;
        }
        place
    };
    let half_width = |road: usize| match kept[road].ways {
        Ways::Both => kept[road].road.width / 4.0,
        Ways::Along | Ways::Back => 0.0,
    };
    let others = roads.iter().filter(|other| **other != own);
    others
        .map(|&other| {
            let needed = half_width(own.0) + half_width(other.0) + PASSING_WIDTH;
            let mut trim = JUNCTION_TRIM;
            while trim < LONGEST_TRIM
                && from_end(own, trim).distance(from_end(other, trim)) < needed
            {
                trim += TRIM_STEP;
            }
            trim
        })
        .fold(0.0, f64::max)
}

/// `trims` are the metres to cut from the start and from the end, where other roads continue.
fn lane(
    (road, is_two_way): (&Road, bool),
    centre: &[DVec2],
    trims: [f64; 2],
    crossings: &[CrossingPlace],
    crossing_cells: &BTreeMap<(i32, i32), Vec<usize>>,
) -> Segment {
    let (limit, busiest) = match (road.is_main, is_two_way) {
        (true, true) => (MAIN_ROAD_SPEED, MAIN_ROAD_CARS),
        (false, true) => (OTHER_ROAD_SPEED, OTHER_ROAD_CARS),
        (true, false) => (OTHER_ROAD_SPEED, MAIN_ROAD_CARS),
        (false, false) => (ONE_WAY_SPEED, ONE_WAY_CARS),
    };
    let offset = if is_two_way { road.width / 4.0 } else { 0.0 };
    let points = resample(&offset_to_right(centre, offset));
    let whole = Segment::new(points, limit, road.is_main);
    let length = whole.length();
    let [start_trim, end_trim] = trims.map(|trim| trim.min(0.4 * length));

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
    lane.busiest = busiest;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn street(points: &[[f64; 2]], width: f64, lane_count: u8) -> Road {
        Road {
            shape: points.iter().copied().map(DVec2::from).collect(),
            surface: GroundSurface::OldAsphalt,
            width,
            lane_count,
            is_main: false,
        }
    }

    /// Blocks of 60 m between narrow streets, one wider street to get there, and a dead end.
    #[test]
    fn cars_can_always_go_on_in_narrow_streets() {
        let corner = |east: u8, south: u8| [60.0 * f64::from(east), 60.0 * f64::from(south)];
        let mut roads = Vec::new();
        for east in 0..4 {
            for south in 0..4 {
                if east < 3 {
                    roads.push(street(
                        &[corner(east, south), corner(east + 1, south)],
                        3.0,
                        1,
                    ));
                }
                if south < 3 {
                    roads.push(street(
                        &[corner(east, south + 1), corner(east, south)],
                        3.0,
                        1,
                    ));
                }
            }
        }
        roads.push(street(&[[0.0, 0.0], [-500.0, 0.0]], 5.0, 2));
        roads.push(street(&[corner(3, 3), [240.0, 200.0]], 3.0, 1));
        let network = RoadNetwork::new(&roads, &[], &[DVec2::new(90.0, 90.0)], 350.0);
        let lanes: BTreeSet<usize> = network.chunks.iter().map(|chunk| chunk.lane).collect();
        // Each street has one way, the wide one has two, and the dead end none.
        assert_eq!(lanes.len(), 24 + 2);
        for &start in &lanes {
            let mut reached = BTreeSet::from([start]);
            let mut waiting = vec![start];
            while let Some(lane) = waiting.pop() {
                for &curve in &network.segments[lane].next {
                    let next = network.segments[curve].next[0];
                    assert!(lanes.contains(&next));
                    if reached.insert(next) {
                        waiting.push(next);
                    }
                }
            }
            // From anywhere but the way out, every street can be reached.
            let is_way_out = network.segments[start].next.is_empty();
            assert!(
                is_way_out || reached.len() > 24,
                "{start}: {}",
                reached.len()
            );
        }
    }
}
