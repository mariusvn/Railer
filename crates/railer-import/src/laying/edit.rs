//! Changes to a laid track, one at a time. Every function leaves its input as it is, and returns
//! a track that the game accepts or an error to show to the author.
//!
//! Unless stated otherwise, the ends of the segment keep their position, direction, height and
//! gradient, so its neighbours never move. Speed limits, platforms, bridges, tunnels, signals and
//! signs stay at their place on the ground.

use anyhow::{Context, bail, ensure};
use glam::DVec2;
use railer_sim::format::track::{
    CantPoint, LayoutElement, Node, NodeId, NodeKind, Platform, PlatformId, ProfileElement,
    Segment, SegmentEnd, SegmentId, Side, SpeedLimit, StructureSection, TrackFile, TravelDirection,
};

use super::alignment::{Alignment, Bend, Curve, Pose};
use super::assembly::segment as rounded_segment;
use super::cant::{cant_at, slice};
use super::check;
use super::fit::{Variable, end_gap, satisfy};
use super::profile::{Level, Profile, ProfilePoint};
use super::rules::{MAXIMUM_GRADIENT, SMALLEST_RADIUS, shorten_to_fit, transition_length};
pub use super::rules::{TURNOUTS, Turnout};

/// Cuts leave at least this much on both sides.
const SHORTEST_SEGMENT: f64 = 0.5;
const SHORTEST_SECTION: f64 = 0.01;
/// Free ends closer than this can be joined.
const JOINT_POSITION_TOLERANCE: f64 = 0.001;
const JOINT_ANGLE_TOLERANCE: f64 = 0.0001;
/// Gaps that a correction can hide, in metres.
const NEGLIGIBLE_GAP: f64 = 1e-5;
const DEFAULT_SPEED: f64 = 100.0;
/// Radius of the curves added to a track to move one of its points.
const BUMP_RADIUS: f64 = 5000.0;
const SHORTEST_BUMP_REACH: f64 = 20.0;
const SHORTEST_PLAIN_LENGTH: f64 = 5.0;
/// Relative change of curvature accepted on the curves around an edit.
const LARGEST_CURVATURE_CHANGE: f64 = 0.5;
const SAMPLE_STEP: f64 = 10.0;
const GRADIENT_MARGIN: f64 = 20.0;
const LONGEST_END_SLOPE: f64 = 50.0;
const SWITCH_CANT_RAMP: f64 = 2.0;
const TRANSITION_SHARE: f64 = 0.8;

/// Something attached to a stretch of a segment.
trait Section: Clone {
    fn place(&mut self) -> (&mut SegmentId, &mut f64, &mut f64);

    /// Whether two neighbours are two parts of the same thing.
    fn continues(&self, other: &Self) -> bool;
}

impl Section for SpeedLimit {
    fn place(&mut self) -> (&mut SegmentId, &mut f64, &mut f64) {
        (
            &mut self.segment,
            &mut self.start_distance,
            &mut self.end_distance,
        )
    }

    fn continues(&self, other: &Self) -> bool {
        self.kilometres_per_hour == other.kilometres_per_hour
    }
}

impl Section for StructureSection {
    fn place(&mut self) -> (&mut SegmentId, &mut f64, &mut f64) {
        (
            &mut self.segment,
            &mut self.start_distance,
            &mut self.end_distance,
        )
    }

    fn continues(&self, other: &Self) -> bool {
        self.kind == other.kind
    }
}

impl Section for Platform {
    fn place(&mut self) -> (&mut SegmentId, &mut f64, &mut f64) {
        (
            &mut self.segment,
            &mut self.start_distance,
            &mut self.end_distance,
        )
    }

    fn continues(&self, other: &Self) -> bool {
        self.station == other.station
            && self.track == other.track
            && self.side == other.side
            && self.height == other.height
    }
}

/// Places and directions of the signals and signs.
fn marks(
    track: &mut TrackFile,
) -> impl Iterator<Item = (&mut SegmentId, &mut f64, &mut TravelDirection)> {
    let signals = track.signals.iter_mut().map(|signal| {
        (
            &mut signal.segment,
            &mut signal.distance,
            &mut signal.direction,
        )
    });
    let signs = track
        .signs
        .iter_mut()
        .map(|sign| (&mut sign.segment, &mut sign.distance, &mut sign.direction));
    signals.chain(signs)
}

/// Changes every section of a segment, and its signals and signs, which are sections without
/// length. Other sections left without length are an error.
fn change_sections(
    track: &mut TrackFile,
    segment: SegmentId,
    change: impl Fn(&mut SegmentId, &mut f64, &mut f64),
) -> anyhow::Result<()> {
    fn apply<S: Section>(
        sections: &mut [S],
        segment: SegmentId,
        change: &impl Fn(&mut SegmentId, &mut f64, &mut f64),
    ) -> bool {
        sections.iter_mut().all(|section| {
            let (id, start, end) = section.place();
            if *id != segment {
                return true;
            }
            change(id, start, end);
            *end > *start
        })
    }
    ensure!(
        apply(&mut track.speed_limits, segment, &change)
            && apply(&mut track.platforms, segment, &change)
            && apply(&mut track.structures, segment, &change),
        "no space is left for a speed limit, a platform, a bridge or a tunnel of this segment"
    );
    for (id, distance, _) in marks(track) {
        if *id == segment {
            let mut start = *distance;
            change(id, &mut start, distance);
            *distance = distance.max(0.0);
        }
    }
    Ok(())
}

/// Moves what is after `distance` to the segment `second`. Returns the new halves of the sections
/// that were on both sides.
fn cut_sections<S: Section>(
    sections: &mut [S],
    segment: SegmentId,
    distance: f64,
    second: SegmentId,
) -> Vec<S> {
    let mut halves = Vec::new();
    for section in sections {
        let mut half = section.clone();
        let (id, start, end) = section.place();
        if *id != segment || *end <= distance {
            continue;
        }
        if *start >= distance - SHORTEST_SECTION {
            *id = second;
            *start = (*start - distance).max(0.0);
            *end -= distance;
            continue;
        }
        if *end > distance + SHORTEST_SECTION {
            let (half_id, half_start, half_end) = half.place();
            *half_id = second;
            *half_start = 0.0;
            *half_end -= distance;
            halves.push(half);
        }
        *end = distance;
    }
    halves
}

/// Puts back together the two halves of what a cut had divided at `distance`.
fn merge_sections<S: Section>(sections: &mut Vec<S>, segment: SegmentId, distance: f64) {
    let touches = |section: &mut S, is_before: bool| {
        let (id, start, end) = section.place();
        let edge = if is_before { *end } else { *start };
        *id == segment && (edge - distance).abs() < SHORTEST_SECTION
    };
    let mut index = 0;
    while index < sections.len() {
        if touches(&mut sections[index], true) {
            let other = (0..sections.len()).find(|&other| {
                other != index
                    && touches(&mut sections[other], false)
                    && sections[index].continues(&sections[other])
            });
            if let Some(other) = other {
                let end = *sections[other].place().2;
                *sections[index].place().2 = end;
                sections.remove(other);
                return;
            }
        }
        index += 1;
    }
}

fn segment_index(track: &TrackFile, segment: SegmentId) -> anyhow::Result<usize> {
    track
        .segments
        .iter()
        .position(|other| other.id == segment)
        .with_context(|| format!("segment {} does not exist", segment.0))
}

fn new_segment_id(track: &TrackFile) -> SegmentId {
    let last = track.segments.iter().map(|segment| segment.id.0).max();
    SegmentId(last.unwrap_or(0) + 1)
}

fn add_node(track: &mut TrackFile, kind: NodeKind) {
    let last = track.nodes.iter().map(|node| node.id.0).max();
    track.nodes.push(Node {
        id: NodeId(last.unwrap_or(0) + 1),
        kind,
    });
}

fn change_ends(track: &mut TrackFile, change: impl Fn(SegmentEnd) -> SegmentEnd) {
    for node in &mut track.nodes {
        node.kind = match node.kind {
            NodeKind::TrackEnd(end) => NodeKind::TrackEnd(change(end)),
            NodeKind::Joint(first, second) => NodeKind::Joint(change(first), change(second)),
            NodeKind::Switch {
                stem,
                through,
                diverging,
            } => NodeKind::Switch {
                stem: change(stem),
                through: change(through),
                diverging: change(diverging),
            },
        };
    }
}

/// Takes a segment end off its node. What it was connected to stays connected when a train could
/// go through, and becomes an end of the track otherwise.
fn detach(track: &mut TrackFile, end: SegmentEnd) {
    let Some(index) = track
        .nodes
        .iter()
        .position(|node| node.kind.segment_ends().contains(&end))
    else {
        return;
    };
    match track.nodes[index].kind {
        NodeKind::TrackEnd(_) => {
            track.nodes.remove(index);
        }
        NodeKind::Joint(first, second) => {
            let other = if first == end { second } else { first };
            track.nodes[index].kind = NodeKind::TrackEnd(other);
        }
        NodeKind::Switch {
            stem,
            through,
            diverging,
        } => {
            if end == stem {
                track.nodes[index].kind = NodeKind::TrackEnd(through);
                add_node(track, NodeKind::TrackEnd(diverging));
            } else {
                let other = if end == through { diverging } else { through };
                track.nodes[index].kind = NodeKind::Joint(stem, other);
            }
        }
    }
}

/// Everything about one segment, ready to be measured.
struct Shape {
    alignment: Alignment,
    curve: Curve,
    profile: Profile,
    cant: Vec<CantPoint>,
}

impl Shape {
    fn new(segment: &Segment) -> Self {
        let alignment = Alignment::from_segment(segment);
        let curve = alignment.curve();
        Self {
            curve,
            alignment,
            profile: Profile::from_elements(segment.start.height, &segment.profile),
            cant: segment.cant.clone(),
        }
    }

    /// The part between two distances, as a segment.
    fn part(&self, id: SegmentId, from: f64, to: f64) -> Segment {
        let (start_height, profile) = self.profile.slice(from, to);
        let cant = if self.cant.is_empty() {
            Vec::new()
        } else {
            slice(&self.cant, from, to)
        };
        rounded_segment(
            id,
            self.curve.pose_at(from),
            start_height,
            self.curve.elements(from, to),
            profile,
            cant,
        )
    }

    fn whole(&self, id: SegmentId) -> Segment {
        self.part(id, 0.0, self.curve.length)
    }

    /// The bend whose constant part holds a distance.
    fn bend_at(&self, distance: f64) -> usize {
        let mut joint = 0.0;
        let bends = &self.alignment.bends;
        for (index, bend) in bends.iter().enumerate() {
            joint += bend.length;
            if distance <= joint {
                return index;
            }
        }
        bends.len() - 1
    }
}

fn ensure_inside(curve: &Curve, distance: f64, margin: f64) -> anyhow::Result<()> {
    ensure!(
        distance >= margin && distance <= curve.length - margin,
        "expected a place at least {margin} m away from both ends of the segment"
    );
    Ok(())
}

/// Speed of the trains, for the clothoids and roundings of a segment.
fn speed_on(track: &TrackFile, segment: SegmentId) -> impl Fn(f64) -> f64 + use<> {
    let limits: Vec<SpeedLimit> = track
        .speed_limits
        .iter()
        .filter(|limit| limit.segment == segment)
        .copied()
        .collect();
    move |distance| {
        limits
            .iter()
            .filter(|limit| (limit.start_distance..=limit.end_distance).contains(&distance))
            .map(|limit| limit.kilometres_per_hour)
            .reduce(f64::min)
            .unwrap_or(DEFAULT_SPEED)
    }
}

/// Divides a segment in two. The first part keeps the identifier, the second one is returned. A
/// speed limit, platform, bridge or tunnel on both sides is divided too.
pub fn cut_segment(
    track: &TrackFile,
    segment: SegmentId,
    distance: f64,
) -> anyhow::Result<(TrackFile, SegmentId)> {
    let mut track = track.clone();
    let index = segment_index(&track, segment)?;
    let shape = Shape::new(&track.segments[index]);
    ensure_inside(&shape.curve, distance, SHORTEST_SEGMENT)?;
    let second = new_segment_id(&track);
    let first_part = shape.part(segment, 0.0, distance);
    // Items end exactly where the rounded segment does.
    let distance = first_part.length();
    track.segments[index] = first_part;
    track
        .segments
        .insert(index + 1, shape.part(second, distance, shape.curve.length));
    change_ends(&mut track, |end| {
        if end == SegmentEnd::End(segment) {
            SegmentEnd::End(second)
        } else {
            end
        }
    });
    add_node(
        &mut track,
        NodeKind::Joint(SegmentEnd::End(segment), SegmentEnd::Start(second)),
    );

    let limits = cut_sections(&mut track.speed_limits, segment, distance, second);
    track.speed_limits.extend(limits);
    let structures = cut_sections(&mut track.structures, segment, distance, second);
    track.structures.extend(structures);
    let last_id = track
        .platforms
        .iter()
        .map(|platform| platform.id.0)
        .max()
        .unwrap_or(0);
    let platforms = cut_sections(&mut track.platforms, segment, distance, second);
    track.platforms.extend(
        (last_id + 1..)
            .zip(platforms)
            .map(|(id, platform)| Platform {
                id: PlatformId(id),
                ..platform
            }),
    );
    for (id, mark_distance, _) in marks(&mut track) {
        if *id == segment && *mark_distance > distance {
            *id = second;
            *mark_distance -= distance;
        }
    }
    check(&track)?;
    Ok((track, second))
}

/// Swaps the start and the end of a segment. Trains see no difference.
pub fn reverse_segment(track: &TrackFile, segment: SegmentId) -> anyhow::Result<TrackFile> {
    let mut track = track.clone();
    let index = segment_index(&track, segment)?;
    let shape = Shape::new(&track.segments[index]);
    let length = shape.curve.length;
    let old = &track.segments[index];
    let layout = old
        .layout
        .iter()
        .rev()
        .map(|element| match *element {
            LayoutElement::Straight { length } => LayoutElement::Straight { length },
            LayoutElement::Arc { length, radius } => LayoutElement::Arc {
                length,
                radius: -radius,
            },
            LayoutElement::Clothoid {
                length,
                start_radius,
                end_radius,
            } => LayoutElement::Clothoid {
                length,
                start_radius: end_radius.map(|radius| -radius),
                end_radius: start_radius.map(|radius| -radius),
            },
        })
        .collect();
    let profile = old
        .profile
        .iter()
        .rev()
        .map(|element| match *element {
            ProfileElement::Gradient { length, per_mille } => ProfileElement::Gradient {
                length,
                per_mille: -per_mille,
            },
            ProfileElement::Rounding {
                length,
                start_per_mille,
                end_per_mille,
            } => ProfileElement::Rounding {
                length,
                start_per_mille: -end_per_mille,
                end_per_mille: -start_per_mille,
            },
        })
        .collect();
    let cant = old
        .cant
        .iter()
        .rev()
        .map(|point| CantPoint {
            distance: (length - point.distance).max(0.0),
            millimetres: -point.millimetres,
        })
        .collect();
    track.segments[index] = rounded_segment(
        segment,
        shape.curve.end.reversed(),
        shape.profile.at(length).height,
        layout,
        profile,
        cant,
    );
    change_ends(&mut track, |end| match end {
        SegmentEnd::Start(id) if id == segment => SegmentEnd::End(id),
        SegmentEnd::End(id) if id == segment => SegmentEnd::Start(id),
        other => other,
    });
    let length = track.segments[index].length();
    change_sections(&mut track, segment, |_, start, end| {
        (*start, *end) = ((length - *end).max(0.0), (length - *start).min(length));
    })?;
    for platform in &mut track.platforms {
        if platform.segment == segment {
            platform.side = platform.side.opposite();
        }
    }
    for (id, _, direction) in marks(&mut track) {
        if *id == segment {
            *direction = match *direction {
                TravelDirection::Forward => TravelDirection::Backward,
                TravelDirection::Backward => TravelDirection::Forward,
            };
        }
    }
    check(&track)?;
    Ok(track)
}

/// Keeps the part of a segment between two distances. Where something is removed, the track stops
/// and its old neighbours are disconnected.
pub fn trim_segment(
    track: &TrackFile,
    segment: SegmentId,
    start_distance: f64,
    end_distance: f64,
) -> anyhow::Result<TrackFile> {
    let mut track = track.clone();
    let index = segment_index(&track, segment)?;
    let shape = Shape::new(&track.segments[index]);
    let (start, end) = (
        start_distance.max(0.0),
        end_distance.min(shape.curve.length),
    );
    ensure!(
        end - start >= SHORTEST_SEGMENT,
        "expected at least {SHORTEST_SEGMENT} m to keep"
    );
    let part = shape.part(segment, start, end);
    let length = part.length();
    track.segments[index] = part;
    for (is_removed, segment_end) in [
        (start > 0.0, SegmentEnd::Start(segment)),
        (end < shape.curve.length, SegmentEnd::End(segment)),
    ] {
        if is_removed {
            detach(&mut track, segment_end);
            add_node(&mut track, NodeKind::TrackEnd(segment_end));
        }
    }

    fn trim<S: Section>(sections: &mut Vec<S>, segment: SegmentId, start: f64, length: f64) {
        sections.retain_mut(|section| {
            let (id, first, last) = section.place();
            if *id != segment {
                return true;
            }
            *first = (*first - start).max(0.0);
            *last = (*last - start).min(length);
            *last - *first >= SHORTEST_SECTION
        });
    }
    trim(&mut track.speed_limits, segment, start, length);
    trim(&mut track.platforms, segment, start, length);
    trim(&mut track.structures, segment, start, length);
    let is_kept = |id: SegmentId, distance: &mut f64| {
        if id != segment {
            return true;
        }
        let moved = *distance - start;
        *distance = moved.clamp(0.0, length);
        (moved - *distance).abs() < SHORTEST_SECTION
    };
    track
        .signals
        .retain_mut(|signal| is_kept(signal.segment, &mut signal.distance));
    track
        .signs
        .retain_mut(|sign| is_kept(sign.segment, &mut sign.distance));
    check(&track)?;
    Ok(track)
}

/// Makes one segment of two. They are connected by a joint, or both stop at the same place in the
/// same direction. The first one keeps its identifier and its direction.
pub fn join_segments(
    track: &TrackFile,
    first: SegmentId,
    second: SegmentId,
) -> anyhow::Result<TrackFile> {
    ensure!(first != second, "expected two different segments");
    let mut track = track.clone();
    let (first_end, second_end) = meeting_ends(&track, first, second)?;
    let is_first_reversed = first_end == SegmentEnd::Start(first);
    if is_first_reversed {
        track = reverse_segment(&track, first)?;
    }
    if second_end == SegmentEnd::End(second) {
        track = reverse_segment(&track, second)?;
    }

    let first_index = segment_index(&track, first)?;
    let second_index = segment_index(&track, second)?;
    let before = Shape::new(&track.segments[first_index]);
    let after = Shape::new(&track.segments[second_index]);
    let joint = before.curve.length;

    let mut alignment = joined_alignment(&before.alignment, &after.alignment);
    let gap = end_gap(&alignment, after.curve.end);
    if gap.iter().any(|gap| gap.abs() > NEGLIGIBLE_GAP) {
        let variables = variables_around(&alignment, 0, alignment.bends.len(), None);
        alignment = satisfy(&alignment, &variables, |alignment| {
            end_gap(alignment, after.curve.end).to_vec()
        })
        .context("the two segments do not meet well enough to be joined")?;
    }
    let curve = alignment.curve();

    let elements = joined_elements(&track.segments[first_index], &track.segments[second_index]);
    let mut profile = Profile::from_elements(track.segments[first_index].start.height, &elements);
    let last = profile.points.len() - 1;
    profile.points[last].distance = curve.length;
    settle(
        &mut profile,
        before.profile.at(0.0),
        after.profile.at(after.curve.length),
        speed_on(&track, first),
    );

    let whole = Shape {
        cant: joined_cant(&before, &after),
        alignment,
        curve,
        profile,
    };
    track.segments[first_index] = whole.whole(first);
    track.segments.remove(second_index);
    track.nodes.retain(|node| {
        !node
            .kind
            .segment_ends()
            .iter()
            .any(|end| *end == SegmentEnd::End(first) || *end == SegmentEnd::Start(second))
    });
    change_ends(&mut track, |end| {
        if end == SegmentEnd::End(second) {
            SegmentEnd::End(first)
        } else {
            end
        }
    });
    let length = segment_index(&track, first).map(|index| track.segments[index].length())?;
    change_sections(&mut track, second, |id, start, end| {
        *id = first;
        *start += joint;
        *end = (*end + joint).min(length);
    })?;
    merge_sections(&mut track.speed_limits, first, joint);
    merge_sections(&mut track.platforms, first, joint);
    merge_sections(&mut track.structures, first, joint);
    if is_first_reversed {
        track = reverse_segment(&track, first)?;
    }
    check(&track)?;
    Ok(track)
}

/// The ends by which two segments can be joined.
fn meeting_ends(
    track: &TrackFile,
    first: SegmentId,
    second: SegmentId,
) -> anyhow::Result<(SegmentEnd, SegmentEnd)> {
    let is_of = |end: SegmentEnd, segment: SegmentId| {
        end == SegmentEnd::Start(segment) || end == SegmentEnd::End(segment)
    };
    let mut free_ends = Vec::new();
    for node in &track.nodes {
        match node.kind {
            NodeKind::Joint(one, other) => {
                if is_of(one, first) && is_of(other, second) {
                    return Ok((one, other));
                }
                if is_of(one, second) && is_of(other, first) {
                    return Ok((other, one));
                }
            }
            NodeKind::TrackEnd(end) => free_ends.push(end),
            NodeKind::Switch { .. } => {}
        }
    }
    let first_curve = Shape::new(&track.segments[segment_index(track, first)?]).curve;
    let second_curve = Shape::new(&track.segments[segment_index(track, second)?]).curve;
    // Going out of the segment.
    let pose = |end: SegmentEnd, curve: &Curve| match end {
        SegmentEnd::Start(_) => curve.pose_at(0.0).reversed(),
        SegmentEnd::End(_) => curve.end,
    };
    for &one in free_ends.iter().filter(|end| is_of(**end, first)) {
        for &other in free_ends.iter().filter(|end| is_of(**end, second)) {
            let leaving = pose(one, &first_curve);
            let entering = pose(other, &second_curve).reversed();
            if leaving.position.distance(entering.position) <= JOINT_POSITION_TOLERANCE
                && leaving.forward().distance(entering.forward()) <= JOINT_ANGLE_TOLERANCE
            {
                return Ok((one, other));
            }
        }
    }
    bail!(
        "segments {} and {} are neither connected by a joint nor end to end",
        first.0,
        second.0
    )
}

fn joined_alignment(before: &Alignment, after: &Alignment) -> Alignment {
    let mut bends = before.bends.clone();
    let seam = bends.len() - 1;
    let next = after.bends[0];
    let is_same = (bends[seam].curvature - next.curvature).abs() <= 1e-6 * next.curvature.abs();
    if !is_same {
        bends.extend(&after.bends);
        return Alignment { bends, ..*before };
    }
    bends[seam].length += next.length;
    bends[seam].transition = next.transition;
    bends.extend(&after.bends[1..]);
    let mut alignment = Alignment { bends, ..*before };

    // Two halves of one clothoid.
    if seam > 0
        && seam + 1 < alignment.bends.len()
        && alignment.plain_length(seam).abs() < NEGLIGIBLE_GAP
    {
        let bends = &mut alignment.bends;
        let (first, middle, last) = (bends[seam - 1], bends[seam], bends[seam + 1]);
        let rate = (middle.curvature - first.curvature) / first.transition;
        let next_rate = (last.curvature - middle.curvature) / middle.transition;
        if (rate - next_rate).abs() <= 1e-4 * rate.abs() {
            let transition = first.transition + middle.transition;
            bends[seam - 1].length += (transition - first.transition) / 2.0;
            bends[seam - 1].transition = transition;
            bends[seam + 1].length += (transition - middle.transition) / 2.0;
            bends.remove(seam);
        }
    }
    alignment
}

/// Profile elements of two segments that follow each other, with the two halves of a slope or a
/// rounding put back together.
fn joined_elements(before: &Segment, after: &Segment) -> Vec<ProfileElement> {
    let mut elements = before.profile.clone();
    let mut following = after.profile.iter().copied();
    let is_same = |first: f64, second: f64| (first - second).abs() < 1e-5;
    if let (Some(&last), Some(next)) = (elements.last(), following.next()) {
        let length = last.length() + next.length();
        let merged = match (last, next) {
            (
                ProfileElement::Gradient { per_mille, .. },
                ProfileElement::Gradient {
                    per_mille: next_per_mille,
                    ..
                },
            ) if is_same(per_mille, next_per_mille) => {
                Some(ProfileElement::Gradient { length, per_mille })
            }
            (
                ProfileElement::Rounding {
                    length: first_length,
                    start_per_mille,
                    end_per_mille: middle,
                },
                ProfileElement::Rounding { end_per_mille, .. },
            ) if is_same(
                start_per_mille + (end_per_mille - start_per_mille) * first_length / length,
                middle,
            ) =>
            {
                Some(ProfileElement::Rounding {
                    length,
                    start_per_mille,
                    end_per_mille,
                })
            }
            _ => None,
        };
        if let Some(merged) = merged {
            elements.pop();
            elements.push(merged);
        } else {
            elements.push(next);
        }
    }
    elements.extend(following);
    elements
}

fn joined_cant(before: &Shape, after: &Shape) -> Vec<CantPoint> {
    if before.cant.is_empty() && after.cant.is_empty() {
        return Vec::new();
    }
    let joint = before.curve.length;
    let mut points = slice(&before.cant, 0.0, joint);
    let following = slice(&after.cant, 0.0, after.curve.length);
    // `slice` leaves nothing where there is no cant.
    if points.is_empty() {
        points = [0.0, joint]
            .map(|distance| CantPoint {
                distance,
                millimetres: 0.0,
            })
            .to_vec();
    }
    points.pop();
    let seam = points.len();
    if following.is_empty() {
        points.extend(
            [joint, joint + after.curve.length].map(|distance| CantPoint {
                distance,
                millimetres: 0.0,
            }),
        );
    } else {
        points.extend(following.iter().map(|point| CantPoint {
            distance: point.distance + joint,
            ..*point
        }));
    }
    let seam_point = points.remove(seam);
    if (cant_at(&points, joint) - seam_point.millimetres).abs() > 1e-3 {
        points.insert(seam, seam_point);
    }
    points
}

/// Makes a profile reach the given levels at both ends.
fn settle(profile: &mut Profile, start: Level, end: Level, speed_at: impl Fn(f64) -> f64) {
    let length = profile.length();
    let (first, last) = (profile.at(0.0), profile.at(length));
    let is_settled = (first.height - start.height).abs() < NEGLIGIBLE_GAP
        && (last.height - end.height).abs() < NEGLIGIBLE_GAP
        && (first.gradient - start.gradient).abs() < 1e-6
        && (last.gradient - end.gradient).abs() < 1e-6;
    if !is_settled {
        profile.fit_ends(start, end);
        profile.round(speed_at);
    }
}

/// Lengths and curvatures of the bends within `reach` of a bend, except one of them.
fn variables_around(
    alignment: &Alignment,
    bend: usize,
    reach: usize,
    excluded: Option<Variable>,
) -> Vec<Variable> {
    let first = bend.saturating_sub(reach);
    let last = (bend + reach).min(alignment.bends.len() - 1);
    (first..=last)
        .flat_map(|index| {
            let is_curve = alignment.bends[index].curvature != 0.0;
            [
                Some(Variable::Length(index)),
                is_curve.then_some(Variable::Curvature(index)),
            ]
        })
        .flatten()
        .filter(|variable| Some(*variable) != excluded)
        .collect()
}

/// Adjusts the bends around an edit, as few as possible, until `gaps` are 0.
fn adjust_around(
    alignment: &Alignment,
    bend: usize,
    excluded: Option<Variable>,
    gaps: impl Fn(&Alignment) -> Vec<f64>,
    is_accepted: impl Fn(&Alignment) -> bool,
) -> Option<Alignment> {
    let gap_count = gaps(alignment).len();
    (1..alignment.bends.len().max(2)).find_map(|reach| {
        let variables = variables_around(alignment, bend, reach, excluded);
        if variables.len() < gap_count {
            return None;
        }
        satisfy(alignment, &variables, &gaps).filter(|adjusted| {
            let is_reasonable = (0..alignment.bends.len()).all(|index| {
                let (old, new) = (
                    alignment.bends[index].curvature,
                    adjusted.bends[index].curvature,
                );
                let least = alignment.plain_length(index).min(SHORTEST_PLAIN_LENGTH);
                adjusted.plain_length(index) >= least.max(0.0) - 1e-6
                    && (new - old).abs() <= LARGEST_CURVATURE_CHANGE * old.abs()
            });
            is_reasonable && is_accepted(adjusted)
        })
    })
}

/// Starts and ends of the constant part of each bend.
fn boundaries(alignment: &Alignment) -> Vec<f64> {
    let mut joint = 0.0;
    alignment
        .bends
        .iter()
        .enumerate()
        .flat_map(|(index, bend)| {
            let start = joint + alignment.transition_before(index) / 2.0;
            joint += bend.length;
            [start, joint - bend.transition / 2.0]
        })
        .collect()
}

/// Linear between boundaries: `old` and `new` are the same places before and after a change.
fn moved_distance(old: &[f64], new: &[f64], distance: f64) -> f64 {
    let next = old
        .partition_point(|&boundary| boundary <= distance)
        .clamp(1, old.len() - 1);
    let (start, end) = (old[next - 1], old[next]);
    if end - start < 1e-9 {
        return new[next];
    }
    let ratio = ((distance - start) / (end - start)).clamp(0.0, 1.0);
    new[next - 1] + ratio * (new[next] - new[next - 1])
}

fn moved_profile(profile: &Profile, length: f64, place: impl Fn(f64) -> f64) -> Profile {
    let last = profile.points.len() - 1;
    Profile {
        points: profile
            .points
            .iter()
            .enumerate()
            .map(|(index, point)| {
                let distance = if index == 0 {
                    0.0
                } else if index == last {
                    length
                } else {
                    place(point.distance)
                };
                let half = point.rounding / 2.0;
                // Stays centred and never grows over its neighbours.
                let rounding = if half > 0.0 {
                    let before = distance - place(point.distance - half);
                    let after = place(point.distance + half) - distance;
                    2.0 * before.min(after).max(0.0)
                } else {
                    0.0
                };
                ProfilePoint {
                    distance,
                    height: point.height,
                    rounding,
                }
            })
            .collect(),
    }
}

fn moved_cant(cant: &[CantPoint], length: f64, place: impl Fn(f64) -> f64) -> Vec<CantPoint> {
    let mut points: Vec<CantPoint> = Vec::new();
    for point in cant {
        let distance = place(point.distance).clamp(0.0, length);
        if points
            .last()
            .is_none_or(|last| distance > last.distance + 1e-4)
        {
            points.push(CantPoint { distance, ..*point });
        }
    }
    points
}

/// Gives a segment another layout between the same ends. `place` gives the new distance of an
/// old one.
fn replace_alignment(
    track: &TrackFile,
    segment: SegmentId,
    alignment: Alignment,
    place: impl Fn(f64) -> f64,
) -> anyhow::Result<TrackFile> {
    let mut track = track.clone();
    let index = segment_index(&track, segment)?;
    let old = Shape::new(&track.segments[index]);
    let curve = alignment.curve();
    let old_length = old.curve.length;
    let length = curve.length;
    let place = |distance: f64| {
        if distance <= 0.0 {
            0.0
        } else if distance >= old_length - 1e-6 {
            length
        } else {
            place(distance).clamp(0.0, length)
        }
    };
    // The cant follows the curves. The rest belongs to the ground, and stays as close as possible
    // to where it was.
    let stay = |distance: f64| {
        let guess = place(distance);
        if guess <= 0.0 || guess >= length {
            return guess;
        }
        curve
            .project(old.curve.pose_at(distance).position, guess, 12)
            .clamp(0.0, length)
    };
    let mut profile = moved_profile(&old.profile, length, stay);
    settle(
        &mut profile,
        old.profile.at(0.0),
        old.profile.at(old_length),
        speed_on(&track, segment),
    );
    let new = Shape {
        cant: moved_cant(&old.cant, length, place),
        alignment,
        curve: curve.clone(),
        profile,
    };
    track.segments[index] = new.whole(segment);
    let length = track.segments[index].length();
    change_sections(&mut track, segment, |_, start, end| {
        *start = stay(*start).min(length);
        *end = stay(*end).min(length);
    })?;
    check(&track)?;
    Ok(track)
}

/// Moves the track sideways so that it passes through `position`, near `distance`. The curves
/// around are adjusted when that is enough. Otherwise, gentle curves are added.
pub fn move_control_point(
    track: &TrackFile,
    segment: SegmentId,
    distance: f64,
    position: DVec2,
) -> anyhow::Result<TrackFile> {
    let index = segment_index(track, segment)?;
    let shape = Shape::new(&track.segments[index]);
    ensure_inside(&shape.curve, distance, SHORTEST_SEGMENT)?;
    let distance = shape
        .curve
        .project(position, distance, 12)
        .clamp(SHORTEST_SEGMENT, shape.curve.length - SHORTEST_SEGMENT);
    let offset = shape.curve.pose_at(distance).offset_of(position);
    if offset.abs() < NEGLIGIBLE_GAP {
        return Ok(track.clone());
    }
    let end = shape.curve.end;
    let gaps = |alignment: &Alignment| {
        let curve = alignment.curve();
        let place = curve.project(position, distance, 12);
        let mut gaps = end_gap(alignment, end).to_vec();
        gaps.push(curve.pose_at(place).offset_of(position));
        gaps
    };
    // Nothing else moves much more than the point itself.
    let is_local = |alignment: &Alignment| {
        let curve = alignment.curve();
        let count = (shape.curve.length / SAMPLE_STEP).ceil() as usize;
        (0..=count).all(|sample| {
            let old_distance = (sample as f64 * SAMPLE_STEP).min(shape.curve.length);
            let old_position = shape.curve.pose_at(old_distance).position;
            let place = curve.project(old_position, old_distance, 12);
            curve.pose_at(place).offset_of(old_position).abs() < 1.5 * offset.abs() + 0.01
        })
    };
    let bend = shape.bend_at(distance);
    let moved = adjust_around(&shape.alignment, bend, None, gaps, is_local)
        .or_else(|| {
            let bumped = bumped_alignment(&shape, distance, offset, speed_on(track, segment))?;
            let centre = bumped.1;
            adjust_around(&bumped.0, centre, None, gaps, is_local)
        })
        .context("the track cannot reach this point: move it less, or further from the ends")?;
    let curve = moved.curve();
    replace_alignment(track, segment, moved, |old_distance| {
        let old_position = shape.curve.pose_at(old_distance).position;
        curve.project(old_position, old_distance, 12)
    })
}

/// Adds a gentle sideways bump to a layout, with its highest point at `distance`. Also returns the
/// bend at its middle.
fn bumped_alignment(
    shape: &Shape,
    distance: f64,
    offset: f64,
    speed_at: impl Fn(f64) -> f64,
) -> Option<(Alignment, usize)> {
    let room = distance.min(shape.curve.length - distance) - SHORTEST_SEGMENT;
    let reach = (4.0 * offset.abs() * BUMP_RADIUS)
        .sqrt()
        .max(4.0 * SHORTEST_BUMP_REACH)
        .min(room);
    if reach < SHORTEST_BUMP_REACH {
        return None;
    }
    // Four arcs of the same radius, the two middle ones in the same direction.
    let curvature = 4.0 * offset / (reach * reach);
    let edges = [
        (distance - reach, curvature),
        (distance - reach / 2.0, -curvature),
        (distance + reach / 2.0, curvature),
        (distance + reach, 0.0),
    ];
    let added_at = |place: f64| {
        edges
            .iter()
            .rev()
            .find(|(edge, _)| place > *edge)
            .map_or(0.0, |(_, curvature)| *curvature)
    };
    let mut bends: Vec<Bend> = Vec::new();
    let mut old_transitions = Vec::new();
    let mut start = 0.0;
    for bend in &shape.alignment.bends {
        let end = start + bend.length;
        let mut cuts: Vec<f64> = edges
            .iter()
            .map(|(edge, _)| *edge)
            .filter(|edge| *edge > start + 1.0 && *edge < end - 1.0)
            .collect();
        cuts.push(end);
        for cut in cuts {
            let middle = (start + cut) / 2.0;
            bends.push(Bend {
                length: cut - start,
                curvature: bend.curvature + added_at(middle),
                transition: 0.0,
            });
            old_transitions.push(if cut == end { bend.transition } else { 0.0 });
            start = cut;
        }
    }
    let mut joint = 0.0;
    let mut transitions: Vec<f64> = (1..bends.len())
        .map(|index| {
            joint += bends[index - 1].length;
            let usual = transition_length(
                bends[index - 1].curvature,
                bends[index].curvature,
                speed_at(joint),
            );
            if old_transitions[index - 1] > 0.0 {
                old_transitions[index - 1]
            } else {
                usual
            }
        })
        .collect();
    let lengths: Vec<f64> = bends.iter().map(|bend| bend.length).collect();
    shorten_to_fit(&mut transitions, &lengths, TRANSITION_SHARE);
    let mut joint = 0.0;
    let mut middle_bend = 0;
    for (index, bend) in bends.iter_mut().enumerate() {
        bend.transition = transitions.get(index).copied().unwrap_or(0.0);
        if distance > joint {
            middle_bend = index;
        }
        joint += bend.length;
    }
    Some((
        Alignment {
            start: shape.alignment.start,
            bends,
        },
        middle_bend,
    ))
}

/// Middle of a layout element, along the segment.
fn element_middle(segment: &Segment, element: usize) -> anyhow::Result<f64> {
    let chosen = segment.layout.get(element).with_context(|| {
        format!(
            "element {element}: segment {} only has {}",
            segment.id.0,
            segment.layout.len()
        )
    })?;
    let before: f64 = segment.layout[..element]
        .iter()
        .map(LayoutElement::length)
        .sum();
    Ok(before + chosen.length() / 2.0)
}

/// Changes the radius of an arc, positive to the right. `element` counts from 0. The clothoids
/// keep their lengths, and the elements around make up for the difference.
pub fn set_arc_radius(
    track: &TrackFile,
    segment: SegmentId,
    element: usize,
    radius: f64,
) -> anyhow::Result<TrackFile> {
    ensure!(
        radius.is_finite() && radius.abs() >= SMALLEST_RADIUS,
        "radius: expected at least {SMALLEST_RADIUS} m"
    );
    let index = segment_index(track, segment)?;
    let middle = element_middle(&track.segments[index], element)?;
    ensure!(
        matches!(
            track.segments[index].layout[element],
            LayoutElement::Arc { .. }
        ),
        "element {element}: expected an arc"
    );
    let shape = Shape::new(&track.segments[index]);
    let bend = shape.bend_at(middle);
    let mut wanted = shape.alignment.clone();
    wanted.bends[bend].curvature = radius.recip();
    keep_ends(
        track,
        segment,
        &shape,
        &wanted,
        bend,
        Some(Variable::Curvature(bend)),
    )
}

/// Changes the length of a clothoid. `element` counts from 0. The arcs and straights around make
/// up for the difference.
pub fn set_transition_length(
    track: &TrackFile,
    segment: SegmentId,
    element: usize,
    length: f64,
) -> anyhow::Result<TrackFile> {
    ensure!(
        length.is_finite() && length > 0.0,
        "length: expected a number above 0"
    );
    let index = segment_index(track, segment)?;
    let middle = element_middle(&track.segments[index], element)?;
    ensure!(
        matches!(
            track.segments[index].layout[element],
            LayoutElement::Clothoid { .. }
        ),
        "element {element}: expected a clothoid"
    );
    let shape = Shape::new(&track.segments[index]);
    // The middle of a clothoid is the joint between two bends.
    let bend = shape.bend_at(middle - 1e-6);
    let mut wanted = shape.alignment.clone();
    wanted.bends[bend].transition = length;
    keep_ends(track, segment, &shape, &wanted, bend, None)
}

fn keep_ends(
    track: &TrackFile,
    segment: SegmentId,
    shape: &Shape,
    wanted: &Alignment,
    bend: usize,
    excluded: Option<Variable>,
) -> anyhow::Result<TrackFile> {
    let end = shape.curve.end;
    let adjusted = adjust_around(
        wanted,
        bend,
        excluded,
        |alignment| end_gap(alignment, end).to_vec(),
        |_| true,
    )
    .context("the segment cannot keep both of its ends with this value: choose a closer one")?;
    let (old, new) = (boundaries(&shape.alignment), boundaries(&adjusted));
    replace_alignment(track, segment, adjusted, |distance| {
        moved_distance(&old, &new, distance)
    })
}

/// Adds a track beside a whole segment, connected to nothing. `spacing` is between the middles of
/// the tracks, positive to the right. Speed limits, bridges and tunnels are copied, not the
/// platforms, the signals and the signs. Returns the new segment.
pub fn add_parallel_track(
    track: &TrackFile,
    segment: SegmentId,
    spacing: f64,
) -> anyhow::Result<(TrackFile, SegmentId)> {
    let mut track = track.clone();
    let index = segment_index(&track, segment)?;
    let old = &track.segments[index];
    let shape = Shape::new(old);
    // A curve on the inner side is tighter and shorter.
    let shortening = |curvature: f64| 1.0 - curvature * spacing;
    let mut layout = Vec::new();
    let (mut old_places, mut new_places) = (vec![0.0], vec![0.0]);
    let (mut old_distance, mut new_distance) = (0.0, 0.0);
    for element in &old.layout {
        let (start, end) = element.curvatures();
        let tightest = shortening(start).min(shortening(end));
        ensure!(
            spacing.is_finite() && spacing != 0.0 && tightest > 0.2,
            "spacing: expected a number other than 0, and curves wide enough for it"
        );
        let (new_start, new_end) = (start / shortening(start), end / shortening(end));
        let length = element.length();
        // The same change of direction, or else the error would grow along the track.
        let turn = (start + end) / 2.0 * length;
        let new_length = if start * end >= 0.0 && start + end != 0.0 {
            2.0 * turn / (new_start + new_end)
        } else {
            length * (shortening(start) + shortening(end)) / 2.0
        };
        let radius = |curvature: f64| (curvature != 0.0).then(|| curvature.recip());
        layout.push(match *element {
            LayoutElement::Straight { .. } => *element,
            LayoutElement::Arc { .. } => LayoutElement::Arc {
                length: new_length,
                radius: new_start.recip(),
            },
            LayoutElement::Clothoid { .. } => LayoutElement::Clothoid {
                length: new_length,
                start_radius: radius(new_start),
                end_radius: radius(new_end),
            },
        });
        old_distance += length;
        new_distance += new_length;
        old_places.push(old_distance);
        new_places.push(new_distance);
    }
    let place = |distance: f64| moved_distance(&old_places, &new_places, distance);
    let id = new_segment_id(&track);
    let start = shape.alignment.start;
    let new = rounded_segment(
        id,
        Pose {
            position: start.position + start.right() * spacing,
            ..start
        },
        old.start.height,
        layout,
        moved_profile(&shape.profile, new_distance, place).elements(),
        moved_cant(&shape.cant, new_distance, place),
    );

    let length = new.length();
    let copied = |start: f64, end: f64| (place(start).min(length), place(end).min(length));
    let limits: Vec<SpeedLimit> = track
        .speed_limits
        .iter()
        .filter(|limit| limit.segment == segment)
        .map(|limit| {
            let (start_distance, end_distance) = copied(limit.start_distance, limit.end_distance);
            SpeedLimit {
                segment: id,
                start_distance,
                end_distance,
                ..*limit
            }
        })
        .collect();
    let structures: Vec<StructureSection> = track
        .structures
        .iter()
        .filter(|structure| structure.segment == segment)
        .map(|structure| {
            let (start_distance, end_distance) =
                copied(structure.start_distance, structure.end_distance);
            StructureSection {
                segment: id,
                start_distance,
                end_distance,
                kind: structure.kind,
            }
        })
        .collect();
    track.speed_limits.extend(limits);
    track.structures.extend(structures);
    track.segments.push(new);
    add_node(&mut track, NodeKind::TrackEnd(SegmentEnd::Start(id)));
    add_node(&mut track, NodeKind::TrackEnd(SegmentEnd::End(id)));
    check(&track)?;
    Ok((track, id))
}

/// Adds a switch and the first metres of the track that leaves by it, which stops after `length`.
/// `is_forward` is the direction of the trains that can choose, along the segment, and `side` is
/// seen by them. See [`TURNOUTS`]. The segment is cut. Returns the new track.
pub fn insert_switch(
    track: &TrackFile,
    segment: SegmentId,
    distance: f64,
    is_forward: bool,
    side: Side,
    turnout: Turnout,
    length: f64,
) -> anyhow::Result<(TrackFile, SegmentId)> {
    ensure!(
        turnout.radius >= SMALLEST_RADIUS && turnout.tangent > 0.0,
        "turnout: expected a radius of at least {SMALLEST_RADIUS} m and a tangent above 0"
    );
    ensure!(
        length.is_finite() && length >= SHORTEST_SEGMENT,
        "length: expected at least {SHORTEST_SEGMENT} m"
    );
    let shape = Shape::new(&track.segments[segment_index(track, segment)?]);
    ensure_inside(&shape.curve, distance, SHORTEST_SEGMENT)?;
    let (mut track, second) = cut_segment(track, segment, distance)?;
    let distance = track.segments[segment_index(&track, segment)?].length();

    let sign = if is_forward { 1.0 } else { -1.0 };
    let host_pose = shape.curve.pose_at(distance);
    let level = shape.profile.at(distance);
    let cant = sign * cant_at(&shape.cant, distance);
    let turn = match side {
        Side::Left => -1.0,
        Side::Right => 1.0,
    };
    let curvature = sign * shape.curve.curvature_at(distance) + turn / turnout.radius;
    let arc = turnout.arc_length().min(length);
    let mut layout = vec![if curvature.abs() < 1e-9 {
        LayoutElement::Straight { length: arc }
    } else {
        LayoutElement::Arc {
            length: arc,
            radius: curvature.recip(),
        }
    }];
    if length - arc > SHORTEST_SECTION {
        layout.push(LayoutElement::Straight {
            length: length - arc,
        });
    }
    let layout_length: f64 = layout.iter().map(LayoutElement::length).sum();
    let ramp = (cant.abs() / SWITCH_CANT_RAMP).min(layout_length);
    let cant_points = if cant == 0.0 {
        Vec::new()
    } else {
        vec![
            CantPoint {
                distance: 0.0,
                millimetres: cant,
            },
            CantPoint {
                distance: ramp,
                millimetres: 0.0,
            },
        ]
    };
    let id = new_segment_id(&track);
    let branch = rounded_segment(
        id,
        if is_forward {
            host_pose
        } else {
            host_pose.reversed()
        },
        level.height,
        layout,
        vec![ProfileElement::Gradient {
            length: layout_length,
            per_mille: 1000.0 * sign * level.gradient,
        }],
        cant_points,
    );
    track.speed_limits.push(SpeedLimit {
        segment: id,
        start_distance: 0.0,
        end_distance: branch.length(),
        kilometres_per_hour: turnout.speed,
    });
    track.segments.push(branch);

    let (before, after) = (SegmentEnd::End(segment), SegmentEnd::Start(second));
    let (stem, through) = if is_forward {
        (before, after)
    } else {
        (after, before)
    };
    for node in &mut track.nodes {
        if node.kind.segment_ends().contains(&before) {
            node.kind = NodeKind::Switch {
                stem,
                through,
                diverging: SegmentEnd::Start(id),
            };
        }
    }
    add_node(&mut track, NodeKind::TrackEnd(SegmentEnd::End(id)));
    check(&track)?;
    Ok((track, id))
}

/// Sets the gradient between two distances, in per mille, positive uphill towards the end of the
/// segment. The height half-way stays the same, and the slopes around make up for the difference.
pub fn set_gradient(
    track: &TrackFile,
    segment: SegmentId,
    start_distance: f64,
    end_distance: f64,
    per_mille: f64,
) -> anyhow::Result<TrackFile> {
    ensure!(
        per_mille.abs() <= MAXIMUM_GRADIENT,
        "per_mille: expected a number from -{MAXIMUM_GRADIENT} to {MAXIMUM_GRADIENT}"
    );
    let mut track = track.clone();
    let index = segment_index(&track, segment)?;
    let mut shape = Shape::new(&track.segments[index]);
    let length = shape.curve.length;
    ensure_inside(&shape.curve, start_distance, GRADIENT_MARGIN)?;
    ensure_inside(&shape.curve, end_distance, GRADIENT_MARGIN)?;
    ensure!(
        end_distance - start_distance >= 1.0,
        "end_distance: expected at least 1 m after start_distance"
    );

    let old = &shape.profile;
    let (first, last) = (old.at(0.0), old.at(length));
    let middle = old.at((start_distance + end_distance) / 2.0).height;
    let half_rise = per_mille / 1000.0 * (end_distance - start_distance) / 2.0;
    let point = |distance: f64, height: f64| ProfilePoint {
        distance,
        height,
        rounding: 0.0,
    };
    let count = old.points.len();
    let is_inner = |index: usize| index > 0 && index + 1 < count;
    let mut points = vec![old.points[0]];
    let before = |(index, old_point): (usize, &ProfilePoint)| {
        (is_inner(index) && old_point.distance < start_distance - 1.0).then_some(*old_point)
    };
    points.extend(old.points.iter().enumerate().filter_map(before));
    if points.len() == 1 {
        // Carries the gradient of the previous segment.
        let distance = (start_distance / 2.0).min(LONGEST_END_SLOPE);
        points.push(point(distance, first.height + first.gradient * distance));
    }
    points.push(point(start_distance, middle - half_rise));
    points.push(point(end_distance, middle + half_rise));
    let kept = points.len();
    let after = |(index, old_point): (usize, &ProfilePoint)| {
        (is_inner(index) && old_point.distance > end_distance + 1.0).then_some(*old_point)
    };
    points.extend(old.points.iter().enumerate().filter_map(after));
    if points.len() == kept {
        let slope = ((length - end_distance) / 2.0).min(LONGEST_END_SLOPE);
        points.push(point(length - slope, last.height - last.gradient * slope));
    }
    points.push(old.points[count - 1]);

    let mut profile = Profile { points };
    let steepest = profile
        .points
        .windows(2)
        .map(|pair| {
            1000.0 * (pair[1].height - pair[0].height).abs() / (pair[1].distance - pair[0].distance)
        })
        .fold(0.0, f64::max);
    ensure!(
        steepest <= MAXIMUM_GRADIENT,
        "the slopes around would reach {steepest:.0} per mille: choose a shorter part or a smaller gradient"
    );
    profile.round(speed_on(&track, segment));
    shape.profile = profile;
    track.segments[index] = shape.whole(segment);
    check(&track)?;
    Ok(track)
}
