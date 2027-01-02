//! Measurements on a track that may still be broken: its ends do not have to meet.

use std::sync::Arc;

use glam::{DVec2, DVec3};
use railer_sim::format::track::{
    Node, NodeId, NodeKind, SegmentEnd, SegmentId, StructureKind, TrackFile,
};
use railer_sim::track::{Track, TrackPose};

pub struct Survey {
    pub file: Arc<TrackFile>,
    /// Without connections: only the shape of each segment counts.
    pub track: Arc<Track>,
}

impl AsRef<Track> for Survey {
    fn as_ref(&self) -> &Track {
        &self.track
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub distance: f64,
    pub pose: TrackPose,
}

/// East and north, from world axes.
pub fn plan(position: DVec3) -> DVec2 {
    DVec2::new(position.x, -position.z)
}

/// World axes, from east, north and height.
pub fn world(position: DVec2, height: f64) -> DVec3 {
    DVec3::new(position.x, height, -position.y)
}

impl Survey {
    /// Expects a valid file.
    pub fn new(file: &Arc<TrackFile>) -> anyhow::Result<Self> {
        let ends = file
            .segments
            .iter()
            .flat_map(|segment| [SegmentEnd::Start(segment.id), SegmentEnd::End(segment.id)]);
        let nodes = (1..)
            .zip(ends)
            .map(|(id, end)| Node {
                id: NodeId(id),
                kind: NodeKind::TrackEnd(end),
            })
            .collect();
        let track = Track::new(&TrackFile {
            nodes,
            ..file.as_ref().clone()
        })?;
        Ok(Self {
            file: Arc::clone(file),
            track: Arc::new(track),
        })
    }

    pub fn length(&self, segment: SegmentId) -> Option<f64> {
        self.track.segment(segment).map(|segment| segment.length())
    }

    pub fn pose(&self, segment: SegmentId, distance: f64) -> Option<TrackPose> {
        Some(self.track.segment(segment)?.pose_at(distance))
    }

    /// Facing away from the segment.
    pub fn end_pose(&self, end: SegmentEnd) -> Option<TrackPose> {
        match end {
            SegmentEnd::Start(segment) => Some(self.pose(segment, 0.0)?.reversed()),
            SegmentEnd::End(segment) => self.pose(segment, self.length(segment)?),
        }
    }

    /// Evenly spaced between two distances, both included.
    pub fn samples(
        &self,
        segment: SegmentId,
        start: f64,
        end: f64,
        largest_step: f64,
    ) -> impl Iterator<Item = Sample> {
        let step_count = ((end - start) / largest_step).ceil().max(1.0) as usize;
        self.track
            .segment(segment)
            .into_iter()
            .flat_map(move |geometry| {
                (0..=step_count).map(move |step| {
                    let distance = start + (end - start) * step as f64 / step_count as f64;
                    Sample {
                        distance,
                        pose: geometry.pose_at(distance),
                    }
                })
            })
    }

    /// Nothing on the ground.
    pub fn structure_at(&self, segment: SegmentId, distance: f64) -> Option<StructureKind> {
        self.file
            .structures
            .iter()
            .find(|structure| {
                structure.segment == segment
                    && (structure.start_distance..=structure.end_distance).contains(&distance)
            })
            .map(|structure| structure.kind)
    }

    /// The lowest limit there, in km/h.
    pub fn speed_limit_at(&self, segment: SegmentId, distance: f64) -> Option<f64> {
        self.file
            .speed_limits
            .iter()
            .filter(|limit| {
                limit.segment == segment
                    && (limit.start_distance..=limit.end_distance).contains(&distance)
            })
            .map(|limit| limit.kilometres_per_hour)
            .min_by(f64::total_cmp)
    }
}

/// Offset from a line and distance along it of its nearest point.
pub fn nearest_on_line(line: &[DVec2], point: DVec2) -> Option<(f64, f64)> {
    let mut start = 0.0;
    let mut nearest: Option<(f64, f64)> = None;
    for pair in line.windows(2) {
        let edge = pair[1] - pair[0];
        let length = edge.length();
        if length == 0.0 {
            continue;
        }
        let along = ((point - pair[0]).dot(edge) / length).clamp(0.0, length);
        let offset = point.distance(pair[0] + edge * (along / length));
        if nearest.is_none_or(|(best, _)| offset < best) {
            nearest = Some((offset, start + along));
        }
        start += length;
    }
    nearest
}

/// The part of an outline where `position.dot(normal)` is at most `limit`. When it is made of several
/// pieces, they stay linked by edges without any width between them.
pub fn clip(outline: &[DVec2], normal: DVec2, limit: f64) -> Vec<DVec2> {
    let excess = |point: DVec2| point.dot(normal) - limit;
    let mut kept = Vec::with_capacity(outline.len() + 2);
    for (index, &start) in outline.iter().enumerate() {
        let end = outline[(index + 1) % outline.len()];
        let (start_excess, end_excess) = (excess(start), excess(end));
        if start_excess <= 0.0 {
            kept.push(start);
        }
        if (start_excess < 0.0 && end_excess > 0.0) || (start_excess > 0.0 && end_excess < 0.0) {
            kept.push(start.lerp(end, start_excess / (start_excess - end_excess)));
        }
    }
    kept
}

/// Square metres inside an outline.
pub fn area_of(outline: &[DVec2]) -> f64 {
    let doubled: f64 = outline
        .iter()
        .enumerate()
        .map(|(index, corner)| corner.perp_dot(outline[(index + 1) % outline.len()]))
        .sum();
    doubled.abs() / 2.0
}

/// Even-odd rule. The outline does not repeat its first point.
pub fn is_inside(outline: &[[f64; 2]], point: DVec2) -> bool {
    let mut is_inside = false;
    for (index, &[east, north]) in outline.iter().enumerate() {
        let [next_east, next_north] = outline[(index + 1) % outline.len()];
        if (north > point.y) != (next_north > point.y) {
            let crossing = east + (point.y - north) / (next_north - north) * (next_east - east);
            if point.x < crossing {
                is_inside = !is_inside;
            }
        }
    }
    is_inside
}

/// 0 inside.
pub fn distance_to_outline(outline: &[[f64; 2]], point: DVec2) -> f64 {
    if is_inside(outline, point) {
        return 0.0;
    }
    let mut closed: Vec<DVec2> = outline.iter().copied().map(DVec2::from_array).collect();
    closed.extend(closed.first().copied());
    nearest_on_line(&closed, point).map_or(f64::INFINITY, |(offset, _)| offset)
}
