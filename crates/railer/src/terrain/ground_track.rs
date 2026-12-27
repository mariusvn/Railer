//! Where the track lies on the ground, cut into short pieces for the shaping of the terrain.
//!
//! Horizontal positions are x and z in the world: east and south.

use std::collections::BTreeSet;
use std::f64::consts::SQRT_2;
use std::ops::Range;

use glam::{DVec2, DVec3};
use railer_sim::format::track::{NodeKind, SegmentEnd, SegmentId, StructureKind, TrackFile};
use railer_sim::track::{SegmentGeometry, Track, TrackPose};

use super::{SAMPLE_SPACING, TILE_SIZE, TileCoordinates};
use crate::track_mesh::BALLAST_FOOT;

/// Metres from the middle of a track beyond which it no longer changes the terrain. Larger than what
/// the coarsest level needs around its samples.
pub const INFLUENCE: f64 = 100.0;
/// A chord of this length stays within 2 cm of a curve of 150 m.
const PIECE_LENGTH: f64 = 5.0;
/// Between the foot of the ballast and the ground, against rounding.
const PLATFORM_CLEARANCE: f64 = 0.005;
/// How far a track reaches onto a bridge or into a tunnel: the triangles that touch its last metre.
const STRUCTURE_OVERLAP: f64 = SQRT_2 * SAMPLE_SPACING + 0.01;
/// Two pieces overlap by this much, so that rounding leaves no gap between them.
const PIECE_OVERLAP: f64 = 0.01;
const SHORTEST_RUN: f64 = 0.1;
/// Two tunnel sections closer than this continue each other.
const SAME_PLACE: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct TrackPoint {
    position: DVec2,
    platform_height: f64,
    /// Unit vector.
    forward: DVec2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub segment: SegmentId,
    /// Along the segment.
    pub start_distance: f64,
    pub end_distance: f64,
    start: TrackPoint,
    end: TrackPoint,
    /// Metres before the start and after the end that still belong to this piece.
    reach_behind: f64,
    reach_ahead: f64,
}

/// The nearest point of a piece, seen from a point of the ground.
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    /// From the middle of the track.
    pub distance: f64,
    pub platform_height: f64,
    /// Unit vector to the track.
    pub direction: DVec2,
}

/// Part of a segment without bridge or tunnel.
#[derive(Clone, Debug, PartialEq)]
pub struct GroundRun {
    pub segment: SegmentId,
    pub start_distance: f64,
    pub end_distance: f64,
    pieces: Vec<Piece>,
}

/// Where a track enters a tunnel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TunnelOpening {
    pub position: DVec2,
    /// Into the tunnel, a unit vector.
    pub direction: DVec2,
    pub platform_height: f64,
}

/// Between the platform and the natural ground, in rise per metre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EarthworkSlopes {
    pub cutting: f64,
    pub embankment: f64,
}

impl Default for EarthworkSlopes {
    /// 2 for 3 on both sides, or 34 degrees, usual in earth.
    fn default() -> Self {
        Self {
            cutting: 2.0 / 3.0,
            embankment: 2.0 / 3.0,
        }
    }
}

pub struct GroundTrack {
    pub slopes: EarthworkSlopes,
    runs: Vec<GroundRun>,
    openings: Vec<TunnelOpening>,
}

/// With cant, one side of the ballast goes lower than the other. The ground stays level, below both.
pub fn lowest_foot_height(pose: &TrackPose) -> f64 {
    let foot = |side: f64| {
        pose.position + pose.orientation * DVec3::new(side * BALLAST_FOOT.x, BALLAST_FOOT.y, 0.0)
    };
    foot(1.0).y.min(foot(-1.0).y)
}

fn horizontal(vector: DVec3) -> DVec2 {
    DVec2::new(vector.x, vector.z)
}

fn track_point(segment: &SegmentGeometry, distance: f64) -> TrackPoint {
    let pose = segment.pose_at(distance);
    TrackPoint {
        position: horizontal(pose.position),
        platform_height: lowest_foot_height(&pose) - PLATFORM_CLEARANCE,
        forward: horizontal(pose.forward()).normalize(),
    }
}

impl GroundTrack {
    pub fn new(file: &TrackFile, track: &Track, slopes: EarthworkSlopes) -> Self {
        let mut runs = Vec::new();
        for (id, segment) in track.segments() {
            let mut structures: Vec<Range<f64>> = file
                .structures
                .iter()
                .filter(|structure| structure.segment == id)
                .map(|structure| structure.start_distance..structure.end_distance)
                .collect();
            structures.sort_by(|first, second| first.start.total_cmp(&second.start));
            // One more, empty, for the run after the last structure.
            structures.push(segment.length()..segment.length());
            let mut run_start = 0.0;
            for structure in structures {
                if structure.start - run_start > SHORTEST_RUN {
                    runs.push(GroundRun::new(
                        file,
                        id,
                        segment,
                        run_start..structure.start,
                    ));
                }
                run_start = structure.end.max(run_start);
            }
        }
        Self {
            slopes,
            runs,
            openings: find_openings(file, track),
        }
    }

    pub fn runs(&self) -> &[GroundRun] {
        &self.runs
    }

    /// The pieces that can change this tile, grouped by run.
    pub fn runs_near(&self, tile: TileCoordinates) -> Vec<Vec<Piece>> {
        self.runs
            .iter()
            .map(|run| {
                run.pieces
                    .iter()
                    .filter(|piece| piece.distance_to_tile(tile) <= INFLUENCE)
                    .copied()
                    .collect()
            })
            .filter(|pieces: &Vec<Piece>| !pieces.is_empty())
            .collect()
    }

    pub fn is_near(&self, tile: TileCoordinates) -> bool {
        self.runs
            .iter()
            .flat_map(|run| &run.pieces)
            .any(|piece| piece.distance_to_tile(tile) <= INFLUENCE)
    }

    pub fn openings(&self) -> &[TunnelOpening] {
        &self.openings
    }

    /// The box around every track, bridges and tunnels excepted.
    pub fn bounds(&self) -> Option<(DVec2, DVec2)> {
        self.runs
            .iter()
            .flat_map(|run| &run.pieces)
            .flat_map(|piece| [piece.start.position, piece.end.position])
            .map(|position| (position, position))
            .reduce(|(low, high), (position, _)| (low.min(position), high.max(position)))
    }

    /// The tiles to compute again after a change of the track, at its old place and at the new one.
    /// The neighbours are included, because they join the edges of a tile whose detail changes.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "called by the track laying of the editor")
    )]
    pub fn changed_tiles(&self, new: &Self) -> BTreeSet<TileCoordinates> {
        let has_new_slopes = self.slopes != new.slopes;
        let is_changed =
            |run: &GroundRun, others: &[GroundRun]| has_new_slopes || !others.contains(run);
        let removed = self.runs.iter().filter(|run| is_changed(run, &new.runs));
        let added = new.runs.iter().filter(|run| is_changed(run, &self.runs));
        let mut tiles = BTreeSet::new();
        for piece in removed.chain(added).flat_map(|run| &run.pieces) {
            let (low, high) = piece.bounds(INFLUENCE);
            let (first, last) = (
                TileCoordinates::containing(low),
                TileCoordinates::containing(high),
            );
            for south in first.south..=last.south {
                for east in first.east..=last.east {
                    tiles.insert(TileCoordinates { east, south });
                }
            }
        }
        let neighbours: Vec<TileCoordinates> = tiles
            .iter()
            .flat_map(|tile| tile.direct_neighbours())
            .collect();
        tiles.extend(neighbours);
        tiles
    }
}

impl GroundRun {
    fn new(file: &TrackFile, id: SegmentId, segment: &SegmentGeometry, range: Range<f64>) -> Self {
        let is_dead_end = |end: SegmentEnd| {
            file.nodes
                .iter()
                .any(|node| matches!(node.kind, NodeKind::TrackEnd(track_end) if track_end == end))
        };
        // The ground is shaped all around a buffer stop, but not beyond the start of a bridge.
        let reach = |is_dead_end: bool| {
            if is_dead_end {
                INFLUENCE
            } else {
                STRUCTURE_OVERLAP
            }
        };
        let reach_behind = reach(range.start == 0.0 && is_dead_end(SegmentEnd::Start(id)));
        let reach_ahead = reach(range.end == segment.length() && is_dead_end(SegmentEnd::End(id)));

        let length = range.end - range.start;
        let piece_count = (length / PIECE_LENGTH).ceil() as usize;
        let points: Vec<(f64, TrackPoint)> = (0..=piece_count)
            .map(|index| {
                let distance = range.start + length * index as f64 / piece_count as f64;
                (distance, track_point(segment, distance))
            })
            .collect();
        let pieces = points
            .windows(2)
            .enumerate()
            .map(|(index, points)| Piece {
                segment: id,
                start_distance: points[0].0,
                end_distance: points[1].0,
                start: points[0].1,
                end: points[1].1,
                reach_behind: if index == 0 {
                    reach_behind
                } else {
                    PIECE_OVERLAP
                },
                reach_ahead: if index + 1 == piece_count {
                    reach_ahead
                } else {
                    PIECE_OVERLAP
                },
            })
            .collect();
        Self {
            segment: id,
            start_distance: range.start,
            end_distance: range.end,
            pieces,
        }
    }
}

impl Piece {
    /// Its start, as x and z in the world, and the height of the platform there.
    pub fn start(&self) -> (DVec2, f64) {
        (self.start.position, self.start.platform_height)
    }

    /// Lower than the true distance along the diagonals, never higher.
    fn distance_to_tile(&self, tile: TileCoordinates) -> f64 {
        let (low, high) = self.bounds(0.0);
        let corner = tile.corner();
        (corner - high)
            .max(low - (corner + TILE_SIZE))
            .max_element()
            .max(0.0)
    }

    /// Nothing when another piece is responsible for this point of the ground.
    pub fn contact(&self, position: DVec2) -> Option<Contact> {
        let from_start = position - self.start.position;
        if from_start.dot(self.start.forward) < -self.reach_behind
            || (position - self.end.position).dot(self.end.forward) > self.reach_ahead
        {
            return None;
        }
        let along = self.end.position - self.start.position;
        let progress = (from_start.dot(along) / along.length_squared()).clamp(0.0, 1.0);
        let to_track = along * progress - from_start;
        let distance = to_track.length();
        let climb = self.end.platform_height - self.start.platform_height;
        Some(Contact {
            distance,
            platform_height: self.start.platform_height + climb * progress,
            direction: to_track / distance.max(1e-9),
        })
    }

    /// The samples of a row that this piece can change, or slightly more. The row is at `row_start`,
    /// and goes east.
    pub fn samples_in_row(&self, row_start: DVec2, sample_count: usize) -> Range<usize> {
        let row_length = (sample_count - 1) as f64 * SAMPLE_SPACING;
        let mut span = 0.0..row_length;
        // Keeps the part of the row on one side of a line.
        let mut keep = |normal: DVec2, through: DVec2, margin: f64| {
            let at_row_start = (row_start - through).dot(normal) + margin;
            let limit = -at_row_start / normal.x;
            if normal.x > 1e-12 {
                span.start = span.start.max(limit);
            } else if normal.x < -1e-12 {
                span.end = span.end.min(limit);
            } else if at_row_start < 0.0 {
                span.end = -1.0;
            }
        };
        keep(self.start.forward, self.start.position, self.reach_behind);
        keep(-self.end.forward, self.end.position, self.reach_ahead);
        let side = (self.end.position - self.start.position).normalize().perp();
        keep(side, self.start.position, INFLUENCE + 0.1);
        keep(-side, self.start.position, INFLUENCE + 0.1);
        if span.start > span.end {
            return 0..0;
        }
        let first = (span.start / SAMPLE_SPACING).floor() as usize;
        let last = (span.end / SAMPLE_SPACING).ceil() as usize;
        first..(last + 1).min(sample_count)
    }

    /// Whether a row at this z can be within reach.
    pub fn is_near_row(&self, z: f64) -> bool {
        let (start, end) = (self.start.position.y, self.end.position.y);
        (start.min(end) - INFLUENCE..=start.max(end) + INFLUENCE).contains(&z)
    }

    /// The box around the piece, widened by `margin`.
    pub fn bounds(&self, margin: f64) -> (DVec2, DVec2) {
        (
            self.start.position.min(self.end.position) - margin,
            self.start.position.max(self.end.position) + margin,
        )
    }
}

/// One at each end of each tunnel, except between two sections that continue each other.
fn find_openings(file: &TrackFile, track: &Track) -> Vec<TunnelOpening> {
    let ends: Vec<TunnelOpening> = file
        .structures
        .iter()
        .filter(|structure| structure.kind == StructureKind::Tunnel)
        .filter_map(|structure| Some((structure, track.segment(structure.segment)?)))
        .flat_map(|(structure, segment)| {
            [
                (structure.start_distance, 1.0),
                (structure.end_distance, -1.0),
            ]
            .map(|(distance, direction)| {
                let point = track_point(segment, distance);
                TunnelOpening {
                    position: point.position,
                    direction: point.forward * direction,
                    platform_height: point.platform_height,
                }
            })
        })
        .collect();
    ends.iter()
        .filter(|end| {
            !ends.iter().any(|other| {
                end.position.distance(other.position) < SAME_PLACE
                    && end.direction.dot(other.direction) < 0.0
            })
        })
        .copied()
        .collect()
}
