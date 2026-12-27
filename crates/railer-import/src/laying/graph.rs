//! From source tracks to chains: ways merged from one end to the other, going straight on at
//! switches.

use std::collections::{HashMap, HashSet};

use glam::DVec2;

use super::LayingWarning;
use super::alignment::{heading_of, wrap_angle};
use super::polyline::Polyline;
use crate::features::{RailwayPoint, RailwayPointKind, Track};
use crate::projection::Area;

/// Tracks do not turn more than this at a switch, in radians.
const LARGEST_DEFLECTION: f64 = 0.6;
/// Directions are measured this far from the node, because the first metres are not reliable.
const DIRECTION_REACH: f64 = 25.0;
/// Added to the deflection, so that a running line prefers itself to a siding or another track.
const SERVICE_CHANGE: f64 = 0.1;
const TRACK_CHANGE: f64 = 0.05;
/// Points that sources place on a track are exactly on one of its points.
const SAME_PLACE: f64 = 0.01;

pub(super) struct Graph<'a> {
    tracks: &'a [Track],
    pub positions: Vec<DVec2>,
    /// Neighbouring vertices, and the source track between.
    neighbours: Vec<Vec<(usize, usize)>>,
    /// Vertices where two tracks cross and are linked by switches.
    pub slips: HashSet<usize>,
}

/// A line without choice, from one end or switch to another. It is laid as a whole.
#[derive(Clone, Debug)]
pub(super) struct Chain {
    pub vertices: Vec<usize>,
    /// Source track of each edge.
    pub tracks: Vec<usize>,
    /// Whether the start and the end leave another chain, at a switch.
    pub is_attached: [bool; 2],
}

/// One end of a path between two nodes.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct PathEnd {
    path: usize,
    is_last: bool,
}

impl PathEnd {
    fn opposite(self) -> Self {
        Self {
            is_last: !self.is_last,
            ..self
        }
    }
}

impl Chain {
    pub fn is_through(&self, vertex: usize) -> bool {
        self.vertices[1..self.vertices.len() - 1].contains(&vertex)
    }

    pub fn end_vertex(&self, is_end: bool) -> usize {
        self.vertices[if is_end { self.vertices.len() - 1 } else { 0 }]
    }

    fn reverse(&mut self) {
        self.vertices.reverse();
        self.tracks.reverse();
        self.is_attached.reverse();
    }
}

/// The part of an edge inside the area, as ratios.
fn clip(start: DVec2, end: DVec2, area: &Area) -> Option<(f64, f64)> {
    let (mut first, mut last) = (0.0_f64, 1.0_f64);
    for (from, to, low, high) in [
        (start.x, end.x, area.west, area.east),
        (start.y, end.y, area.south, area.north),
    ] {
        let change = to - from;
        if change == 0.0 {
            if !(low..=high).contains(&from) {
                return None;
            }
            continue;
        }
        let (one, other) = ((low - from) / change, (high - from) / change);
        first = first.max(one.min(other));
        last = last.min(one.max(other));
    }
    (first < last).then_some((first, last))
}

impl<'a> Graph<'a> {
    pub fn new(tracks: &'a [Track], points: &[RailwayPoint], area: &Area) -> Self {
        let mut graph = Self {
            tracks,
            positions: Vec::new(),
            neighbours: Vec::new(),
            slips: HashSet::new(),
        };
        // Tracks that meet share exactly the same position.
        let mut vertices = HashMap::new();
        for (track_index, track) in tracks.iter().enumerate() {
            for edge in track.shape.windows(2) {
                let Some((first, last)) = clip(edge[0], edge[1], area) else {
                    continue;
                };
                let ends = [first, last].map(|ratio| {
                    let position = if ratio == 0.0 {
                        edge[0]
                    } else if ratio == 1.0 {
                        edge[1]
                    } else {
                        edge[0].lerp(edge[1], ratio)
                    };
                    *vertices
                        .entry([position.x.to_bits(), position.y.to_bits()])
                        .or_insert_with(|| {
                            graph.positions.push(position);
                            graph.neighbours.push(Vec::new());
                            graph.positions.len() - 1
                        })
                });
                let [start, end] = ends;
                let is_known = graph.neighbours[start]
                    .iter()
                    .any(|(vertex, _)| *vertex == end);
                if start != end && !is_known {
                    graph.neighbours[start].push((end, track_index));
                    graph.neighbours[end].push((start, track_index));
                }
            }
        }
        for vertex in 0..graph.positions.len() {
            let has_switch = || {
                points.iter().any(|point| {
                    point.kind == RailwayPointKind::Switch
                        && point.position.is_some_and(|position| {
                            position.distance(graph.positions[vertex]) < SAME_PLACE
                        })
                })
            };
            if graph.neighbours[vertex].len() == 4 && has_switch() {
                graph.slips.insert(vertex);
            }
        }
        graph
    }

    pub fn polyline(&self, vertices: &[usize]) -> Polyline {
        Polyline::new(
            vertices
                .iter()
                .map(|&vertex| self.positions[vertex])
                .collect(),
        )
    }

    fn track_between(&self, start: usize, end: usize) -> usize {
        self.neighbours[start]
            .iter()
            .find(|(vertex, _)| *vertex == end)
            .map_or(0, |(_, track)| *track)
    }

    /// Direction of the first metres of a list of vertices.
    fn direction(&self, vertices: &[usize]) -> DVec2 {
        let line = self.polyline(vertices);
        line.at(DIRECTION_REACH) - line.points[0]
    }

    pub fn chains(&self, warnings: &mut Vec<LayingWarning>) -> Vec<Chain> {
        let paths = self.paths(warnings);
        let mut ends_at: HashMap<usize, Vec<PathEnd>> = HashMap::new();
        for (path, vertices) in paths.iter().enumerate() {
            for is_last in [false, true] {
                let vertex = vertices[if is_last { vertices.len() - 1 } else { 0 }];
                ends_at
                    .entry(vertex)
                    .or_default()
                    .push(PathEnd { path, is_last });
            }
        }
        let mut links: HashMap<PathEnd, PathEnd> = HashMap::new();
        let mut attached = HashSet::new();
        for vertex in 0..self.positions.len() {
            if let Some(ends) = ends_at.get(&vertex)
                && ends.len() >= 3
            {
                self.connect(vertex, ends, &paths, &mut links, &mut attached, warnings);
            }
        }

        let mut chains = Vec::new();
        let mut used = HashSet::new();
        for path in 0..paths.len() {
            if used.contains(&path) {
                continue;
            }
            let mut start = PathEnd {
                path,
                is_last: false,
            };
            let mut seen = HashSet::from([path]);
            while let Some(&before) = links.get(&start) {
                if !seen.insert(before.path) {
                    break;
                }
                start = before.opposite();
            }

            let mut vertices = Vec::new();
            let mut current = start;
            let last = loop {
                used.insert(current.path);
                let mut path_vertices = paths[current.path].clone();
                if current.is_last {
                    path_vertices.reverse();
                }
                // Consecutive paths share a vertex.
                vertices.pop();
                vertices.extend(path_vertices);
                let end = current.opposite();
                match links.get(&end) {
                    Some(next) if !used.contains(&next.path) => current = *next,
                    _ => break end,
                }
            };
            let tracks = vertices
                .windows(2)
                .map(|pair| self.track_between(pair[0], pair[1]))
                .collect();
            chains.push(Chain {
                vertices,
                tracks,
                is_attached: [attached.contains(&start), attached.contains(&last)],
            });
        }
        chains
    }

    /// Vertices between two nodes, a node being a place where the number of tracks is not two.
    fn paths(&self, warnings: &mut Vec<LayingWarning>) -> Vec<Vec<usize>> {
        let mut paths = Vec::new();
        let mut done = HashSet::new();
        let mut visited = HashSet::new();
        for node in 0..self.positions.len() {
            if self.neighbours[node].len() == 2 {
                continue;
            }
            for &(neighbour, _) in &self.neighbours[node] {
                if done.contains(&(node, neighbour)) {
                    continue;
                }
                let (mut previous, mut current) = (node, neighbour);
                let mut path = vec![node, neighbour];
                while let [(first, _), (second, _)] = self.neighbours[current][..] {
                    let next = if first == previous { second } else { first };
                    (previous, current) = (current, next);
                    path.push(next);
                }
                done.insert((node, neighbour));
                done.insert((current, previous));
                visited.extend(path.iter().copied());
                paths.push(path);
            }
        }
        let loop_vertex = (0..self.positions.len())
            .find(|&vertex| self.neighbours[vertex].len() == 2 && !visited.contains(&vertex));
        if let Some(vertex) = loop_vertex {
            warnings.push(LayingWarning {
                position: self.positions[vertex],
                message: "closed loops without any switch are left out".to_owned(),
            });
        }
        paths
    }

    /// Chooses which paths continue each other at a node, and which ones leave by a switch.
    fn connect(
        &self,
        vertex: usize,
        ends: &[PathEnd],
        paths: &[Vec<usize>],
        links: &mut HashMap<PathEnd, PathEnd>,
        attached: &mut HashSet<PathEnd>,
        warnings: &mut Vec<LayingWarning>,
    ) {
        let position = self.positions[vertex];
        let mut warn = |message: &str| {
            warnings.push(LayingWarning {
                position,
                message: message.to_owned(),
            });
        };
        let outgoing: HashMap<PathEnd, (f64, &Track)> = ends
            .iter()
            .map(|&end| {
                let mut vertices = paths[end.path].clone();
                if end.is_last {
                    vertices.reverse();
                }
                let track = self.track_between(vertices[0], vertices[1]);
                let heading = heading_of(self.direction(&vertices));
                (end, (heading, &self.tracks[track]))
            })
            .collect();
        let deflection = |first: PathEnd, second: PathEnd| {
            wrap_angle(outgoing[&first].0 - outgoing[&second].0 + std::f64::consts::PI).abs()
        };

        let is_slip = self.slips.contains(&vertex);
        let mut free = ends.to_vec();
        let mut linked = Vec::new();
        loop {
            let mut best: Option<(f64, usize, usize)> = None;
            for second in 0..free.len() {
                for first in 0..second {
                    let angle = deflection(free[first], free[second]);
                    if angle > LARGEST_DEFLECTION {
                        continue;
                    }
                    let (_, first_track) = outgoing[&free[first]];
                    let (_, second_track) = outgoing[&free[second]];
                    let mut score = angle;
                    if first_track.service.is_none() != second_track.service.is_none() {
                        score += SERVICE_CHANGE;
                    }
                    if first_track.track != second_track.track {
                        score += TRACK_CHANGE;
                    }
                    if best.is_none_or(|(best_score, ..)| score < best_score) {
                        best = Some((score, first, second));
                    }
                }
            }
            let Some((_, first, second)) = best else {
                break;
            };
            let second = free.remove(second);
            let first = free.remove(first);
            links.insert(first, second);
            links.insert(second, first);
            linked.extend([first, second]);
            if ends.len() == 3 || is_slip {
                break;
            }
        }

        if is_slip {
            warn(
                "a slip is not supported yet: replaced by two switches on the main track, a few metres apart",
            );
        } else if ends.len() > 3 {
            warn(
                "tracks that cross are not supported yet: laid as independent tracks, without a crossing",
            );
        }
        for end in free {
            let is_possible = linked
                .iter()
                .any(|&other| deflection(end, other) <= LARGEST_DEFLECTION);
            if is_possible {
                attached.insert(end);
            } else {
                warn("a track meets the others at an impossible angle: left unconnected");
            }
        }
    }

    /// When chains wait for each other, one of them goes on over the stem of its host, which then
    /// leaves it. Returns whether something changed.
    pub fn break_deadlock(&self, waiting: &mut [Chain]) -> bool {
        for index in 0..waiting.len() {
            for is_end in [true, false] {
                if !waiting[index].is_attached[usize::from(is_end)] {
                    continue;
                }
                let vertex = waiting[index].end_vertex(is_end);
                let Some(host_index) = (0..waiting.len())
                    .find(|&other| other != index && waiting[other].is_through(vertex))
                else {
                    continue;
                };
                if !is_end {
                    waiting[index].reverse();
                }
                let mut host = waiting[host_index].clone();
                let place = |host: &Chain| {
                    host.vertices
                        .iter()
                        .position(|other| *other == vertex)
                        .unwrap_or(0)
                };
                let mut backwards = waiting[index].vertices.clone();
                backwards.reverse();
                let coming = self.direction(&backwards);
                if coming.dot(self.direction(&host.vertices[place(&host)..])) > 0.0 {
                    host.reverse();
                }
                let split = place(&host);
                let chain = &mut waiting[index];
                chain.vertices.extend(&host.vertices[split + 1..]);
                chain.tracks.extend(&host.tracks[split..]);
                chain.is_attached[1] = host.is_attached[1];
                host.vertices.truncate(split + 1);
                host.tracks.truncate(split);
                host.is_attached[1] = true;
                waiting[host_index] = host;
                return true;
            }
        }
        false
    }
}
