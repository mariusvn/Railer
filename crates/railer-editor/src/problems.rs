//! What is probably wrong in a route. Computed on another thread after each change.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, mpsc};
use std::thread;

use glam::{DQuat, DVec2, DVec3};
use railer_sim::format::imported_scenery::rounded;
use railer_sim::format::scenery::{GeneratedBuilding, ObjectHeight, PlacedObject};
use railer_sim::format::structure::{Carried, Structure};
use railer_sim::format::track::{Node, NodeKind, SegmentEnd, SegmentId, StructureKind};
use railer_sim::format::yard::Siding;
use railer_sim::track::TrackPose;
use serde::Serialize;

use super::commands::{EditCommand, bounds_of};
use super::document::RouteContent;
use super::elements::ElementId;
use super::layers::Layers;
use super::signals::{Network, destination_name, leaving_by, signal_name};
use super::structures::{StructureAxes, WIRE_CLEARANCE, road_height, set_road_height};
use super::survey::{Survey, area_of, clip, distance_to_outline, nearest_on_line, plan, world};
use super::yards::{SidingUse, is_exit, sidings_apart, sites, train_length};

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
/// Places of the track looked at together.
const OBSTACLE_PART: usize = 64;
/// From the middle of the track to the side of the widest trains, with some margin.
const HALF_GAUGE: f64 = 1.7;
/// Above the rails, nothing touches a train.
const CLEARANCE_HEIGHT: f64 = 4.5;
/// From the middle of the track to a building that is cut to make room for it.
const TRIMMED_DISTANCE: f64 = 2.5;
/// Share of its surface that a cut building must keep. Otherwise, it is probably a hall over the
/// tracks.
const LEAST_TRIMMED_SHARE: f64 = 0.5;

/// Smaller models, such as benches, stand inside buildings. Square metres.
const SMALLEST_BUILDING_MODEL: f64 = 30.0;
/// Share of the smaller one, of a building and of a model, from which both are the same thing.
const LARGEST_SHARED_AREA: f64 = 0.5;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// A train cannot pass, or not safely.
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
    model_boxes: Arc<ModelBoxes>,
}

/// Lowest and highest corner of each model, in its own axes.
pub type ModelBoxes = BTreeMap<String, [[f32; 3]; 2]>;

/// Revisions of the document and of the layers.
pub type ProblemKey = (u64, u64);

struct Search {
    /// Nothing once a model came that it does not know.
    key: Option<ProblemKey>,
    receiver: mpsc::Receiver<Vec<Problem>>,
}

impl ProblemFinder {
    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }

    /// To be told once for each placed model.
    pub fn set_model_box(&mut self, model: &str, minimum: [f32; 3], maximum: [f32; 3]) {
        Arc::make_mut(&mut self.model_boxes).insert(model.to_owned(), [minimum, maximum]);
        // The current search goes on: another one beside it for each new model would fill the processor.
        if let Some(search) = &mut self.search {
            search.key = None;
        }
        self.found_key = None;
    }

    /// Runs one search at a time: during a drag, only some of the changes are looked at.
    pub fn update(&mut self, key: ProblemKey, content: &RouteContent, layers: &Layers) {
        if let Some(search) = &self.search {
            match search.receiver.try_recv() {
                Ok(problems) => {
                    self.problems = problems;
                    self.found_key = search.key;
                }
                Err(mpsc::TryRecvError::Empty) => return,
                // It panicked, and would again.
                Err(mpsc::TryRecvError::Disconnected) => self.found_key = Some(key),
            }
            self.search = None;
        }
        if self.found_key != Some(key) {
            let (sender, receiver) = mpsc::channel();
            let (content, layers) = (content.clone(), layers.without_saved_ground());
            let model_boxes = Arc::clone(&self.model_boxes);
            thread::spawn(move || sender.send(find_problems(&content, &layers, &model_boxes)));
            let key = Some(key);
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
            self.found_key = search.key;
            self.search = None;
            self.update(key, content, layers);
        }
    }
}

pub fn find_problems(
    content: &RouteContent,
    layers: &Layers,
    model_boxes: &ModelBoxes,
) -> Vec<Problem> {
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
    finder.check_signals();
    finder.check_yards();
    finder.check_models(model_boxes);
    finder.check_structures();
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

/// Those that a train can reach from a segment, whatever its turns back.
fn connected_segments(nodes: &[Node], from: SegmentId) -> BTreeSet<SegmentId> {
    let mut neighbours: BTreeMap<SegmentId, Vec<SegmentId>> = BTreeMap::new();
    for node in nodes {
        let ends = node.kind.segment_ends();
        for &end in &ends {
            let others = neighbours.entry(segment_of(end)).or_default();
            others.extend(ends.iter().map(|&other| segment_of(other)));
        }
    }
    let mut reached = BTreeSet::from([from]);
    let mut waiting = vec![from];
    while let Some(segment) = waiting.pop() {
        for &next in neighbours.get(&segment).into_iter().flatten() {
            if reached.insert(next) {
                waiting.push(next);
            }
        }
    }
    reached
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

    fn check_signals(&mut self) {
        let survey = self.survey;
        let network = Network::new(&self.content.track);
        for (node, end) in network.unprotected_switches() {
            let (segment, direction) = leaving_by(end);
            let distance = match end {
                SegmentEnd::Start(_) => 0.0,
                SegmentEnd::End(_) => survey.length(segment).unwrap_or(0.0),
            };
            let destination = destination_name(survey, self.layers, segment, distance, direction);
            let text = format!("No signal protects switch {} towards {destination}", node.0);
            // Once when trains come by both branches.
            let is_known = self.problems.iter().any(|problem| problem.text == text);
            if let Some(pose) = survey.end_pose(end).filter(|_| !is_known) {
                let element = ElementId::Node(node);
                self.add(Severity::Error, pose.position, element, text, None);
            }
        }
        for (sign, speed) in network.useless_announcements() {
            if let Some(pose) = survey.pose(sign.segment, sign.distance) {
                let text = format!(
                    "{speed} km/h announced on segment {}, but starts nowhere after it",
                    sign.segment.0
                );
                let element = ElementId::Sign(sign.id);
                self.add(Severity::Warning, pose.position, element, text, None);
            }
        }
        for (first, second) in network.signals_at_same_place() {
            if let Some(pose) = survey.pose(second.segment, second.distance) {
                let text = format!(
                    "{} and {} are at the same place",
                    signal_name(first),
                    signal_name(second)
                );
                let element = ElementId::Signal(second.id);
                self.add(Severity::Warning, pose.position, element, text, None);
            }
        }
    }

    /// Trains that cannot stand where they are asked to, and what a yard is missing to be used.
    fn check_yards(&mut self) {
        let yard = Arc::clone(&self.content.yard);
        let mut found = Vec::new();
        for (index, siding) in yard.sidings.iter().enumerate() {
            let overlapped = yard.sidings[..index].iter().find(|other| {
                other.segment == siding.segment
                    && other.start_distance < siding.end_distance
                    && siding.start_distance < other.end_distance
            });
            if let Some(other) = overlapped {
                let text = format!("{} and {} overlap", other.name, siding.name);
                found.push((Severity::Error, siding, siding.start_distance, text));
            }

            let mut taken: Vec<(f64, f64)> = Vec::new();
            for entry in &yard.standing_trains {
                if entry.siding != siding.id {
                    continue;
                }
                let (start, name) = (entry.distance, &entry.train);
                let text = match train_length(name) {
                    None => format!("The files of the train {name} cannot be read"),
                    Some(length) => {
                        let end = start + length;
                        let is_over = taken.iter().any(|other| start < other.1 && other.0 < end);
                        taken.push((start, end));
                        if is_over {
                            format!("Two trains stand at the same place on {}", siding.name)
                        } else if end > siding.length() {
                            format!(
                                "{name} is {:.0} m too long for its place on {}",
                                end - siding.length(),
                                siding.name
                            )
                        } else {
                            continue;
                        }
                    }
                };
                found.push((Severity::Error, siding, siding.start_distance + start, text));
            }
        }
        for (site, sidings) in sites(&yard) {
            let first_of = |usage: SidingUse| {
                let mut sidings = sidings.iter();
                sidings.find(|siding| SidingUse::of(siding) == usage && !is_exit(siding))
            };
            if let Some(siding) = first_of(SidingUse::Wagons)
                && first_of(SidingUse::KeptClear).is_none()
            {
                let text = format!(
                    "{site} has tracks for wagons but none kept clear, where a locomotive runs round them"
                );
                found.push((Severity::Warning, siding, siding.start_distance, text));
            }
        }
        // Trains go from any of them to any other one, by turning back if needed.
        if let Some(first) = yard.sidings.first() {
            let connected = connected_segments(&self.content.track.nodes, first.segment);
            let apart = yard.sidings.iter();
            for siding in apart.filter(|siding| !connected.contains(&siding.segment)) {
                let text = format!("No track leads from {} to {}", first.name, siding.name);
                found.push((Severity::Error, siding, siding.start_distance, text));
            }
        }
        let has_error = found
            .iter()
            .any(|(severity, ..)| *severity == Severity::Error);
        if !has_error {
            let apart = sidings_apart(&self.content.track, &yard);
            let is_apart = |siding: &Siding| apart.contains(&siding.id);
            for (site, sidings) in sites(&yard) {
                let Some(siding) = sidings.iter().find(|siding| is_apart(siding)) else {
                    continue;
                };
                let text = format!(
                    "A locomotive and 4 wagons cannot go between {site} and the other tracks: add one kept clear on the line past the switches, where it turns back"
                );
                found.push((Severity::Warning, siding, siding.start_distance, text));
            }
        }
        let has_depot = yard
            .sidings
            .iter()
            .any(|siding| SidingUse::of(siding) == SidingUse::Depot);
        if let Some(siding) = yard.sidings.first().filter(|_| !has_depot) {
            let text = "No track is a depot: the trains of the player have nowhere to stand";
            let text = text.to_owned();
            found.push((Severity::Warning, siding, siding.start_distance, text));
        }
        for (severity, siding, distance, text) in found {
            if let Some(pose) = self.survey.pose(siding.segment, distance) {
                let element = ElementId::Siding(siding.id);
                self.add(severity, pose.position, element, text, None);
            }
        }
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
                    StructureKind::Covered => "Make it a covered section".to_owned(),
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
        let samples: Vec<TrackPlace> = self
            .survey
            .samples(segment, 0.0, length, OBSTACLE_STEP)
            .filter(|sample| self.survey.structure_at(segment, sample.distance).is_none())
            .map(|sample| TrackPlace {
                position: plan(sample.pose.position),
                rail_height: sample.pose.position.y,
                direction: plan(sample.pose.forward()).normalize_or_zero(),
            })
            .collect();
        // Long segments pass by thousands of buildings: most are ruled out by a part of the track.
        let parts: Vec<(DVec2, DVec2, &[TrackPlace])> = samples
            .chunks(OBSTACLE_PART)
            .map(|part| {
                let positions: Vec<DVec2> = part.iter().map(|place| place.position).collect();
                let (minimum, maximum) = bounds_of(&positions);
                let margin = DVec2::splat(HALF_GAUGE);
                (minimum - margin, maximum + margin, part)
            })
            .collect();
        let places_near = |outline: &[[f64; 2]]| {
            let corners: Vec<DVec2> = outline.iter().copied().map(DVec2::from_array).collect();
            let (low, high) = bounds_of(&corners);
            parts
                .iter()
                .filter(move |(minimum, maximum, _)| {
                    low.cmple(*maximum).all() && high.cmpge(*minimum).all()
                })
                .flat_map(|(.., part)| part.iter())
        };
        let mut obstacles = Vec::new();
        for building in &scenery.buildings {
            let touched: Vec<&TrackPlace> = places_near(&building.footprint)
                .filter(|place| {
                    distance_to_outline(&building.footprint, place.position) < HALF_GAUGE
                })
                .collect();
            if let Some(place) = touched.first() {
                let fix = trimmed_footprint(building, &touched).map(|footprint| ProposedFix {
                    title: "Cut it beside the track".to_owned(),
                    command: EditCommand::ChangeBuilding {
                        building: building.id,
                        footprint: Some(footprint),
                        height: None,
                    },
                });
                let position = world(place.position, place.rail_height);
                obstacles.push((building.id, "Building", position, fix));
            }
        }
        // A structure is made for the track that it meets.
        let placed = scenery.objects.iter();
        for object in placed.filter(|object| object.structure.is_none()) {
            let object_position = DVec2::from_array(object.position);
            let touched = places_near(&[object.position]).find(|place| {
                let is_above = match object.height {
                    ObjectHeight::AboveGround { metres } => metres > CLEARANCE_HEIGHT,
                    ObjectHeight::Absolute { metres } => {
                        metres > place.rail_height + CLEARANCE_HEIGHT
                    }
                };
                !is_above && object_position.distance(place.position) < HALF_GAUGE
            });
            if let Some(place) = touched {
                let position = world(place.position, place.rail_height);
                obstacles.push((object.id, "Object", position, None));
            }
        }
        for (id, name, position, fix) in obstacles {
            let element = ElementId::Scenery(id);
            let fix = fix.unwrap_or_else(|| ProposedFix {
                title: "Delete it".to_owned(),
                command: EditCommand::Delete {
                    elements: vec![element.clone()],
                },
            });
            let text = format!("{name} on the track");
            self.add(Severity::Warning, position, element, text, Some(fix));
        }
    }

    /// Bridges over the line that the wires would touch.
    fn check_structures(&mut self) {
        let content = self.content;
        for object in &content.scenery.objects {
            let Some(Structure::Bridge(bridge)) = object.structure.as_deref() else {
                continue;
            };
            if matches!(bridge.carries, Carried::Track) || bridge.is_away_from_line {
                continue;
            }
            let height = road_height(bridge);
            let missing = WIRE_CLEARANCE - (height - bridge.depth);
            if missing < 0.005 {
                continue;
            }
            let mut raised = bridge.clone();
            // A centimetre more than the least, which is rounded in the fields.
            let new_height = ((height + missing) * 100.0).ceil() / 100.0;
            set_road_height(&mut raised, new_height);
            let axes = StructureAxes::of(object, |_| 0.0);
            self.add(
                Severity::Error,
                axes.origin,
                ElementId::Scenery(object.id),
                format!("Bridge {missing:.1} m too low for the wires"),
                Some(ProposedFix {
                    title: format!("Raise it to {new_height:.2} m"),
                    command: EditCommand::ChangeStructure {
                        object: object.id,
                        structure: Box::new(Structure::Bridge(raised)),
                        position: None,
                        altitude: None,
                        heading_degrees: None,
                    },
                }),
            );
        }
    }

    /// Imported buildings that a placed model replaces.
    fn check_models(&mut self, model_boxes: &ModelBoxes) {
        let content = self.content;
        let scenery = &content.scenery;
        let imported: Vec<(&GeneratedBuilding, Vec<DVec2>, (DVec2, DVec2))> = scenery
            .buildings
            .iter()
            .filter(|building| building.source.is_some() && !building.is_edited)
            .map(|building| {
                let footprint = building.footprint.iter().copied().map(DVec2::from_array);
                let footprint: Vec<DVec2> = footprint.collect();
                let bounds = bounds_of(&footprint);
                (&**building, footprint, bounds)
            })
            .collect();
        // A bridge goes over what is around it.
        let placed = scenery.objects.iter();
        for object in placed.filter(|object| object.structure.is_none()) {
            let Some(model_box) = model_boxes.get(&object.model) else {
                continue;
            };
            let base = model_footprint(object, model_box);
            let base_area = area_of(&base);
            if base_area < SMALLEST_BUILDING_MODEL {
                continue;
            }
            let (minimum, maximum) = bounds_of(&base);
            let replaced: Vec<ElementId> = imported
                .iter()
                .filter(|(.., (other_minimum, other_maximum))| {
                    other_minimum.cmple(maximum).all() && other_maximum.cmpge(minimum).all()
                })
                .filter(|(_, footprint, _)| {
                    let smaller_area = area_of(footprint).min(base_area);
                    shared_area(footprint, &base) > LARGEST_SHARED_AREA * smaller_area
                })
                .map(|(building, ..)| ElementId::Scenery(building.id))
                .collect();
            let (text, title) = match replaced.len() {
                0 => continue,
                1 => (
                    "An imported building stands where this model is".to_owned(),
                    "Delete the building",
                ),
                count => (
                    format!("{count} imported buildings stand where this model is"),
                    "Delete the buildings",
                ),
            };
            let position = DVec2::from_array(object.position);
            let height = match object.height {
                ObjectHeight::AboveGround { metres } => {
                    self.layers.ground_height(position).unwrap_or(0.0) + metres
                }
                ObjectHeight::Absolute { metres } => metres,
            };
            let fix = ProposedFix {
                title: title.to_owned(),
                command: EditCommand::Delete { elements: replaced },
            };
            self.add(
                Severity::Warning,
                world(position, height),
                ElementId::Scenery(object.id),
                text,
                Some(fix),
            );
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

/// On a segment, seen from above.
struct TrackPlace {
    position: DVec2,
    rail_height: f64,
    direction: DVec2,
}

/// What is left of a building beside the track that crosses it. Nothing when most of it is on the
/// track, or when it has a courtyard, which the cut could open.
fn trimmed_footprint(
    building: &GeneratedBuilding,
    touched: &[&TrackPlace],
) -> Option<Vec<[f64; 2]>> {
    if !building.holes.is_empty() {
        return None;
    }
    let outline: Vec<DVec2> = building
        .footprint
        .iter()
        .copied()
        .map(DVec2::from_array)
        .collect();
    let middle = touched[touched.len() / 2];
    let leftwards = middle.direction.perp();
    // The track may turn between both ends of the building.
    let spread = touched
        .iter()
        .map(|place| (place.position - middle.position).dot(leftwards).abs())
        .fold(0.0, f64::max);
    let trimmed = [leftwards, -leftwards]
        .map(|side| {
            // On the other side of the track, as seen from `side`.
            let limit = middle.position.dot(side) - TRIMMED_DISTANCE - spread;
            clip(&outline, side, limit)
        })
        .into_iter()
        .max_by(|first, second| area_of(first).total_cmp(&area_of(second)))?;
    let is_worth_keeping =
        trimmed.len() >= 3 && area_of(&trimmed) >= LEAST_TRIMMED_SHARE * area_of(&outline);
    is_worth_keeping.then(|| {
        trimmed
            .iter()
            .map(|corner| corner.to_array().map(rounded))
            .collect()
    })
}

/// The box of a placed model on the ground, counterclockwise.
fn model_footprint(object: &PlacedObject, [minimum, maximum]: &[[f32; 3]; 2]) -> Vec<DVec2> {
    // Same turn as in `scenery_objects::object_instance`.
    let turn = DQuat::from_rotation_y(std::f64::consts::PI - object.heading_degrees.to_radians());
    [
        (minimum[0], maximum[2]),
        (maximum[0], maximum[2]),
        (maximum[0], minimum[2]),
        (minimum[0], minimum[2]),
    ]
    .into_iter()
    .map(|(x, z)| {
        let corner = turn * DVec3::new(f64::from(x), 0.0, f64::from(z));
        DVec2::from_array(object.position) + plan(corner)
    })
    .collect()
}

/// `base` is convex and counterclockwise.
fn shared_area(outline: &[DVec2], base: &[DVec2]) -> f64 {
    let mut shared = outline.to_vec();
    for (index, &start) in base.iter().enumerate() {
        let end = base[(index + 1) % base.len()];
        let outwards = -(end - start).perp();
        shared = clip(&shared, outwards, start.dot(outwards));
    }
    area_of(&shared)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_model_does_not_start_a_second_search_beside_the_first() {
        let (_sender, receiver) = mpsc::channel();
        let mut finder = ProblemFinder {
            search: Some(Search {
                key: Some((1, 1)),
                receiver,
            }),
            ..ProblemFinder::default()
        };
        finder.set_model_box("shed", [0.0; 3], [1.0; 3]);
        // Its result will be out of date, but it must end before the next one starts.
        assert!(finder.search.is_some_and(|search| search.key.is_none()));
    }
}
