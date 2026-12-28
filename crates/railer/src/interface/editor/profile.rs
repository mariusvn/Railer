//! The segments that follow each other through the switches, laid flat for the profile.

use std::collections::BTreeMap;

use railer_sim::format::track::{
    LayoutElement, NodeKind, Segment, SegmentEnd, SegmentId, TrackFile,
};

use super::EditorRun;
use super::comparison::official_gradient;
use super::names::find_segment;
use crate::editor::overlay::{LineSample, Overlay, SegmentLine};

const SAME_GRADIENT: f64 = 1e-6;
/// The core keeps the gradient at both ends of a segment over this length, in metres.
const FIXED_LENGTH: f64 = 20.0;
const SHORTEST_GRADIENT: f64 = 1.0;
/// Between the kilometre points that the line knows by heart, in metres.
pub const MARK_STEP: f64 = 100.0;

/// Where two gradients meet, before the rounding between them.
#[derive(Clone, Copy, Debug)]
pub struct ProfilePoint {
    /// Along the segment.
    pub distance: f64,
    pub height: f64,
    /// Length of the rounding.
    pub rounding: f64,
}

/// A constant gradient between two points.
#[derive(Clone, Copy, Debug)]
pub struct GradientCell {
    /// Number in the profile of the segment.
    pub element: usize,
    pub start: ProfilePoint,
    pub end: ProfilePoint,
    pub per_mille: f64,
}

pub fn gradient_cells(segment: &Segment) -> Vec<GradientCell> {
    let point = |distance: f64, height: f64, rounding: f64| ProfilePoint {
        distance,
        height,
        rounding,
    };
    let is_rounding = |index: usize| {
        let (start, end) = segment.profile[index].gradients_per_mille();
        start != end
    };
    let (mut distance, mut height) = (0.0, segment.start.height);
    let mut last_gradient: Option<f64> = None;
    // With the number of the gradient that starts there.
    let mut points = vec![(point(distance, height, 0.0), 0)];
    for (index, element) in segment.profile.iter().enumerate() {
        let length = element.length();
        let (start, end) = element.gradients_per_mille();
        if start != end {
            let middle_height = height + start / 1000.0 * length / 2.0;
            points.push((point(distance + length / 2.0, middle_height, length), index));
        } else if last_gradient.is_some_and(|last| (last - start).abs() > SAME_GRADIENT) {
            points.push((point(distance, height, 0.0), index));
        } else if let Some((_, first)) = points.last_mut()
            && is_rounding(*first)
        {
            *first = index;
        }
        distance += length;
        height += (start + end) / 2000.0 * length;
        last_gradient = Some(end);
    }
    points.push((point(distance, height, 0.0), segment.profile.len()));
    points
        .windows(2)
        .map(|pair| {
            let ((start, element), (end, _)) = (pair[0], pair[1]);
            GradientCell {
                element,
                start,
                end,
                per_mille: 1000.0 * (end.height - start.height) / (end.distance - start.distance),
            }
        })
        .collect()
}

fn profile_height(segment: &Segment, distance: f64) -> f64 {
    let mut left = distance;
    let mut height = segment.start.height;
    for element in &segment.profile {
        let length = element.length();
        let (start, end) = element.gradients_per_mille();
        let travelled = left.min(length);
        let reached = start + (end - start) * travelled / length;
        height += (start + reached) / 2000.0 * travelled;
        left -= travelled;
        if left <= 0.0 {
            break;
        }
    }
    height
}

/// The gradient that brings one end of a stretch to a height: the core keeps the height half-way.
pub fn gradient_towards(
    segment: &Segment,
    (start, end): (f64, f64),
    moved_end: f64,
    height: f64,
) -> f64 {
    let middle = f64::midpoint(start, end);
    1000.0 * (height - profile_height(segment, middle)) / (moved_end - middle)
}

/// The stretch whose gradient moves a point of the profile, between two others: that before it, or
/// that after it when the start of the segment is too close.
pub fn stretch_moving(
    segment: &Segment,
    (before, distance, after): (f64, f64, f64),
) -> Option<(f64, f64)> {
    let last_free = segment.length() - FIXED_LENGTH;
    let is_free = |start: f64, end: f64| {
        start >= FIXED_LENGTH && end <= last_free && end - start >= SHORTEST_GRADIENT
    };
    [(before, distance), (distance, after)]
        .into_iter()
        .find(|&(start, end)| is_free(start, end))
}

struct Piece {
    segment: SegmentId,
    /// The line goes from its end to its start.
    is_reversed: bool,
    /// Metres from the start of the line.
    start: f64,
    length: f64,
}

/// A gradient, where the line has it.
pub struct LineCell {
    pub segment: SegmentId,
    pub cell: GradientCell,
    /// Along the line.
    pub start: f64,
    pub end: f64,
    /// Positive uphill along the line.
    pub per_mille: f64,
    pub is_official: bool,
}

/// An element of the layout, where the line has it.
pub struct LineElement {
    pub segment: SegmentId,
    pub index: usize,
    pub start: f64,
    pub end: f64,
    /// Along the line, positive to the right.
    pub curvatures: (f64, f64),
    pub is_arc: bool,
}

pub struct ProfileLine {
    pieces: Vec<Piece>,
    pub length: f64,
    pub cells: Vec<LineCell>,
    pub elements: Vec<LineElement>,
    /// Metres along the line and kilometre points.
    places: Vec<(f64, f64)>,
    /// Metres along the line of the kilometre points, by their number of `MARK_STEP`.
    pub marks: BTreeMap<i64, f64>,
    pub has_kilometre_points: bool,
}

impl ProfileLine {
    /// The line that goes through a segment, by the through branch of each switch.
    pub fn new(run: &EditorRun<'_>, root: SegmentId) -> Option<Self> {
        let overlay = run.overlay;
        let track = &run.editor.content().track;
        overlay.line(root)?;
        let mut chain = vec![(root, false)];
        follow(track, SegmentEnd::Start(root), &mut chain);
        // From there, the start of the line comes first.
        chain.reverse();
        for (_, is_reversed) in &mut chain {
            *is_reversed = !*is_reversed;
        }
        if let Some((_, is_reversed)) = chain.last_mut() {
            *is_reversed = false;
        }
        follow(track, SegmentEnd::End(root), &mut chain);

        let lines: Vec<(&SegmentLine, bool)> = chain
            .iter()
            .filter_map(|&(id, is_reversed)| Some((overlay.line(id)?, is_reversed)))
            .collect();
        let has_kilometre_points = lines.iter().all(|(line, _)| line.has_kilometre_points);
        let end_places = |&(line, is_reversed): &(&SegmentLine, bool)| {
            let (start, end) = (line.at(0.0).place, line.at(line.length()).place);
            if is_reversed {
                (end, start)
            } else {
                (start, end)
            }
        };
        let is_downwards =
            has_kilometre_points && end_places(lines.first()?).0 > end_places(lines.last()?).1;
        let ordered: Vec<(&SegmentLine, bool)> = if is_downwards {
            let reversed = lines.into_iter().rev();
            reversed
                .map(|(line, is_reversed)| (line, !is_reversed))
                .collect()
        } else {
            lines
        };

        let mut line = Self {
            pieces: Vec::new(),
            length: 0.0,
            cells: Vec::new(),
            elements: Vec::new(),
            places: Vec::new(),
            marks: BTreeMap::new(),
            has_kilometre_points,
        };
        for (segment_line, is_reversed) in ordered {
            line.add(run, segment_line, is_reversed);
        }
        for pair in line.places.windows(2) {
            let (first, last) = (pair[0].1, pair[1].1);
            for mark in (first / MARK_STEP).ceil() as i64..(last / MARK_STEP).ceil() as i64 {
                let along = along_between(pair[0], pair[1], mark as f64 * MARK_STEP);
                line.marks.entry(mark).or_insert(along);
            }
        }
        Some(line)
    }

    fn add(&mut self, run: &EditorRun<'_>, line: &SegmentLine, is_reversed: bool) {
        let Some(segment) = find_segment(run.editor, line.id) else {
            return;
        };
        let piece = Piece {
            segment: line.id,
            is_reversed,
            start: self.length,
            length: line.length(),
        };
        let range = |start: f64, end: f64| {
            let (first, last) = (piece.along(start), piece.along(end));
            (first.min(last), first.max(last))
        };
        let sign = if is_reversed { -1.0 } else { 1.0 };
        let mut cells: Vec<LineCell> = gradient_cells(segment)
            .into_iter()
            .map(|cell| {
                let (start, end) = range(cell.start.distance, cell.end.distance);
                let middle = line.at(f64::midpoint(cell.start.distance, cell.end.distance));
                LineCell {
                    segment: line.id,
                    cell,
                    start,
                    end,
                    per_mille: sign * cell.per_mille,
                    is_official: official_gradient(run, &middle).is_some(),
                }
            })
            .collect();
        let mut distance = 0.0;
        let mut elements: Vec<LineElement> = Vec::with_capacity(segment.layout.len());
        for (index, element) in segment.layout.iter().enumerate() {
            let (start, end) = range(distance, distance + element.length());
            distance += element.length();
            let (first, last) = element.curvatures();
            elements.push(LineElement {
                segment: line.id,
                index,
                start,
                end,
                curvatures: if is_reversed {
                    (-last, -first)
                } else {
                    (first, last)
                },
                is_arc: matches!(element, LayoutElement::Arc { .. }),
            });
        }
        let mut places: Vec<(f64, f64)> = line
            .samples
            .iter()
            .map(|sample| {
                let along = piece.along(sample.distance);
                let place = if self.has_kilometre_points {
                    sample.place
                } else {
                    along
                };
                (along, place)
            })
            .collect();
        if is_reversed {
            cells.reverse();
            elements.reverse();
            places.reverse();
        }
        self.cells.extend(cells);
        self.elements.extend(elements);
        self.places.extend(places);
        self.length += piece.length;
        self.pieces.push(piece);
    }

    pub fn contains(&self, segment: SegmentId) -> bool {
        self.pieces.iter().any(|piece| piece.segment == segment)
    }

    /// The segment there, and the distance along it.
    pub fn track_place(&self, along: f64) -> Option<(SegmentId, f64)> {
        let along = along.clamp(0.0, self.length);
        let index = self
            .pieces
            .partition_point(|piece| piece.start + piece.length < along);
        let piece = self.pieces.get(index)?;
        Some((piece.segment, piece.distance(along)))
    }

    pub fn sample(&self, overlay: &Overlay, along: f64) -> Option<LineSample> {
        let (segment, distance) = self.track_place(along)?;
        Some(overlay.line(segment)?.at(distance))
    }

    /// Along the line, from a place of one of its segments.
    pub fn along(&self, segment: SegmentId, distance: f64) -> Option<f64> {
        let piece = self.pieces.iter().find(|piece| piece.segment == segment)?;
        Some(piece.along(distance))
    }

    pub fn along_at_end(&self, end: SegmentEnd) -> Option<f64> {
        let (SegmentEnd::Start(segment) | SegmentEnd::End(segment)) = end;
        let piece = self.pieces.iter().find(|piece| piece.segment == segment)?;
        Some(piece.along(match end {
            SegmentEnd::Start(_) => 0.0,
            SegmentEnd::End(_) => piece.length,
        }))
    }

    /// The same for a stretch, in the direction of the line.
    pub fn range(&self, segment: SegmentId, (start, end): (f64, f64)) -> Option<(f64, f64)> {
        let (first, last) = (self.along(segment, start)?, self.along(segment, end)?);
        Some((first.min(last), first.max(last)))
    }

    /// The stretches of segments that make a stretch of the line.
    pub fn stretches(&self, start: f64, end: f64) -> Vec<(SegmentId, f64, f64)> {
        self.pieces
            .iter()
            .filter_map(|piece| {
                let first = start.max(piece.start);
                let last = end.min(piece.start + piece.length);
                let (from, to) = (piece.distance(first), piece.distance(last));
                (last - first > SHORTEST_GRADIENT)
                    .then(|| (piece.segment, from.min(to), from.max(to)))
            })
            .collect()
    }

    pub fn segments(&self) -> impl Iterator<Item = SegmentId> {
        self.pieces.iter().map(|piece| piece.segment)
    }

    /// Kilometre point there, in metres.
    pub fn place(&self, along: f64) -> f64 {
        let next = self
            .places
            .partition_point(|(other, _)| *other < along)
            .clamp(1, self.places.len() - 1);
        let ((start, first), (end, last)) = (self.places[next - 1], self.places[next]);
        if end > start {
            first + (last - first) * (along - start) / (end - start)
        } else {
            first
        }
    }

    pub fn along_at_place(&self, place: f64) -> Option<f64> {
        self.places.windows(2).find_map(|pair| {
            let is_inside = pair[0].1 <= place && place < pair[1].1;
            is_inside.then(|| along_between(pair[0], pair[1], place))
        })
    }
}

fn along_between((start, first): (f64, f64), (end, last): (f64, f64), place: f64) -> f64 {
    start + (end - start) * (place - first) / (last - first)
}

impl Piece {
    fn along(&self, distance: f64) -> f64 {
        if self.is_reversed {
            self.start + self.length - distance
        } else {
            self.start + distance
        }
    }

    fn distance(&self, along: f64) -> f64 {
        let distance = if self.is_reversed {
            self.start + self.length - along
        } else {
            along - self.start
        };
        distance.clamp(0.0, self.length)
    }
}

/// Adds the segments met by a train that leaves by this end, and whether it goes through them from
/// their end to their start.
fn follow(track: &TrackFile, mut leaving: SegmentEnd, chain: &mut Vec<(SegmentId, bool)>) {
    while let Some(entered) = entered_from(track, leaving) {
        let (segment, is_reversed, next) = match entered {
            SegmentEnd::Start(segment) => (segment, false, SegmentEnd::End(segment)),
            SegmentEnd::End(segment) => (segment, true, SegmentEnd::Start(segment)),
        };
        // A loop comes back.
        if chain.iter().any(|(known, _)| *known == segment) {
            return;
        }
        chain.push((segment, is_reversed));
        leaving = next;
    }
}

fn entered_from(track: &TrackFile, leaving: SegmentEnd) -> Option<SegmentEnd> {
    let node = track
        .nodes
        .iter()
        .find(|node| node.kind.segment_ends().contains(&leaving))?;
    match node.kind {
        NodeKind::TrackEnd(_) => None,
        NodeKind::Joint(first, second) => Some(if first == leaving { second } else { first }),
        NodeKind::Switch { stem, through, .. } => {
            Some(if stem == leaving { through } else { stem })
        }
    }
}
