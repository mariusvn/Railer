//! Where nothing may grow: tracks, platforms and buildings.

use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;

use glam::{DVec2, DVec3};
use railer_sim::format::scenery::SceneryFile;
use railer_sim::format::track::{Side, StructureKind, TrackFile};
use railer_sim::track::Track;

use crate::signal_placement::{SightLine, place_signals};

/// A chord of this length stays within 2 cm of a curve of 150 m.
const PIECE_LENGTH: f64 = 5.0;
/// Metres from the axis of a track.
const TRACK_CLEARANCE: f64 = 4.0;
/// Between a crown and the axis of a track: the trains and the catenary.
const CROWN_TO_TRACK: f64 = 2.5;
/// Metres from the axis of a track to the back of a platform, with a path behind it.
// shortcut: wider than a usual platform, read its width once the format gives it.
const PLATFORM_REACH: f64 = 7.0;
/// Between a trunk and a wall.
const WALL_CLEARANCE: f64 = 0.6;
/// Metres between a crown and the line from a driver to the lamps of a signal.
const CROWN_TO_SIGHT: f64 = 0.5;
/// Share of a crown that may go over a wall or a platform.
const OVERHANG: f64 = 0.5;

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
enum PathKind {
    Track,
    Platform,
    /// From the driver to a signal.
    Sight,
}

/// A straight piece of something long.
#[derive(Clone, Copy)]
pub(super) struct PathPiece {
    start: DVec2,
    end: DVec2,
    half_width: f64,
    kind: PathKind,
}

/// Of a building.
#[derive(Clone)]
pub struct Outline {
    pub points: Arc<[DVec2]>,
    /// The box around it.
    pub low: DVec2,
    pub high: DVec2,
}

/// Positions are x and z in the world.
#[derive(Clone, Default)]
pub struct Obstacles {
    pieces: Vec<PathPiece>,
    outlines: Vec<Outline>,
}

impl PathPiece {
    /// The box around its axis.
    pub(super) fn bounds(&self) -> (DVec2, DVec2) {
        (self.start.min(self.end), self.start.max(self.end))
    }

    pub(super) fn is_track(&self) -> bool {
        self.kind == PathKind::Track
    }

    fn key(&self) -> ([u64; 5], PathKind) {
        let numbers = [
            self.start.x,
            self.start.y,
            self.end.x,
            self.end.y,
            self.half_width,
        ];
        (numbers.map(f64::to_bits), self.kind)
    }
}

impl Obstacles {
    pub fn new(track_file: &TrackFile, track: &Track, scenery: &SceneryFile) -> Self {
        let sight_lines = place_signals(track).sight_lines;
        Self::with_sight_lines(track_file, track, scenery, &sight_lines)
    }

    /// `sight_lines` are those of the signals of this track.
    pub fn with_sight_lines(
        track_file: &TrackFile,
        track: &Track,
        scenery: &SceneryFile,
        sight_lines: &[SightLine],
    ) -> Self {
        let mut obstacles = Self {
            pieces: Vec::new(),
            outlines: scenery
                .buildings
                .iter()
                .map(|building| {
                    let points: Arc<[DVec2]> =
                        building.footprint.iter().copied().map(to_world).collect();
                    let (low, high) = bounds(&points);
                    Outline { points, low, high }
                })
                .collect(),
        };
        for (id, segment) in track.segments() {
            let is_in_tunnel = |distance: f64| {
                track_file.structures.iter().any(|structure| {
                    structure.kind == StructureKind::Tunnel
                        && structure.segment == id
                        && (structure.start_distance..=structure.end_distance).contains(&distance)
                })
            };
            obstacles.add_path(
                0.0..segment.length(),
                |distance| segment.pose_at(distance).position,
                is_in_tunnel,
                0.0,
                PathKind::Track,
            );
        }
        for platform in &track_file.platforms {
            let Some(segment) = track.segment(platform.segment) else {
                continue;
            };
            let side = match platform.side {
                Side::Left => 1.0,
                Side::Right => -1.0,
            };
            obstacles.add_path(
                platform.start_distance..platform.end_distance,
                |distance| {
                    // The axes of a track go to its left, up and forward.
                    let pose = segment.pose_at(distance);
                    pose.position + pose.orientation * DVec3::X * side * PLATFORM_REACH / 2.0
                },
                |_| false,
                PLATFORM_REACH / 2.0,
                PathKind::Platform,
            );
        }
        obstacles
            .pieces
            .extend(sight_lines.iter().map(|sight| PathPiece {
                start: sight.lamps,
                end: sight.eye,
                // The clearance of the tracks is wider, and goes with the crown in the same way.
                half_width: sight.half_width + CROWN_TO_SIGHT - CROWN_TO_TRACK,
                kind: PathKind::Sight,
            }));
        obstacles
    }

    fn add_path(
        &mut self,
        range: Range<f64>,
        position_at: impl Fn(f64) -> DVec3,
        is_skipped: impl Fn(f64) -> bool,
        half_width: f64,
        kind: PathKind,
    ) {
        let length = range.end - range.start;
        let piece_count = (length / PIECE_LENGTH).ceil().max(1.0) as usize;
        let distance_at = |index: usize| range.start + length * index as f64 / piece_count as f64;
        for index in 0..piece_count {
            let (start, end) = (distance_at(index), distance_at(index + 1));
            if !is_skipped((start + end) / 2.0) {
                let horizontal = |position: DVec3| DVec2::new(position.x, position.z);
                self.pieces.push(PathPiece {
                    start: horizontal(position_at(start)),
                    end: horizontal(position_at(end)),
                    half_width,
                    kind,
                });
            }
        }
    }

    /// Metres around a box where something matters, for plants whose crown has at most this radius.
    pub(super) fn reach(largest_crown: f64) -> f64 {
        largest_crown + TRACK_CLEARANCE + CROWN_TO_TRACK + PLATFORM_REACH
    }

    /// Those that matter in a box, for plants whose crown has at most this radius.
    // shortcut: looks at the box of each building, share them by tile once a route has several
    // hundred thousand.
    pub fn near(&self, low: DVec2, high: DVec2, largest_crown: f64) -> Self {
        let margin = Self::reach(largest_crown);
        let touches = |(first, last): (DVec2, DVec2)| {
            last.cmpge(low - margin).all() && first.cmple(high + margin).all()
        };
        Self {
            pieces: self
                .pieces
                .iter()
                .filter(|piece| touches(piece.bounds()))
                .copied()
                .collect(),
            outlines: self
                .outlines
                .iter()
                .filter(|outline| touches((outline.low, outline.high)))
                .cloned()
                .collect(),
        }
    }

    /// The pieces that only one of the two has.
    pub(super) fn changed_pieces<'a>(&'a self, other: &'a Self) -> Vec<&'a PathPiece> {
        let keys = |obstacles: &Self| -> HashSet<_> {
            obstacles.pieces.iter().map(PathPiece::key).collect()
        };
        let (own_keys, other_keys) = (keys(self), keys(other));
        let removed = self
            .pieces
            .iter()
            .filter(|piece| !other_keys.contains(&piece.key()));
        let added = other
            .pieces
            .iter()
            .filter(|piece| !own_keys.contains(&piece.key()));
        removed.chain(added).collect()
    }

    /// Whether a track is within this many metres of a box.
    pub fn has_track_near(&self, low: DVec2, high: DVec2, reach: f64) -> bool {
        self.track_pieces().any(|(start, end)| {
            start.max(end).cmpge(low - reach).all() && start.min(end).cmple(high + reach).all()
        })
    }

    /// The start and the end of each short piece of track.
    pub fn track_pieces(&self) -> impl Iterator<Item = (DVec2, DVec2)> {
        self.pieces
            .iter()
            .filter(|piece| piece.kind == PathKind::Track)
            .map(|piece| (piece.start, piece.end))
    }

    /// From the axis of the nearest track. Infinite without any.
    pub fn track_distance(&self, position: DVec2) -> f64 {
        self.track_pieces()
            .map(|(start, end)| distance_to_line(position, start, end))
            .fold(f64::INFINITY, f64::min)
    }

    /// Those of the buildings.
    pub fn outlines(&self) -> &[Outline] {
        &self.outlines
    }

    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }

    /// For the trunk of a plant whose crown has this radius, of which walls and platforms only see
    /// `radius_at_walls`.
    pub fn is_free(&self, position: DVec2, crown_radius: f64, radius_at_walls: f64) -> bool {
        self.is_clear(
            position,
            TRACK_CLEARANCE.max(crown_radius + CROWN_TO_TRACK),
            WALL_CLEARANCE + radius_at_walls * OVERHANG,
        )
    }

    /// With the metres to keep from the axes of the tracks, then from everything else.
    pub fn is_clear(&self, position: DVec2, from_tracks: f64, from_others: f64) -> bool {
        let is_near_path = self.pieces.iter().any(|piece| {
            let clearance = match piece.kind {
                PathKind::Track | PathKind::Sight => from_tracks,
                PathKind::Platform => from_others,
            };
            distance_to_line(position, piece.start, piece.end) < piece.half_width + clearance
        });
        !is_near_path
            && !self.outlines.iter().any(|outline| {
                contains(&outline.points, position)
                    || edges(&outline.points)
                        .any(|(start, end)| distance_to_line(position, start, end) < from_others)
            })
    }
}

/// From east and north to x and z.
pub fn to_world([east, north]: [f64; 2]) -> DVec2 {
    DVec2::new(east, -north)
}

/// The box around an outline.
pub fn bounds(outline: &[DVec2]) -> (DVec2, DVec2) {
    outline.iter().fold(
        (DVec2::INFINITY, DVec2::NEG_INFINITY),
        |(low, high), point| (low.min(*point), high.max(*point)),
    )
}

pub fn edges(outline: &[DVec2]) -> impl Iterator<Item = (DVec2, DVec2)> {
    let next = outline.iter().cycle().skip(1);
    outline.iter().zip(next).map(|(start, end)| (*start, *end))
}

pub fn contains(outline: &[DVec2], position: DVec2) -> bool {
    is_surrounded(edges(outline), position)
}

/// Even-odd rule, with the edges of one outline or more.
pub fn is_surrounded(edges: impl Iterator<Item = (DVec2, DVec2)>, position: DVec2) -> bool {
    edges
        .filter(|(start, end)| {
            (start.y > position.y) != (end.y > position.y)
                && position.x
                    < start.x + (end.x - start.x) * (position.y - start.y) / (end.y - start.y)
        })
        .count()
        % 2
        == 1
}

pub fn distance_to_line(position: DVec2, start: DVec2, end: DVec2) -> f64 {
    let along = end - start;
    let progress = (position - start).dot(along) / along.length_squared().max(1e-12);
    position.distance(start + along * progress.clamp(0.0, 1.0))
}
