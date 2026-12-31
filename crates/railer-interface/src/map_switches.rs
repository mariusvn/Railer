//! What the map of a company draws on the line: switches, ends of track, named tracks and the way of
//! the player's train by the switches as they stand.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Shape, Stroke, vec2};
use glam::DVec2;
use railer_play::simulation::Simulation;
use railer_sim::contracts::ContractKind;
use railer_sim::format::track::{NodeId, NodeKind, SegmentEnd};
use railer_sim::format::yard::{Siding, SidingId};
use railer_sim::signals::SwitchPosition;
use railer_sim::track::{Direction, Path, Track};

use super::career_panel::contract_colour;
use super::line_map::{MapView, distance_to_segment, flat};
use super::traffic_map::{TEXT_SIZE, body_points};
use railer_widgets::style::STUDIO;

/// Pixels per metre from which the switches, ends of track and named tracks are drawn.
const DETAIL_SCALE: f64 = 0.15;
const NAME_SCALE: f64 = 0.6;
const SWITCH_CLICK_DISTANCE: f32 = 10.0;
const SWITCH_RADIUS: f32 = 3.5;
/// In pixels, of the stroke along the branch that is set.
const SWITCH_STROKE: f32 = 13.0;
/// From the node, far enough for the two branches to point differently.
const BRANCH_METRES: f64 = 30.0;
const DIVERGING_COLOR: Color32 = Color32::from_rgb(0xff, 0x9a, 0x2e);
const WAY_COLOR: Color32 = Color32::from_rgb(0x2e, 0x9b, 0xff);
const AHEAD_WIDTH: f32 = 7.0;
const BEHIND_WIDTH: f32 = 2.5;
const WAY_METRES: f64 = 8000.0;
const WAY_SPACING: f64 = 10.0;
const WAYS_AGE: Duration = Duration::from_millis(500);
const YARD_COLOR: Color32 = Color32::from_rgb(0xa8, 0xa8, 0xa8);
const YARD_WIDTH: f32 = 4.0;
const YARD_POINT_DISTANCE: f32 = 6.0;
/// Under a vehicle, a switch does not move.
const UNDER_METRES: f64 = 1.5;
const END_TOLERANCE_METRES: f64 = 1.0;

struct MapSwitch {
    node: NodeId,
    position: DVec2,
    through: DVec2,
    diverging: DVec2,
}

pub(super) struct CompanyMap {
    switches: Vec<MapSwitch>,
    /// Where a track stops, with its direction there.
    dead_ends: Vec<(DVec2, DVec2)>,
    /// Ahead, then behind.
    ways: Option<[Vec<DVec2>; 2]>,
    ways_read: Option<(Instant, Vec<(NodeId, SwitchPosition)>)>,
}

impl CompanyMap {
    pub fn new(track: &Track) -> Self {
        let towards = |end: SegmentEnd, from: DVec2| {
            let (segment, is_start) = match end {
                SegmentEnd::Start(segment) => (segment, true),
                SegmentEnd::End(segment) => (segment, false),
            };
            let geometry = track.segment(segment)?;
            let along = BRANCH_METRES.min(geometry.length());
            let distance = if is_start {
                along
            } else {
                geometry.length() - along
            };
            Some((flat(geometry.pose_at(distance).position) - from).normalize_or_zero())
        };
        let switches = track
            .switches()
            .iter()
            .filter_map(|node| {
                let NodeKind::Switch {
                    through, diverging, ..
                } = node.kind
                else {
                    return None;
                };
                let position = flat(track.node(node.id)?.position);
                Some(MapSwitch {
                    node: node.id,
                    position,
                    through: towards(through, position)?,
                    diverging: towards(diverging, position)?,
                })
            })
            .collect();
        Self {
            switches,
            dead_ends: dead_ends(track),
            ways: None,
            ways_read: None,
        }
    }

    /// Reads the way again when a switch moved, and twice per second.
    pub fn refresh(&mut self, simulation: &Simulation) {
        let positions: Vec<_> = simulation
            .world
            .signalling
            .switches()
            .map(|(node, state)| (node, state.position))
            .collect();
        if self
            .ways_read
            .as_ref()
            .is_some_and(|(at, read)| at.elapsed() < WAYS_AGE && *read == positions)
        {
            return;
        }
        self.ways_read = Some((Instant::now(), positions));
        self.ways = present_way_points(simulation);
    }

    /// The nearest switch to the pointer, when they are drawn.
    pub fn switch_at(&self, rect: Rect, view: &MapView, pointer: Pos2) -> Option<NodeId> {
        if view.pixels_per_metre() <= DETAIL_SCALE {
            return None;
        }
        self.switches
            .iter()
            .map(|switch| {
                let distance = view.to_screen(rect, switch.position).distance(pointer);
                (switch.node, distance)
            })
            .filter(|&(_, distance)| distance <= SWITCH_CLICK_DISTANCE)
            .min_by(|first, second| first.1.total_cmp(&second.1))
            .map(|(node, _)| node)
    }

    /// What pointing at a switch says.
    pub fn switch_text(&self, node: NodeId, simulation: &Simulation) -> &'static str {
        let track = &simulation.world.track;
        let Some(switch) = self.switches.iter().find(|switch| switch.node == node) else {
            return "";
        };
        let is_under = simulation.world.trains.values().any(|train| {
            train.vehicles.iter().any(|vehicle| {
                let front = vehicle.front_distance;
                let rear = front - vehicle.shape.length;
                body_points(track, train.body_path(), rear, front)
                    .windows(2)
                    .any(|ends| {
                        distance_to_world_segment(switch.position, ends[0], ends[1]) < UNDER_METRES
                    })
            })
        });
        if is_under {
            return "Under a vehicle, cannot move.";
        }
        let state = simulation
            .world
            .signalling
            .switches()
            .find(|(known, _)| *known == node);
        match state.map(|(_, state)| state.position) {
            Some(SwitchPosition::Through) => "Set straight. Click to change",
            Some(SwitchPosition::Diverging) => "Set to the side. Click to change",
            None => "",
        }
    }

    /// Under the trains: named tracks, then the way, then the switches.
    pub fn draw(
        &self,
        painter: &Painter,
        rect: Rect,
        view: &MapView,
        simulation: &Simulation,
        pointed: Option<NodeId>,
    ) {
        let is_detailed = view.pixels_per_metre() > DETAIL_SCALE;
        let area = rect.expand(20.0);
        if is_detailed {
            for (siding, points) in sidings(simulation) {
                let points = screen(view, rect, &points);
                if !Rect::from_points(&points).intersects(area) {
                    continue;
                }
                let colour = destination_colour(simulation, siding.id).unwrap_or(YARD_COLOR);
                painter.add(Shape::line(points, Stroke::new(YARD_WIDTH, colour)));
            }
            for &(position, forward) in &self.dead_ends {
                let centre = view.to_screen(rect, position);
                if !area.contains(centre) {
                    continue;
                }
                let along = view.to_screen(rect, position + forward * 100.0) - centre;
                let across = along.normalized().rot90() * 5.0;
                painter.line_segment(
                    [centre - across, centre + across],
                    Stroke::new(2.0, STUDIO.text),
                );
            }
        }
        if let Some(ways) = &self.ways {
            for (points, width) in ways.iter().zip([AHEAD_WIDTH, BEHIND_WIDTH]) {
                painter.add(Shape::line(
                    screen(view, rect, points),
                    Stroke::new(width, WAY_COLOR),
                ));
                let ends_at_dead_end = points.last().filter(|&&last| {
                    self.dead_ends
                        .iter()
                        .any(|&(end, _)| end.distance(last) < 2.0 * END_TOLERANCE_METRES)
                });
                if let Some(&last) = ends_at_dead_end {
                    let centre = view.to_screen(rect, last);
                    painter.circle(centre, 6.0, STUDIO.danger, Stroke::new(1.5, STUDIO.text));
                }
            }
        }
        if !is_detailed {
            return;
        }
        let states: BTreeMap<NodeId, SwitchPosition> = simulation
            .world
            .signalling
            .switches()
            .map(|(node, state)| (node, state.position))
            .collect();
        for switch in &self.switches {
            let centre = view.to_screen(rect, switch.position);
            if !area.contains(centre) {
                continue;
            }
            let Some(&position) = states.get(&switch.node) else {
                continue;
            };
            let (branch, colour) = match position {
                SwitchPosition::Through => (switch.through, Color32::WHITE),
                SwitchPosition::Diverging => (switch.diverging, DIVERGING_COLOR),
            };
            let further = view.to_screen(rect, switch.position + branch * 100.0);
            let tip = centre + (further - centre).normalized() * SWITCH_STROKE;
            painter.line_segment([centre, tip], Stroke::new(3.0, colour));
            painter.circle_filled(centre, SWITCH_RADIUS, colour);
            if pointed == Some(switch.node) {
                painter.circle_stroke(centre, SWITCH_CLICK_DISTANCE, Stroke::new(1.5, colour));
            }
        }
    }

    /// Over the trains: the short names of the tracks, and the whole one of the pointed track.
    pub fn draw_names(
        &self,
        painter: &Painter,
        rect: Rect,
        view: &MapView,
        simulation: &Simulation,
        pointer: Option<Pos2>,
    ) {
        if view.pixels_per_metre() <= DETAIL_SCALE {
            return;
        }
        let mut pointed = None;
        for (siding, points) in sidings(simulation) {
            let points = screen(view, rect, &points);
            if pointer.is_some_and(|pointer| {
                points.windows(2).any(|ends| {
                    distance_to_segment(pointer, ends[0], ends[1]) <= YARD_POINT_DISTANCE
                })
            }) {
                pointed = Some(siding);
            }
            if view.pixels_per_metre() > NAME_SCALE
                && let Some(&middle) = points.get(points.len() / 2)
                && rect.contains(middle)
            {
                let short = siding.name.rsplit(' ').next().unwrap_or(&siding.name);
                let colour = destination_colour(simulation, siding.id).unwrap_or(STUDIO.text);
                map_label(painter, middle, Align2::CENTER_CENTER, short, colour);
            }
        }
        if let Some((siding, pointer)) = pointed.zip(pointer) {
            let length = (siding.end_distance - siding.start_distance).abs();
            let text = format!("{}  {length:.0} m", siding.name);
            let place = pointer + vec2(14.0, 14.0);
            map_label(painter, place, Align2::LEFT_TOP, &text, STUDIO.text);
        }
    }
}

/// A text on its own background, over the map.
pub(super) fn map_label(
    painter: &Painter,
    position: Pos2,
    anchor: Align2,
    text: &str,
    colour: Color32,
) {
    let font = FontId::proportional(TEXT_SIZE);
    let galley = painter.layout_no_wrap(text.to_owned(), font, colour);
    let background = anchor.anchor_size(position, galley.size() + vec2(8.0, 4.0));
    painter.rect_filled(background, CornerRadius::ZERO, STUDIO.caption);
    painter.galley(background.min + vec2(4.0, 2.0), galley, colour);
}

fn screen(view: &MapView, rect: Rect, points: &[DVec2]) -> Vec<Pos2> {
    points
        .iter()
        .map(|&point| view.to_screen(rect, point))
        .collect()
}

fn sidings(simulation: &Simulation) -> impl Iterator<Item = (&Siding, Vec<DVec2>)> {
    let track = &simulation.world.track;
    let sidings = simulation.yard().map_or(&[][..], |yard| &yard.sidings[..]);
    sidings.iter().filter_map(move |siding| {
        let geometry = track.segment(siding.segment)?;
        let length = siding.end_distance - siding.start_distance;
        let step_count = (length.abs() / WAY_SPACING).ceil().max(2.0) as usize;
        let points = (0..=step_count)
            .map(|step| siding.start_distance + length * step as f64 / step_count as f64)
            .map(|distance| flat(geometry.pose_at(distance).position))
            .collect();
        Some((siding, points))
    })
}

/// Of the contract under way whose wagons are due on this track.
fn destination_colour(simulation: &Simulation, siding: SidingId) -> Option<Color32> {
    simulation
        .contracts
        .accepted
        .iter()
        .position(
            |contract| matches!(&contract.kind, ContractKind::Freight { to, .. } if *to == siding),
        )
        .map(contract_colour)
}

fn present_way_points(simulation: &Simulation) -> Option<[Vec<DVec2>; 2]> {
    let id = simulation.player_train_id()?;
    let train = simulation.world.trains.get(&id)?;
    let [ahead, behind] = simulation.world.present_ways(id)?;
    let track = &simulation.world.track;
    let points = |way: &Path, train_distance: f64| {
        // The way starts at the entrance of the segment where the end of the train stands.
        let (end, _) = train.travel_path().locate(track, train_distance);
        let from = way
            .segments()
            .next()
            .filter(|first| first.segment == end.segment)
            .and_then(|first| {
                let length = track.segment(first.segment)?.length();
                Some(match first.direction {
                    Direction::Forward => end.distance,
                    Direction::Backward => length - end.distance,
                })
            })
            .unwrap_or(0.0);
        let to = way.length().min(from + WAY_METRES);
        let step_count = ((to - from).max(0.0) / WAY_SPACING).ceil().max(1.0) as usize;
        (0..=step_count)
            .map(|step| from + (to - from) * step as f64 / step_count as f64)
            .map(|distance| flat(way.pose_at(track, distance).position))
            .collect()
    };
    Some([
        points(&ahead, train.front_distance()),
        points(&behind, train.rear_distance()),
    ])
}

/// Ends of segments that no other segment touches.
fn dead_ends(track: &Track) -> Vec<(DVec2, DVec2)> {
    let mut ends: Vec<(DVec2, DVec2)> = track
        .segments()
        .flat_map(|(_, geometry)| {
            [0.0, geometry.length()].map(|distance| {
                let pose = geometry.pose_at(distance);
                (flat(pose.position), flat(pose.forward()))
            })
        })
        .collect();
    ends.sort_by(|first, second| first.0.x.total_cmp(&second.0.x));
    let is_near =
        |point: DVec2, other: &(DVec2, DVec2)| (other.0.x - point.x).abs() < END_TOLERANCE_METRES;
    ends.iter()
        .enumerate()
        .filter(|&(index, &(point, _))| {
            let before = ends[..index].iter().rev();
            let after = ends[index + 1..].iter();
            !before
                .take_while(|other| is_near(point, other))
                .chain(after.take_while(|other| is_near(point, other)))
                .any(|other| other.0.distance(point) < END_TOLERANCE_METRES)
        })
        .map(|(_, &end)| end)
        .collect()
}

fn distance_to_world_segment(point: DVec2, from: DVec2, to: DVec2) -> f64 {
    let along = to - from;
    let progress =
        ((point - from).dot(along) / along.length_squared().max(f64::EPSILON)).clamp(0.0, 1.0);
    point.distance(from + along * progress)
}
