//! What is probably wrong in a route. Computed on another thread after each change.

use std::sync::mpsc;
use std::thread;

use glam::{DVec2, DVec3};
use railer_sim::format::scenery::ObjectHeight;
use railer_sim::format::track::{NodeKind, SegmentEnd, SegmentId, StructureKind};
use railer_sim::track::TrackPose;
use serde::Serialize;

use super::commands::EditCommand;
use super::document::RouteContent;
use super::elements::ElementId;
use super::layers::Layers;
use super::survey::{Survey, distance_to_outline, nearest_on_line, plan, world};

/// What `railer_sim::track::Track` accepts between two connected segments.
const JOINT_POSITION_TOLERANCE: f64 = 0.001;
const JOINT_ANGLE_TOLERANCE: f64 = 0.0001;
/// Free ends closer than this, and in line, were probably meant to be connected.
const LARGEST_GAP: f64 = 5.0;
const LARGEST_GAP_ANGLE: f64 = 0.1;

const GROUND_STEP: f64 = 2.0;
/// The bare ground of a survey is that of the platform: the rails are always close to it.
const LARGEST_GROUND_DISTANCE: f64 = 1.5;
/// Deeper than this, the track is more likely in a tunnel than at a wrong height.
const LEAST_TUNNEL_DEPTH: f64 = 5.0;
const SHORTEST_GROUND_PROBLEM: f64 = 4.0;

const DEVIATION_STEP: f64 = 10.0;
const LARGEST_DEVIATION: f64 = 1.5;
/// Beyond, the nearest track of the source is another one.
const LARGEST_SOURCE_OFFSET: f64 = 10.0;

const GRADIENT_STEP: f64 = 50.0;
const SHORTEST_MISSING_GRADIENT: f64 = 200.0;
/// From the line, in metres: tracks further away are not the ones the gradients are about.
const LARGEST_LINE_OFFSET: f64 = 12.0;

/// Cant that balances the centrifugal force, in mm for km/h and metres.
const EQUILIBRIUM_FACTOR: f64 = 11.8;
const LARGEST_CANT_DEFICIENCY: f64 = 150.0;
/// Room for rounded values.
const CANT_TOLERANCE: f64 = 2.0;
const SPEED_STEP: f64 = 10.0;

const OBSTACLE_STEP: f64 = 2.0;
/// From the middle of the track to the side of the widest trains, with some margin.
const HALF_GAUGE: f64 = 1.7;
/// Above the rails, nothing touches a train.
const CLEARANCE_HEIGHT: f64 = 4.5;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// A train cannot pass.
    Error,
    Warning,
}

#[derive(Clone, Debug, Serialize)]
pub struct Problem {
    pub severity: Severity,
    pub text: String,
    /// World axes.
    pub position: DVec3,
    /// In metres, where a line gives one.
    pub kilometre_point: Option<f64>,
    pub element: ElementId,
    pub fix: Option<ProposedFix>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ProposedFix {
    pub title: String,
    pub command: EditCommand,
}

/// Keeps the list of problems up to date, on another thread.
#[derive(Default)]
pub struct ProblemFinder {
    problems: Vec<Problem>,
    /// Of the content and of the layers of `problems`.
    found_key: Option<ProblemKey>,
    search: Option<Search>,
}

/// Revisions of the document and of the layers.
pub type ProblemKey = (u64, u64);

struct Search {
    key: ProblemKey,
    receiver: mpsc::Receiver<Vec<Problem>>,
}

impl ProblemFinder {
    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }

    /// Runs one search at a time: during a drag, only some of the changes are looked at.
    pub fn update(&mut self, key: ProblemKey, content: &RouteContent, layers: &Layers) {
        if let Some(search) = &self.search {
            match search.receiver.try_recv() {
                Ok(problems) => {
                    self.problems = problems;
                    self.found_key = Some(search.key);
                }
                Err(mpsc::TryRecvError::Empty) => return,
                // It panicked, and would again.
                Err(mpsc::TryRecvError::Disconnected) => self.found_key = Some(search.key),
            }
            self.search = None;
        }
        if self.found_key != Some(key) {
            let (sender, receiver) = mpsc::channel();
            let (content, layers) = (content.clone(), layers.clone());
            thread::spawn(move || sender.send(find_problems(&content, &layers)));
            self.search = Some(Search { key, receiver });
        }
    }

    /// Waits until the list is about this very content.
    pub fn finish(&mut self, key: ProblemKey, content: &RouteContent, layers: &Layers) {
        self.update(key, content, layers);
        while let Some(search) = &self.search {
            match search.receiver.recv() {
                Ok(problems) => self.problems = problems,
                Err(error) => log::error!("the search for problems stopped: {error}"),
            }
            self.found_key = Some(search.key);
            self.search = None;
            self.update(key, content, layers);
        }
    }
}

pub fn find_problems(content: &RouteContent, layers: &Layers) -> Vec<Problem> {
    let survey = match Survey::new(&content.track) {
        Ok(survey) => survey,
        Err(error) => {
            log::error!("the track cannot be measured: {error:#}");
            return Vec::new();
        }
    };
    let mut finder = Finder {
        content,
        layers,
        survey: &survey,
        problems: Vec::new(),
    };
    finder.check_nodes();
    for segment in &content.track.segments {
        let length = segment.length();
        finder.check_ground(segment.id, length);
        finder.check_deviation(segment.id, length);
        finder.check_curves(segment.id);
        finder.check_obstacles(segment.id, length);
    }
    finder.check_gradients();
    let mut problems = finder.problems;
    problems.sort_by(|first, second| {
        let place = |problem: &Problem| problem.kilometre_point.unwrap_or(f64::INFINITY);
        first
            .severity
            .cmp(&second.severity)
            .then(place(first).total_cmp(&place(second)))
    });
    problems
}

struct Finder<'a> {
    content: &'a RouteContent,
    layers: &'a Layers,
    survey: &'a Survey,
    problems: Vec<Problem>,
}

/// Consecutive samples where a value is over its limit.
struct Stretch {
    start: f64,
    end: f64,
    /// Where the value is the furthest from 0.
    worst_distance: f64,
    worst_value: f64,
}

/// `values` gives nothing where all is well.
fn stretches(values: impl Iterator<Item = (f64, Option<f64>)>) -> Vec<Stretch> {
    let mut stretches: Vec<Stretch> = Vec::new();
    let mut is_open = false;
    for (distance, value) in values {
        let Some(value) = value else {
            is_open = false;
            continue;
        };
        match stretches.last_mut() {
            Some(last) if is_open && last.worst_value.signum() == value.signum() => {
                last.end = distance;
                if value.abs() > last.worst_value.abs() {
                    (last.worst_distance, last.worst_value) = (distance, value);
                }
            }
            _ => stretches.push(Stretch {
                start: distance,
                end: distance,
                worst_distance: distance,
                worst_value: value,
            }),
        }
        is_open = true;
    }
    stretches
}

impl Finder<'_> {
    fn add(
        &mut self,
        severity: Severity,
        position: DVec3,
        element: ElementId,
        text: String,
        fix: Option<ProposedFix>,
    ) {
        let kilometre_place = self.layers.kilometre_place(plan(position));
        self.problems.push(Problem {
            severity,
            text,
            position,
            kilometre_point: kilometre_place.map(|place| place.kilometre_point),
            element,
            fix,
        });
    }

    fn check_nodes(&mut self) {
        let mut free_ends = Vec::new();
        for node in &self.content.track.nodes {
            let pairs = match node.kind {
                NodeKind::TrackEnd(end) => {
                    free_ends.push(end);
                    continue;
                }
                NodeKind::Joint(first, second) => vec![(first, second)],
                NodeKind::Switch {
                    stem,
                    through,
                    diverging,
                } => vec![(stem, through), (stem, diverging)],
            };
            for (first, second) in pairs {
                let Some((pose, gap, angle)) = self.gap_between(first, second) else {
                    continue;
                };
                let text = if gap > JOINT_POSITION_TOLERANCE {
                    format!("Gap of {gap:.3} m between two connected tracks")
                } else if angle > JOINT_ANGLE_TOLERANCE {
                    format!(
                        "Two connected tracks meet at an angle of {:.3}°",
                        angle.to_degrees()
                    )
                } else {
                    continue;
                };
                self.add(
                    Severity::Error,
                    pose.position,
                    ElementId::Node(node.id),
                    text,
                    None,
                );
            }
        }
        for (index, &first) in free_ends.iter().enumerate() {
            for &second in &free_ends[..index] {
                let Some((pose, gap, angle)) = self.gap_between(first, second) else {
                    continue;
                };
                if gap > LARGEST_GAP || angle > LARGEST_GAP_ANGLE {
                    continue;
                }
                let (first, second) = (segment_of(first), segment_of(second));
                let can_be_joined = gap <= JOINT_POSITION_TOLERANCE
                    && angle <= JOINT_ANGLE_TOLERANCE
                    && first != second;
                self.add(
                    Severity::Error,
                    pose.position,
                    ElementId::Segment(first),
                    format!(
                        "Gap of {gap:.1} m between the ends of segments {} and {}",
                        first.0, second.0
                    ),
                    can_be_joined.then(|| ProposedFix {
                        title: "Join the segments".to_owned(),
                        command: EditCommand::JoinSegments { first, second },
                    }),
                );
            }
        }
    }

    /// Pose of the first end, distance and angle in radians between both.
    fn gap_between(&self, first: SegmentEnd, second: SegmentEnd) -> Option<(TrackPose, f64, f64)> {
        let leaving = self.survey.end_pose(first)?;
        let entering = self.survey.end_pose(second)?.reversed();
        Some((
            leaving,
            leaving.position.distance(entering.position),
            leaving.orientation.angle_between(entering.orientation),
        ))
    }

    fn check_ground(&mut self, segment: SegmentId, length: f64) {
        let survey = self.survey;
        let values = survey
            .samples(segment, 0.0, length, GROUND_STEP)
            .map(|sample| {
                let height = || {
                    if survey.structure_at(segment, sample.distance).is_some() {
                        return None;
                    }
                    let ground = self.layers.ground_height(plan(sample.pose.position))?;
                    let height = sample.pose.position.y - ground;
                    (height.abs() > LARGEST_GROUND_DISTANCE).then_some(height)
                };
                (sample.distance, height())
            });
        for stretch in stretches(values) {
            let stretch_length = stretch.end - stretch.start;
            if stretch_length < SHORTEST_GROUND_PROBLEM {
                continue;
            }
            let height = stretch.worst_value;
            let (question, kind) = if height > 0.0 {
                (" Bridge missing?", Some(StructureKind::Bridge))
            } else if height < -LEAST_TUNNEL_DEPTH {
                (" Tunnel missing?", Some(StructureKind::Tunnel))
            } else {
                (" Wrong height?", None)
            };
            let side = if height > 0.0 { "above" } else { "below" };
            let text = format!(
                "Rail {:.1} m {side} the ground for {stretch_length:.0} m.{question}",
                height.abs()
            );
            let fix = kind.map(|kind| ProposedFix {
                title: match kind {
                    StructureKind::Bridge => "Make it a bridge".to_owned(),
                    StructureKind::Tunnel => "Make it a tunnel".to_owned(),
                },
                command: EditCommand::SetStructure {
                    segment,
                    start_distance: (stretch.start - GROUND_STEP).max(0.0),
                    end_distance: (stretch.end + GROUND_STEP).min(length),
                    kind: Some(kind),
                },
            });
            self.add_on_segment(
                segment,
                stretch.worst_distance,
                Severity::Warning,
                text,
                fix,
            );
        }
    }

    fn add_on_segment(
        &mut self,
        segment: SegmentId,
        distance: f64,
        severity: Severity,
        text: String,
        fix: Option<ProposedFix>,
    ) {
        if let Some(pose) = self.survey.pose(segment, distance) {
            let element = ElementId::Segment(segment);
            self.add(severity, pose.position, element, text, fix);
        }
    }

    fn check_deviation(&mut self, segment: SegmentId, length: f64) {
        let Some((_, source)) = self.layers.track_source() else {
            return;
        };
        let Some(area) = self.layers.area else {
            return;
        };
        // From the middle of the track to the nearest one of the source, and that place.
        let deviation_at = |position: DVec2| {
            let is_covered = (area.west..=area.east).contains(&position.x)
                && (area.south..=area.north).contains(&position.y);
            if !is_covered {
                return None;
            }
            source
                .tracks
                .iter()
                .filter_map(|track| {
                    let (offset, along) = nearest_on_line(&track.shape, position)?;
                    Some((offset, along, &track.shape))
                })
                .min_by(|first, second| first.0.total_cmp(&second.0))
        };
        let values = self
            .survey
            .samples(segment, 0.0, length, DEVIATION_STEP)
            .map(|sample| {
                let deviation = deviation_at(plan(sample.pose.position))
                    .map(|(offset, ..)| offset)
                    .filter(|offset| (LARGEST_DEVIATION..=LARGEST_SOURCE_OFFSET).contains(offset));
                (sample.distance, deviation)
            });
        for stretch in stretches(values) {
            let Some(pose) = self.survey.pose(segment, stretch.worst_distance) else {
                continue;
            };
            let is_inside = stretch.worst_distance > DEVIATION_STEP
                && stretch.worst_distance < length - DEVIATION_STEP;
            let fix = deviation_at(plan(pose.position))
                .filter(|_| is_inside)
                .and_then(|(_, along, shape)| {
                    Some(ProposedFix {
                        title: "Move it onto the source".to_owned(),
                        command: EditCommand::MoveTrackPoint {
                            segment,
                            distance: stretch.worst_distance,
                            position: point_along(shape, along)?.to_array(),
                        },
                    })
                });
            let text = format!(
                "Segment {} is {:.1} m from its source",
                segment.0, stretch.worst_value
            );
            self.add_on_segment(
                segment,
                stretch.worst_distance,
                Severity::Warning,
                text,
                fix,
            );
        }
    }

    fn check_curves(&mut self, id: SegmentId) {
        let content = self.content;
        let Some(segment) = content.track.segments.iter().find(|known| known.id == id) else {
            return;
        };
        let Some(geometry) = self.survey.track.segment(id) else {
            return;
        };
        let mut start = 0.0;
        for (index, element) in segment.layout.iter().enumerate() {
            let end = start + element.length();
            let middle = f64::midpoint(start, end);
            let (start_curvature, end_curvature) = element.curvatures();
            let speed = self.survey.speed_limit_at(id, middle);
            let start_distance = std::mem::replace(&mut start, end);
            // Clothoids lead to an arc, which is checked.
            let Some(speed) =
                speed.filter(|_| start_curvature == end_curvature && start_curvature != 0.0)
            else {
                continue;
            };
            // Both are positive when the curve turns right.
            let cant = geometry.cant_at(middle) * 1000.0 * start_curvature.signum();
            let equilibrium =
                |speed: f64| EQUILIBRIUM_FACTOR * speed.powi(2) * start_curvature.abs();
            let deficiency = equilibrium(speed) - cant;
            if deficiency <= LARGEST_CANT_DEFICIENCY + CANT_TOLERANCE {
                continue;
            }
            let possible_speed = ((LARGEST_CANT_DEFICIENCY + cant)
                / (EQUILIBRIUM_FACTOR * start_curvature.abs()))
            .max(0.0)
            .sqrt();
            let safe_speed = (possible_speed / SPEED_STEP).floor() * SPEED_STEP;
            let text = format!(
                "Curve of {:.0} m too tight for {speed:.0} km/h: {deficiency:.0} mm of cant deficiency, the most is {LARGEST_CANT_DEFICIENCY:.0}",
                start_curvature.recip().abs()
            );
            let fix = (safe_speed > 0.0).then(|| ProposedFix {
                title: format!("Limit it to {safe_speed:.0} km/h"),
                command: EditCommand::SetSpeedLimit {
                    segment: id,
                    start_distance,
                    end_distance: end,
                    kilometres_per_hour: Some(safe_speed),
                },
            });
            self.add(
                Severity::Warning,
                geometry.pose_at(middle).position,
                ElementId::LayoutElement { segment: id, index },
                text,
                fix,
            );
        }
    }

    fn check_obstacles(&mut self, segment: SegmentId, length: f64) {
        let scenery = &self.content.scenery;
        let samples: Vec<(DVec2, f64)> = self
            .survey
            .samples(segment, 0.0, length, OBSTACLE_STEP)
            .filter(|sample| self.survey.structure_at(segment, sample.distance).is_none())
            .map(|sample| (plan(sample.pose.position), sample.pose.position.y))
            .collect();
        let Some(&(first, _)) = samples.first() else {
            return;
        };
        let (minimum, maximum) = samples
            .iter()
            .fold((first, first), |(minimum, maximum), (position, _)| {
                (minimum.min(*position), maximum.max(*position))
            });
        let is_near = |outline: &[[f64; 2]]| {
            let margin = DVec2::splat(HALF_GAUGE);
            let corners = || outline.iter().copied().map(DVec2::from_array);
            let low = corners().fold(DVec2::INFINITY, DVec2::min);
            let high = corners().fold(DVec2::NEG_INFINITY, DVec2::max);
            low.cmple(maximum + margin).all() && high.cmpge(minimum - margin).all()
        };
        let mut obstacles = Vec::new();
        for building in &scenery.buildings {
            if !is_near(&building.footprint) {
                continue;
            }
            let touched = samples.iter().find(|(position, _)| {
                distance_to_outline(&building.footprint, *position) < HALF_GAUGE
            });
            if let Some((position, height)) = touched {
                obstacles.push((building.id, "Building", world(*position, *height)));
            }
        }
        for object in &scenery.objects {
            if !is_near(&[object.position]) {
                continue;
            }
            let object_position = DVec2::from_array(object.position);
            let touched = samples.iter().find(|(position, rail_height)| {
                let is_above = match object.height {
                    ObjectHeight::AboveGround { metres } => metres > CLEARANCE_HEIGHT,
                    ObjectHeight::Absolute { metres } => metres > rail_height + CLEARANCE_HEIGHT,
                };
                !is_above && object_position.distance(*position) < HALF_GAUGE
            });
            if let Some((position, height)) = touched {
                obstacles.push((object.id, "Object", world(*position, *height)));
            }
        }
        for (id, name, position) in obstacles {
            let element = ElementId::Scenery(id);
            let fix = ProposedFix {
                title: "Delete it".to_owned(),
                command: EditCommand::Delete {
                    elements: vec![element.clone()],
                },
            };
            let text = format!("{name} on the track");
            self.add(Severity::Warning, position, element, text, Some(fix));
        }
    }

    /// Along the lines whose gradients were imported.
    fn check_gradients(&mut self) {
        let gradients: Vec<_> = self
            .layers
            .features()
            .flat_map(|(_, features)| &features.gradients)
            .map(|gradient| &gradient.section)
            .collect();
        if gradients.is_empty() {
            return;
        }
        // Two tracks of a line miss the same gradients: one is enough.
        let mut reported: Vec<(f64, f64)> = Vec::new();
        for segment in &self.content.track.segments {
            let samples: Vec<(f64, Option<f64>)> = self
                .survey
                .samples(segment.id, 0.0, segment.length(), GRADIENT_STEP)
                .map(|sample| {
                    let missing_place = self
                        .layers
                        .kilometre_place(plan(sample.pose.position))
                        .filter(|place| place.offset <= LARGEST_LINE_OFFSET)
                        .filter(|place| {
                            !gradients.iter().any(|section| {
                                section.line == place.line
                                    && (section.start_kilometre_point..=section.end_kilometre_point)
                                        .contains(&place.kilometre_point)
                            })
                        })
                        .map(|place| place.kilometre_point);
                    (sample.distance, missing_place)
                })
                .collect();
            for stretch in stretches(samples.iter().copied()) {
                if stretch.end - stretch.start < SHORTEST_MISSING_GRADIENT {
                    continue;
                }
                let places = || {
                    samples
                        .iter()
                        .filter(|(distance, _)| (stretch.start..=stretch.end).contains(distance))
                        .filter_map(|(_, place)| *place)
                };
                let start = places().fold(f64::INFINITY, f64::min);
                let end = places().fold(f64::NEG_INFINITY, f64::max);
                let is_reported = reported.iter().any(|&(first, last)| {
                    let shared = end.min(last) - start.max(first);
                    shared > (end - start) / 2.0
                });
                if is_reported {
                    continue;
                }
                reported.push((start, end));
                let text = format!(
                    "No official gradient from KP {:.3} to KP {:.3}. Taken from the ground.",
                    start / 1000.0,
                    end / 1000.0
                );
                self.add_on_segment(segment.id, stretch.start, Severity::Warning, text, None);
            }
        }
    }
}

fn segment_of(end: SegmentEnd) -> SegmentId {
    let (SegmentEnd::Start(segment) | SegmentEnd::End(segment)) = end;
    segment
}

fn point_along(line: &[DVec2], distance: f64) -> Option<DVec2> {
    let mut start = 0.0;
    for pair in line.windows(2) {
        let length = pair[0].distance(pair[1]);
        if length > 0.0 && distance <= start + length {
            return Some(pair[0].lerp(pair[1], (distance - start) / length));
        }
        start += length;
    }
    line.last().copied()
}
