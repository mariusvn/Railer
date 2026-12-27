//! Where nothing may grow: tracks, platforms and buildings.

use std::ops::Range;

use glam::{DVec2, DVec3};
use railer_sim::format::scenery::SceneryFile;
use railer_sim::format::track::{Side, SignalMount, StructureKind, TrackFile, TravelDirection};
use railer_sim::track::Track;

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
/// Metres before a signal from which no tree may hide it, and from the axis of its track to the signal.
const SIGHT_LENGTH: f64 = 250.0;
const SIGNAL_OFFSET: f64 = 2.7;
/// Metres between a crown and a sight line.
const CROWN_TO_SIGHT: f64 = 0.5;
/// Share of a crown that may go over a wall or a platform.
const OVERHANG: f64 = 0.5;

#[derive(Clone, Copy, PartialEq)]
enum PathKind {
    Track,
    Platform,
    /// From the driver to a signal.
    Sight,
}

/// A straight piece of something long.
#[derive(Clone, Copy)]
struct PathPiece {
    start: DVec2,
    end: DVec2,
    half_width: f64,
    kind: PathKind,
}

/// Positions are x and z in the world.
#[derive(Clone, Default)]
pub struct Obstacles {
    pieces: Vec<PathPiece>,
    outlines: Vec<Vec<DVec2>>,
}

impl Obstacles {
    pub fn new(track_file: &TrackFile, track: &Track, scenery: &SceneryFile) -> Self {
        let mut obstacles = Self {
            pieces: Vec::new(),
            outlines: scenery
                .buildings
                .iter()
                .map(|building| building.footprint.iter().copied().map(to_world).collect())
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
        for signal in &track_file.signals {
            let Some(segment) = track.segment(signal.segment) else {
                continue;
            };
            let approach = match signal.direction {
                TravelDirection::Forward => -SIGHT_LENGTH,
                TravelDirection::Backward => SIGHT_LENGTH,
            };
            // Seen from the start of the segment to its end.
            let is_at_left = (signal.direction == TravelDirection::Forward)
                == (signal.mount != SignalMount::Right);
            let side = if is_at_left { 1.0 } else { -1.0 };
            let pose = segment.pose_at(signal.distance);
            let place = pose.position + pose.orientation * DVec3::X * side * SIGNAL_OFFSET;
            let eye = segment.pose_at(signal.distance + approach).position;
            obstacles.pieces.push(PathPiece {
                start: DVec2::new(place.x, place.z),
                end: DVec2::new(eye.x, eye.z),
                // The clearance of the tracks is wider, and goes with the crown in the same way.
                half_width: CROWN_TO_SIGHT - CROWN_TO_TRACK,
                kind: PathKind::Sight,
            });
        }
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

    /// Those that matter in a box, for plants whose crown has at most this radius.
    pub fn near(&self, low: DVec2, high: DVec2, largest_crown: f64) -> Self {
        let margin = largest_crown + TRACK_CLEARANCE + CROWN_TO_TRACK + PLATFORM_REACH;
        let touches = |first: DVec2, last: DVec2| {
            last.cmpge(low - margin).all() && first.cmple(high + margin).all()
        };
        Self {
            pieces: self
                .pieces
                .iter()
                .filter(|piece| touches(piece.start.min(piece.end), piece.start.max(piece.end)))
                .copied()
                .collect(),
            outlines: self
                .outlines
                .iter()
                .filter(|outline| {
                    let (first, last) = bounds(outline);
                    touches(first, last)
                })
                .cloned()
                .collect(),
        }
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
    pub fn outlines(&self) -> &[Vec<DVec2>] {
        &self.outlines
    }

    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }

    /// For the trunk of a plant whose crown has this radius.
    pub fn is_free(&self, position: DVec2, crown_radius: f64) -> bool {
        self.is_clear(
            position,
            TRACK_CLEARANCE.max(crown_radius + CROWN_TO_TRACK),
            WALL_CLEARANCE + crown_radius * OVERHANG,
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
                contains(outline, position)
                    || edges(outline)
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
