//! Tunnels follow the tracks from one mouth to the other, and take the size of the lining they touch.

use glam::{DVec2, DVec3};
use railer_sim::format::scenery::{ObjectHeight, PlacedObject};
use railer_sim::format::structure::{
    Masonry, Structure, Tunnel, TunnelPoint, TunnelPortal, TunnelShape, TunnelSize, path_length,
};
use railer_sim::format::track::{SegmentId, StructureKind, StructureSection};

use super::{Axes, Fitted, Fitter, plan, rounded};

/// Metres of path taken as straight.
const STEP: f64 = 5.0;
const LONGEST: f64 = 20_000.0;
const SHORTEST: f64 = 4.0;
const USUAL_SPACING: f64 = 50.0;
/// Tracks closer than this to another one share its tunnel.
pub(super) const LARGEST_GAP: f64 = 5.0;
const ONE_TRACK: f64 = 5.0;
/// Between two points, as a share of their usual distance: closer to an end, a point is left out.
const CLOSEST_SHARE: f64 = 0.3;

/// Where another tunnel can go on: the end of the lining of a mouth, or that of a tunnel.
#[derive(Clone, Debug)]
pub struct TunnelJoint {
    /// End of the path, in the world.
    pub place: DVec3,
    /// Level, to where the next tunnel goes.
    outward: DVec3,
    /// Its offset is to the left of `outward`.
    size: TunnelSize,
    shape: TunnelShape,
    masonry: Masonry,
    /// What can be pointed at to choose it.
    lining: Vec<DVec2>,
    /// Metres of track that the mouth covers before this place.
    covered: f64,
}

/// The axes of an object at a known height.
fn axes_of(object: &PlacedObject) -> Option<Axes> {
    let ObjectHeight::Absolute { metres } = object.height else {
        return None;
    };
    Some(Axes::from_heading(
        DVec3::new(object.position[0], metres, -object.position[1]),
        object.heading_degrees,
    ))
}

/// Of a mouth or of a tunnel. Nothing for the rest.
pub fn joints_of(object: &PlacedObject) -> Vec<TunnelJoint> {
    let (Some(structure), Some(axes)) = (&object.structure, axes_of(object)) else {
        return Vec::new();
    };
    let world = |path: &[[f64; 3]]| -> Vec<DVec3> {
        path.iter()
            .map(|point| axes.world(DVec3::from_array(*point)))
            .collect()
    };
    match &**structure {
        Structure::TunnelPortal(portal) => {
            let path = world(&portal.path);
            let last = path.len() - 1;
            vec![TunnelJoint {
                place: path[last],
                outward: level(path[last] - path[last - 1]),
                size: portal.end_of_lining(),
                shape: portal.shape,
                masonry: portal.lining_masonry(),
                lining: path.iter().copied().map(plan).collect(),
                covered: path_length(&portal.path),
            }]
        }
        Structure::Tunnel(tunnel) => {
            let path = world(&tunnel.path);
            let last = path.len() - 1;
            let joint = |end: usize, before: usize, size: TunnelSize| TunnelJoint {
                place: path[end],
                outward: level(path[end] - path[before]),
                size,
                shape: tunnel.shape,
                masonry: tunnel.masonry,
                lining: vec![plan(path[end])],
                covered: 0.0,
            };
            vec![
                joint(0, 1, turned(tunnel.points[0].size)),
                joint(last, last - 1, tunnel.points[tunnel.points.len() - 1].size),
            ]
        }
        _ => Vec::new(),
    }
}

fn level(direction: DVec3) -> DVec3 {
    direction.with_y(0.0).normalize()
}

/// Seen in the other direction.
fn turned(size: TunnelSize) -> TunnelSize {
    TunnelSize {
        offset: -size.offset,
        ..size
    }
}

fn rounded_size(size: TunnelSize) -> TunnelSize {
    TunnelSize {
        width: rounded(size.width),
        height: rounded(size.height),
        offset: rounded(size.offset),
    }
}

impl TunnelJoint {
    const REACH: f64 = 10.0;

    fn distance(&self, place: DVec2) -> f64 {
        let lining = self.lining.iter().map(|point| point.distance(place));
        lining.fold(plan(self.place).distance(place), f64::min)
    }

    /// The size for a tunnel that goes this way.
    fn size_towards(&self, forward: DVec3) -> TunnelSize {
        if forward.dot(self.outward) > 0.0 {
            self.size
        } else {
            turned(self.size)
        }
    }

    /// The nearest one that a tunnel can continue from here, going to `other`.
    fn nearest(joints: &[Self], place: DVec2, other: DVec2) -> Option<&Self> {
        joints
            .iter()
            .filter(|joint| (other - plan(joint.place)).dot(plan(joint.outward)) > 0.0)
            .map(|joint| (joint.distance(place), joint))
            .filter(|(distance, _)| *distance < Self::REACH)
            .min_by(|first, second| first.0.total_cmp(&second.0))
            .map(|(_, joint)| joint)
    }
}

/// A place reached along the tracks.
#[derive(Clone, Copy)]
struct Reached {
    position: DVec3,
    /// Level.
    forward: DVec3,
}

/// The middle of a tunnel in the world, and what it touches at each end.
struct TunnelPath<'a> {
    points: Vec<DVec3>,
    joints: [Option<&'a TunnelJoint>; 2],
}

impl TunnelPath<'_> {
    fn reversed(mut self) -> Self {
        self.points.reverse();
        self.joints.reverse();
        self
    }

    /// Around the middle of the path.
    fn axes(&self) -> Axes {
        let middle = self.points.len() / 2;
        let forward = level(self.points[middle] - self.points[middle - 1]);
        let heading = rounded(forward.x.atan2(-forward.z).to_degrees().rem_euclid(360.0));
        // Rounded first: a thousandth of a degree is a centimetre at the end of a long tunnel.
        let origin = DVec3::from_array(self.points[middle].to_array().map(rounded));
        Axes::from_heading(origin, heading)
    }

    fn joint_sizes(&self) -> [Option<TunnelSize>; 2] {
        let last = self.points.len() - 1;
        let forwards = [
            self.points[1] - self.points[0],
            self.points[last] - self.points[last - 1],
        ];
        [0, 1].map(|end| self.joints[end].map(|joint| joint.size_towards(forwards[end])))
    }
}

/// Adds points where two of them are far apart.
fn filled(points: Vec<TunnelPoint>, spacing: f64) -> Vec<TunnelPoint> {
    let mut all = vec![points[0]];
    for pair in points.windows(2) {
        let gap = pair[1].distance - pair[0].distance;
        let count = if gap > 1.5 * spacing {
            (gap / spacing).round() as usize
        } else {
            1
        };
        for index in 1..count {
            let share = index as f64 / count as f64;
            all.push(TunnelPoint {
                distance: rounded(pair[0].distance + gap * share),
                size: rounded_size(pair[0].size.lerp(pair[1].size, share)),
            });
        }
        all.push(pair[1]);
    }
    all
}

/// The same tunnel with its points at another distance from each other.
pub fn respaced(tunnel: &Tunnel, spacing: f64) -> Tunnel {
    let length = tunnel.length();
    let count = (length / spacing).round().max(1.0) as usize;
    let points = (0..=count).map(|index| {
        let distance = length * index as f64 / count as f64;
        TunnelPoint {
            distance: rounded(distance),
            size: rounded_size(tunnel.size_at(distance)),
        }
    });
    Tunnel {
        points: points.collect(),
        point_spacing: spacing,
        ..tunnel.clone()
    }
}

impl Fitter {
    /// `count` steps along the tracks, or fewer where they end. The first place is where it starts.
    fn walk(
        &self,
        (mut segment, mut distance): (SegmentId, f64),
        mut direction: f64,
        step: f64,
        count: usize,
    ) -> Vec<Reached> {
        let mut places: Vec<Reached> = Vec::with_capacity(count + 1);
        while let Some(geometry) = self.track().segment(segment) {
            let pose = geometry.pose_at(distance);
            places.push(Reached {
                position: pose.position,
                forward: level(pose.forward()) * direction,
            });
            if places.len() > count {
                break;
            }
            let mut wanted = distance + direction * step;
            // Several short segments can be shorter than one step.
            while let Some(geometry) = self.track().segment(segment) {
                let inside = wanted.clamp(0.0, geometry.length());
                let beyond = (wanted - inside).abs();
                if beyond < 1e-6 {
                    break;
                }
                let Some(next) = self.next_segment(segment, inside, direction) else {
                    return places;
                };
                (segment, direction) = (next.0, next.2);
                wanted = next.1 + direction * beyond;
            }
            distance = wanted;
        }
        places
    }

    /// The segment that goes on straight from the end of another: its identifier, the distance of its
    /// end there, and the direction.
    fn next_segment(
        &self,
        segment: SegmentId,
        end: f64,
        direction: f64,
    ) -> Option<(SegmentId, f64, f64)> {
        const SAME_PLACE: f64 = 0.3;
        const LEAST_ALIGNMENT: f64 = 0.995;
        let pose = self.track().segment(segment)?.pose_at(end);
        let forward = level(pose.forward()) * direction;
        let mut best: Option<(f64, (SegmentId, f64, f64))> = None;
        for piece in self.pieces.around(plan(pose.position), 1.0) {
            if piece.segment == segment {
                continue;
            }
            let geometry = self.track().segment(piece.segment)?;
            for (distance, direction) in [(0.0, 1.0), (geometry.length(), -1.0)] {
                let other = geometry.pose_at(distance);
                let alignment = (level(other.forward()) * direction).dot(forward);
                if other.position.distance(pose.position) < SAME_PLACE
                    && alignment > LEAST_ALIGNMENT
                    && best.is_none_or(|(known, _)| alignment > known)
                {
                    best = Some((alignment, (piece.segment, distance, direction)));
                }
            }
        }
        best.map(|(_, next)| next)
    }

    /// Along the tracks from one place to the nearest one to `to`.
    fn walk_between(&self, start: (SegmentId, f64), to: DVec2) -> Option<Vec<Reached>> {
        let pose = self.track().segment(start.0)?.pose_at(start.1);
        let straight = to - plan(pose.position);
        let direction = if straight.dot(plan(pose.forward())) < 0.0 {
            -1.0
        } else {
            1.0
        };
        // Tunnels in the mountains can turn a lot.
        let longest = (1.6 * straight.length() + 60.0).min(LONGEST);
        let places = self.walk(start, direction, STEP, (longest / STEP) as usize);
        let distance = |place: &Reached| plan(place.position).distance(to);
        let (index, nearest) = places
            .iter()
            .enumerate()
            .min_by(|first, second| distance(first.1).total_cmp(&distance(second.1)))?;
        let farthest = STEP * (places.len() - 1) as f64;
        let beyond = (to - plan(nearest.position)).dot(plan(nearest.forward));
        let length = (STEP * index as f64 + beyond.clamp(-STEP, STEP)).min(farthest);
        if length < SHORTEST {
            return None;
        }
        let count = (length / STEP).ceil() as usize;
        Some(self.walk(start, direction, length / count as f64, count))
    }

    /// The middle, the lowest and the highest offset of the tracks that share a tunnel at a place, and
    /// how many they are.
    pub(super) fn shared_tracks(&self, axes: &Axes) -> (f64, f64, usize) {
        let (mut low, mut high, mut count) = (0.0_f64, 0.0_f64, 0);
        for (offset, ..) in self.tracks_beside(axes) {
            if offset.abs() < LARGEST_GAP {
                (low, high) = (low.min(offset), high.max(offset));
                count += 1;
            }
        }
        (low, high, count)
    }

    /// From `from` to `to`, or to the joints near them. A new tunnel goes around the tracks, and one
    /// that `keeps_middle` stays as far from them as it is at `from`.
    fn tunnel_path<'a>(
        &self,
        [from, to]: [DVec2; 2],
        keeps_middle: bool,
        joints: &'a [TunnelJoint],
    ) -> Option<(TunnelPath<'a>, Vec<Reached>)> {
        /// Beyond, the joint is on another track.
        const LARGEST_SHIFT: f64 = 4.0;
        let first = TunnelJoint::nearest(joints, from, to);
        let from = first.map_or(from, |joint| plan(joint.place));
        let last = TunnelJoint::nearest(joints, to, from);
        let to = last.map_or(to, |joint| plan(joint.place));
        let places = self.walk_between(self.nearest_track(from)?, to)?;
        let start = places.first()?;
        let axes = Axes {
            origin: start.position,
            forward: start.forward,
        };
        let middle = if first.is_some() || keeps_middle {
            (from - plan(start.position)).dot(plan(DVec3::Y.cross(start.forward)))
        } else {
            let (low, high, _) = self.shared_tracks(&axes);
            low.midpoint(high)
        };
        let mut points: Vec<DVec3> = places
            .iter()
            .map(|place| place.position + DVec3::Y.cross(place.forward) * middle)
            .collect();
        let end = points.len() - 1;
        let shift = last.map(|joint| (joint.place - points[end]).with_y(0.0));
        let last = last.filter(|_| shift.is_some_and(|shift| shift.length() < LARGEST_SHIFT));
        if let (Some(joint), Some(shift)) = (last, shift) {
            for (index, point) in points.iter_mut().enumerate() {
                *point += shift * (index as f64 / end as f64);
            }
            points[end] = joint.place;
        }
        if let Some(joint) = first {
            points[0] = joint.place;
        }
        let path = TunnelPath {
            points,
            joints: [first, last],
        };
        Some((path, places))
    }

    /// The parts of the tracks inside that are not in a tunnel yet, with those behind the mouths.
    fn tunnel_openings(&self, path: &TunnelPath<'_>, places: &[Reached]) -> Vec<StructureSection> {
        const SMALLEST: f64 = 1.0;
        let mut ranges: Vec<(SegmentId, f64, f64)> = Vec::new();
        let last = places.len() - 1;
        for (index, place) in places.iter().enumerate() {
            let axes = Axes {
                origin: place.position,
                forward: place.forward,
            };
            for (offset, segment, distance) in self.tracks_beside(&axes) {
                let Some(geometry) = self.track().segment(segment) else {
                    continue;
                };
                if offset.abs() >= LARGEST_GAP {
                    continue;
                }
                let direction = geometry.pose_at(distance).forward().dot(place.forward);
                let direction = direction.signum();
                let covered = |end: usize| path.joints[end].map_or(0.0, |joint| joint.covered);
                let mut reach = vec![distance];
                if index == 0 {
                    reach.push(distance - direction * covered(0));
                }
                if index == last {
                    reach.push(distance + direction * covered(1));
                }
                for reached in reach {
                    let reached = reached.clamp(0.0, geometry.length());
                    match ranges.iter_mut().find(|(known, ..)| *known == segment) {
                        Some((_, start, end)) => {
                            (*start, *end) = (start.min(reached), end.max(reached));
                        }
                        None => ranges.push((segment, reached, reached)),
                    }
                }
            }
        }
        // Two places next to each other can be on both sides of a joint of the track.
        for (segment, start, end) in &mut ranges {
            let length = self.track().segment(*segment).map_or(0.0, |it| it.length());
            if *start < STEP && path.points.len() > 2 && *start > 0.0 && *end - *start > STEP {
                *start = 0.0;
            }
            if length - *end < STEP && *end - *start > STEP {
                *end = length;
            }
        }
        let mut missing = Vec::new();
        for (segment, start, end) in ranges {
            let mut known: Vec<(f64, f64)> = self
                .file
                .structures
                .iter()
                .filter(|section| {
                    section.segment == segment && section.kind == StructureKind::Tunnel
                })
                .map(|section| (section.start_distance, section.end_distance))
                .collect();
            known.push((end, f64::INFINITY));
            known.sort_by(|first, second| first.0.total_cmp(&second.0));
            let mut from = start;
            for (known_start, known_end) in known {
                let to = known_start.min(end);
                if to - from > SMALLEST {
                    missing.push(StructureSection {
                        segment,
                        start_distance: rounded(from),
                        end_distance: rounded(to),
                        kind: StructureKind::Tunnel,
                    });
                }
                from = from.max(known_end);
            }
        }
        missing
    }

    fn fitted_tunnel(
        &self,
        path: &TunnelPath<'_>,
        places: &[Reached],
        make: impl FnOnce(Vec<[f64; 3]>) -> Tunnel,
    ) -> Fitted {
        let axes = path.axes();
        let local = path
            .points
            .iter()
            .map(|point| axes.local(*point).to_array().map(rounded))
            .collect();
        let tunnel = make(local);
        let start = Axes {
            origin: places[0].position,
            forward: places[0].forward,
        };
        let (.., track_count) = self.shared_tracks(&start);
        let openings = self.tunnel_openings(path, places);
        axes.fitted(Structure::Tunnel(tunnel), None, track_count, openings)
    }

    /// Between two places, as east and north. What a joint asks for wins over `shape`.
    pub fn tunnel(
        &self,
        ends: [[f64; 2]; 2],
        shape: TunnelShape,
        joints: &[TunnelJoint],
    ) -> Option<Fitted> {
        let ends = ends.map(|[east, north]| DVec2::new(east, -north));
        let (path, places) = self.tunnel_path(ends, false, joints)?;
        let axes = Axes {
            origin: places[0].position,
            forward: places[0].forward,
        };
        let (low, high, _) = self.shared_tracks(&axes);
        let usual = usual_size(low, high);
        let [first, last] = path.joint_sizes();
        let sizes = [
            first.or(last).unwrap_or(usual),
            last.or(first).unwrap_or(usual),
        ];
        let known = path.joints.iter().flatten().next();
        Some(self.fitted_tunnel(&path, &places, |local| {
            let length = rounded(path_length(&local));
            let points = [0.0, length].into_iter().zip(sizes);
            let points = points.map(|(distance, size)| TunnelPoint {
                distance,
                size: rounded_size(size),
            });
            Tunnel {
                points: filled(points.collect(), USUAL_SPACING),
                path: local,
                shape: known.map_or(shape, |joint| joint.shape),
                point_spacing: USUAL_SPACING,
                masonry: known.map_or(Masonry::Stone, |joint| joint.masonry),
            }
        }))
    }

    /// The same tunnel on its tracks again, from its `path` in the world. `moved` is an end, 0 or 1,
    /// and its new place as east and north: the rest stays where it is.
    pub fn tunnel_again(
        &self,
        path: &[DVec3],
        tunnel: &Tunnel,
        moved: Option<(usize, [f64; 2])>,
        joints: &[TunnelJoint],
    ) -> Option<Fitted> {
        let mut ends = [plan(*path.first()?), plan(*path.last()?)];
        if let Some((end, [east, north])) = moved {
            ends[end] = DVec2::new(east, -north);
        }
        // The end that stays gives the distance from the tracks.
        let is_from_last = matches!(moved, Some((0, _)));
        if is_from_last {
            ends.reverse();
        }
        let (mut path, places) = self.tunnel_path(ends, true, joints)?;
        if is_from_last {
            path = path.reversed();
        }
        let sizes = path.joint_sizes();
        let shape = path
            .joints
            .iter()
            .flatten()
            .next()
            .map_or(tunnel.shape, |joint| joint.shape);
        Some(self.fitted_tunnel(&path, &places, |local| {
            let (old_length, length) = (tunnel.length(), rounded(path_length(&local)));
            let place = |distance: f64| match moved {
                Some((0, _)) => distance + length - old_length,
                Some(_) => distance,
                None => distance * length / old_length,
            };
            let old_place = |distance: f64| match moved {
                Some((0, _)) => distance - length + old_length,
                Some(_) => distance,
                None => distance * old_length / length,
            };
            let margin = CLOSEST_SHARE * tunnel.point_spacing.min(length);
            let margin = if moved.is_some() { margin } else { 0.01 };
            let inner = &tunnel.points[1..tunnel.points.len() - 1];
            let inner = inner.iter().filter_map(|point| {
                let distance = rounded(place(point.distance));
                let is_kept = distance > margin && distance < length - margin;
                is_kept.then_some(TunnelPoint { distance, ..*point })
            });
            let end = |distance: f64, size: Option<TunnelSize>| TunnelPoint {
                distance,
                size: rounded_size(size.unwrap_or_else(|| tunnel.size_at(old_place(distance)))),
            };
            let mut points = vec![end(0.0, sizes[0])];
            points.extend(inner);
            points.push(end(length, sizes[1]));
            if moved.is_some() {
                points = filled(points, tunnel.point_spacing);
            }
            Tunnel {
                path: local,
                shape,
                points,
                ..tunnel.clone()
            }
        }))
    }

    /// The path of the lining of a mouth, `length` metres long, in the axes of its object.
    pub fn lining_path(&self, object: &PlacedObject, length: f64) -> Option<Vec<[f64; 3]>> {
        let axes = axes_of(object)?;
        let start = self.nearest_track(plan(axes.origin))?;
        let pose = self.track().segment(start.0)?.pose_at(start.1);
        let direction = pose.forward().dot(axes.forward).signum();
        self.lining(start, direction, length, &axes)
    }

    /// As far from the track all along as at the origin of the axes.
    pub(super) fn lining(
        &self,
        start: (SegmentId, f64),
        direction: f64,
        length: f64,
        axes: &Axes,
    ) -> Option<Vec<[f64; 3]>> {
        let count = (length / STEP).ceil().max(1.0) as usize;
        let step = length / count as f64;
        let places = self.walk(start, direction, step, count);
        let first = places.first()?;
        let middle = (axes.origin - first.position).dot(DVec3::Y.cross(first.forward));
        let mut points: Vec<DVec3> = places
            .iter()
            .map(|place| place.position + DVec3::Y.cross(place.forward) * middle)
            .collect();
        // Straight on where the track ends.
        while points.len() <= count {
            points.push(points[points.len() - 1] + places[places.len() - 1].forward * step);
        }
        let local = points.into_iter().map(|point| axes.local(point));
        Some(local.map(|point| point.to_array().map(rounded)).collect())
    }
}

/// Around tracks whose offsets go from `low` to `high`.
pub(super) fn usual_size(low: f64, high: f64) -> TunnelSize {
    let width = rounded(ONE_TRACK + high - low);
    TunnelSize {
        width,
        height: 6.6_f64.max(width / 2.0 + 2.0),
        offset: 0.0,
    }
}

/// Sets the ends of a tunnel that touched the mouth `before` to what the mouth is `after` a change.
/// `tunnel` is an object. Nothing when it did not touch it.
pub fn tunnel_after_mouth(
    tunnel_object: &PlacedObject,
    before: &TunnelJoint,
    after: &TunnelJoint,
) -> Option<Tunnel> {
    const SAME_PLACE: f64 = 0.05;
    /// Farther, the tunnel has to follow the track again.
    const LARGEST_MOVEMENT: f64 = 2.0;
    let axes = axes_of(tunnel_object)?;
    let Some(Structure::Tunnel(tunnel)) = tunnel_object.structure.as_deref() else {
        return None;
    };
    if before.place.distance(after.place) > LARGEST_MOVEMENT {
        return None;
    }
    let end = joints_of(tunnel_object)
        .iter()
        .position(|joint| joint.place.distance(before.place) < SAME_PLACE)?;
    let mut changed = tunnel.clone();
    let last = changed.path.len() - 1;
    let place = if end == 0 { 0 } else { last };
    if before.place.distance(after.place) > 0.001 {
        changed.path[place] = axes.local(after.place).to_array().map(rounded);
        let length = path_length(&changed.path);
        let change = length - tunnel.length();
        let last_point = changed.points.len() - 1;
        for (index, point) in changed.points.iter_mut().enumerate() {
            if index == last_point || (end == 0 && index > 0) {
                point.distance += change;
            }
        }
    }
    let size = if end == 0 {
        after.size
    } else {
        turned(after.size)
    };
    let point = if end == 0 {
        0
    } else {
        changed.points.len() - 1
    };
    changed.points[point].size = size;
    changed.shape = after.shape;
    Structure::Tunnel(changed.clone()).validate().ok()?;
    Some(changed)
}

/// The end of the lining of a mouth.
pub fn mouth_joint(object: &PlacedObject) -> Option<TunnelJoint> {
    matches!(
        object.structure.as_deref(),
        Some(Structure::TunnelPortal(TunnelPortal { .. }))
    )
    .then(|| joints_of(object).into_iter().next())
    .flatten()
}
