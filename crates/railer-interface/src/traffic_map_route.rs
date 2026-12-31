//! The route on the map of the trains: the way to the pointed track, its popup, and the present
//! trip of the player.

use egui::{
    Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind,
    Ui, pos2, vec2,
};
use glam::DVec2;
use railer_sim::format::vehicle::VehicleEnd;
use railer_sim::track::{Path, Track, TrackPosition};

use super::line_map::{MapView, flat};
use super::next_trip::MOVING_SPEED;
use super::traffic_map::{body_points, time_text, train_name};
use railer_game::game::PlayerCommand;
use railer_play::simulation::Simulation;
use railer_sim::route_choice::{RouteAnswer, RouteChoice};
use railer_widgets::style::STUDIO;
use railer_widgets::widgets::{ButtonKind, show_button};

const FREE_COLOR: Color32 = Color32::from_rgb(0x6c, 0xc0, 0x70);
const WAY_WIDTH: f32 = 3.0;
/// In pixels, between two points of a long way.
const WAY_SAMPLE_PIXELS: f64 = 6.0;
const TRAIN_WIDTH: f64 = 2.8;
/// The way is asked again when the pointed place moves by more than this, in pixels.
const ASK_AGAIN_PIXELS: f64 = 3.0;
const ASK_AGAIN_SECONDS: f64 = 0.1;
/// The traffic goes on: an answer is not kept for longer.
const ANSWER_SECONDS: f64 = 1.0;
const TEXT_SIZE: f32 = 13.0;
const TEXT_WIDTH: f32 = 240.0;
const PADDING: f32 = 8.0;
const BUTTON_HEIGHT: f32 = 24.0;
const GO_WIDTH: f32 = 90.0;
const PASS_WIDTH: f32 = 90.0;
const CANCEL_WIDTH: f32 = 72.0;
const BUTTON_SPACING: f32 = 6.0;
const WAYPOINT_RADIUS: f32 = 8.0;

/// What the pointer does on the map.
#[derive(Default)]
pub(super) struct RouteInput {
    pub pointer: Option<Pos2>,
    /// The track under the pointer.
    pub pointed: Option<TrackPosition>,
    /// The track just clicked.
    pub clicked: Option<TrackPosition>,
}

struct RouteProbe {
    target: TrackPosition,
    asked_at: f64,
    answer: Option<RouteAnswer>,
    /// Its popup is open.
    is_pinned: bool,
}

impl RouteProbe {
    fn ask(
        simulation: &Simulation,
        waypoints: &[TrackPosition],
        target: TrackPosition,
        now: f64,
    ) -> Self {
        Self {
            target,
            asked_at: now,
            answer: simulation.route_to_point(waypoints, target),
            is_pinned: false,
        }
    }
}

#[derive(Default)]
pub(super) struct RoutePlanner {
    probe: Option<RouteProbe>,
    /// Tracks that the way goes through, in order.
    waypoints: Vec<TrackPosition>,
}

impl RoutePlanner {
    /// Closes the popup, else removes the last waypoint. Returns false when there was neither.
    pub fn cancel(&mut self) -> bool {
        let had_popup = self.probe.take_if(|probe| probe.is_pinned).is_some();
        had_popup || self.waypoints.pop().is_some()
    }

    /// Of the bar below the map.
    pub fn hint(&self) -> &'static str {
        if self.waypoints.is_empty() {
            "Point at a track to see the way, click to go there. The game goes on while this map is open."
        } else {
            "The way goes through the numbered points. Click the next one or the end, Esc removes the last one."
        }
    }

    /// The present trip and the way to the pointed place.
    pub fn draw(&self, painter: &Painter, rect: Rect, view: &MapView, simulation: &Simulation) {
        let track = &simulation.world.track;
        draw_present_trip(painter, rect, view, simulation);
        self.draw_way_to_probe(painter, rect, view, simulation);
        for (index, &waypoint) in self.waypoints.iter().enumerate() {
            let point = view.to_screen(rect, target_point(track, waypoint));
            let border = Stroke::new(1.5, STUDIO.text);
            painter.circle(point, WAYPOINT_RADIUS, STUDIO.accent, border);
            painter.text(
                point,
                Align2::CENTER_CENTER,
                index + 1,
                FontId::proportional(TEXT_SIZE),
                STUDIO.on_accent,
            );
        }
    }

    fn draw_way_to_probe(
        &self,
        painter: &Painter,
        rect: Rect,
        view: &MapView,
        simulation: &Simulation,
    ) {
        let track = &simulation.world.track;
        let Some(probe) = &self.probe else {
            return;
        };
        let (choice, colour) = match &probe.answer {
            Some(RouteAnswer::Free(choice)) => (choice, FREE_COLOR),
            Some(RouteAnswer::Held { choice, .. }) => (choice, STUDIO.warning),
            Some(RouteAnswer::Impossible { .. }) => {
                let point = view.to_screen(rect, target_point(track, probe.target));
                painter.circle_filled(point, 5.0, STUDIO.danger);
                return;
            }
            None => return,
        };
        let path = &choice.plan.trip.path;
        let (from, to) = (choice.plan.front_distance, choice.end_distance);
        draw_way(painter, rect, view, track, path, from, to, colour);
        draw_train_at_end(painter, rect, view, simulation, choice, colour);
    }

    /// Follows the pointer and the clicks, then shows the label or the popup.
    pub fn show(
        &mut self,
        ui: &Ui,
        rect: Rect,
        view: &MapView,
        simulation: &Simulation,
        input: RouteInput,
        commands: &mut Vec<PlayerCommand>,
    ) {
        let now = ui.input(|state| state.time);
        if let Some(target) = input.clicked {
            self.pin(simulation, target, now);
        } else {
            self.follow(simulation, input.pointed, view.pixels_per_metre(), now);
        }
        let Some(probe) = &self.probe else {
            return;
        };
        let Some(answer) = &probe.answer else {
            return;
        };
        let content = answer_text(simulation, answer);
        if probe.is_pinned {
            let point = view.to_screen(rect, target_point(&simulation.world.track, probe.target));
            self.show_popup(ui, rect, point, simulation, &content, commands);
        } else if let Some(pointer) = input.pointer {
            show_label(ui, rect, pointer, &content);
        }
    }

    fn pin(&mut self, simulation: &Simulation, target: TrackPosition, now: f64) {
        let mut probe = RouteProbe::ask(simulation, &self.waypoints, target, now);
        probe.is_pinned = matches!(
            probe.answer,
            Some(RouteAnswer::Free(_) | RouteAnswer::Held { .. })
        );
        self.probe = Some(probe);
    }

    fn follow(
        &mut self,
        simulation: &Simulation,
        pointed: Option<TrackPosition>,
        pixels_per_metre: f64,
        now: f64,
    ) {
        if let Some(probe) = self.probe.as_mut().filter(|probe| probe.is_pinned) {
            if now - probe.asked_at >= ANSWER_SECONDS {
                probe.answer = simulation.route_to_point(&self.waypoints, probe.target);
                probe.asked_at = now;
            }
            return;
        }
        let Some(target) = pointed else {
            self.probe = None;
            return;
        };
        let is_outdated = self.probe.as_ref().is_none_or(|probe| {
            let has_moved = probe.target.segment != target.segment
                || (probe.target.distance - target.distance).abs() * pixels_per_metre
                    > ASK_AGAIN_PIXELS;
            let age = now - probe.asked_at;
            has_moved && age >= ASK_AGAIN_SECONDS || age >= ANSWER_SECONDS
        });
        if is_outdated {
            self.probe = Some(RouteProbe::ask(simulation, &self.waypoints, target, now));
        }
    }

    fn show_popup(
        &mut self,
        ui: &Ui,
        rect: Rect,
        point: Pos2,
        simulation: &Simulation,
        content: &str,
        commands: &mut Vec<PlayerCommand>,
    ) {
        let galley = layout_text(ui, content);
        let buttons_width = GO_WIDTH + PASS_WIDTH + CANCEL_WIDTH + 2.0 * BUTTON_SPACING;
        let width = galley.size().x.max(buttons_width) + 2.0 * PADDING;
        let size = vec2(width, galley.size().y + BUTTON_HEIGHT + 3.0 * PADDING);
        let popup = place_box(rect, point, size);
        // Takes the clicks meant for the map behind.
        ui.interact(
            popup,
            ui.scope_id().with("route popup"),
            Sense::click_and_drag(),
        );
        draw_box(ui.painter(), popup);
        ui.painter()
            .galley(popup.min + vec2(PADDING, PADDING), galley, STUDIO.text);

        let is_moving = simulation
            .player_train()
            .is_none_or(|train| train.speed().abs() >= MOVING_SPEED);
        let is_free = matches!(
            self.probe.as_ref().and_then(|probe| probe.answer.as_ref()),
            Some(RouteAnswer::Free(_))
        );
        let go = Rect::from_min_size(
            popup.left_bottom() + vec2(PADDING, -PADDING - BUTTON_HEIGHT),
            vec2(GO_WIDTH, BUTTON_HEIGHT),
        );
        let pass = Rect::from_min_size(
            go.right_top() + vec2(BUTTON_SPACING, 0.0),
            vec2(PASS_WIDTH, BUTTON_HEIGHT),
        );
        let cancel = Rect::from_min_size(
            pass.right_top() + vec2(BUTTON_SPACING, 0.0),
            vec2(CANCEL_WIDTH, BUTTON_HEIGHT),
        );
        let go_kind = if is_free && !is_moving {
            ButtonKind::Primary
        } else {
            ButtonKind::Disabled
        };
        if show_button(ui, go, "go to the point", "Go there", go_kind, &STUDIO) {
            self.go(simulation, ui.input(|state| state.time), commands);
        }
        // Even while the way is held: another end may be free.
        let pass_kind = ButtonKind::Normal;
        if show_button(ui, pass, "pass the point", "Pass here", pass_kind, &STUDIO)
            && let Some(probe) = self.probe.take()
        {
            self.waypoints.push(probe.target);
        }
        if show_button(
            ui,
            cancel,
            "cancel the route",
            "Cancel",
            ButtonKind::Normal,
            &STUDIO,
        ) {
            self.cancel();
        }
    }

    /// Asks again, since the traffic went on. Stays open when the way is no longer free.
    fn go(&mut self, simulation: &Simulation, now: f64, commands: &mut Vec<PlayerCommand>) {
        let Some(target) = self.probe.as_ref().map(|probe| probe.target) else {
            return;
        };
        match simulation.route_to_point(&self.waypoints, target) {
            Some(RouteAnswer::Free(choice)) => {
                commands.push(PlayerCommand::StartNextTrip(Box::new(choice.plan)));
                self.probe = None;
                self.waypoints.clear();
            }
            answer => {
                self.probe = Some(RouteProbe {
                    target,
                    asked_at: now,
                    answer,
                    is_pinned: true,
                });
            }
        }
    }
}

fn target_point(track: &Track, target: TrackPosition) -> DVec2 {
    track
        .segment(target.segment)
        .map_or(DVec2::ZERO, |geometry| {
            flat(geometry.pose_at(target.distance).position)
        })
}

/// Sampled finely in view only: a point far from it jumps by its distance to it, which a path
/// cannot use to come back into view.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_way(
    painter: &Painter,
    rect: Rect,
    view: &MapView,
    track: &Track,
    path: &Path,
    from: f64,
    to: f64,
    colour: Color32,
) {
    if to <= from {
        return;
    }
    let pixels_per_metre = view.pixels_per_metre();
    let view_centre = view.to_world(rect, rect.center());
    let view_radius = f64::from(rect.size().length()) / 2.0 / pixels_per_metre;
    let finest_step = (WAY_SAMPLE_PIXELS / pixels_per_metre).max(2.0);
    let mut distance = from;
    let mut points = Vec::new();
    loop {
        let point = flat(path.pose_at(track, distance).position);
        points.push(view.to_screen(rect, point));
        if distance >= to {
            break;
        }
        let step = (point.distance(view_centre) - view_radius).max(finest_step);
        distance = (distance + step).min(to);
    }
    painter.add(Shape::line(points, Stroke::new(WAY_WIDTH, colour)));
}

fn draw_present_trip(painter: &Painter, rect: Rect, view: &MapView, simulation: &Simulation) {
    let (Some(train), Some(trip)) = (simulation.player_train(), simulation.trip()) else {
        return;
    };
    let end = match (&trip.shunting, trip.stops.last()) {
        (Some(end), _) => end.end_distance,
        (None, Some(stop)) => stop.end_distance,
        (None, None) => return,
    };
    let track = &simulation.world.track;
    let from = train.front_distance();
    draw_way(
        painter,
        rect,
        view,
        track,
        &trip.path,
        from,
        end,
        STUDIO.accent,
    );
    let end_point = flat(trip.path.pose_at(track, end).position);
    painter.circle(
        view.to_screen(rect, end_point),
        5.0,
        STUDIO.accent,
        Stroke::new(1.5, STUDIO.text),
    );
}

/// The vehicles as they would stand, the whole train behind the end of the way.
fn draw_train_at_end(
    painter: &Painter,
    rect: Rect,
    view: &MapView,
    simulation: &Simulation,
    choice: &RouteChoice,
    colour: Color32,
) {
    let Some(train) = simulation.player_train() else {
        return;
    };
    let mut lengths: Vec<f64> = train
        .vehicles
        .iter()
        .map(|vehicle| vehicle.shape.length)
        .collect();
    if (train.leading_end() == VehicleEnd::Front) == choice.plan.needs_cab_change {
        lengths.reverse();
    }
    let width = ((TRAIN_WIDTH * view.pixels_per_metre()) as f32).max(5.0);
    let stroke = Stroke::new(width, colour.gamma_multiply(0.4));
    let half_gap = 0.5_f64.max(0.5 / view.pixels_per_metre());
    let mut front = choice.end_distance;
    for length in lengths {
        let points = body_points(
            &simulation.world.track,
            &choice.plan.trip.path,
            front - length + half_gap,
            front - half_gap,
        );
        let line = points
            .into_iter()
            .map(|point| view.to_screen(rect, point))
            .collect();
        painter.add(Shape::line(line, stroke));
        front -= length;
    }
}

fn answer_text(simulation: &Simulation, answer: &RouteAnswer) -> String {
    match answer {
        RouteAnswer::Free(choice) => {
            let mut content = format!("{:.1} km", choice.metres / 1000.0);
            if choice.plan.needs_cab_change {
                content.push_str(", changes cab");
            }
            if choice.joins.is_some() {
                content.push_str(", up to the wagons");
            }
            if choice.is_rear_on_switch {
                content.push_str(", the rear stays on a switch");
            }
            if let Some(expected) = choice.expected {
                content.push_str(&format!(
                    "\nArrives about {}",
                    time_text(expected.arrival_seconds)
                ));
                let wait_minutes = (expected.wait_seconds / 60.0).round();
                if wait_minutes >= 1.0 {
                    content.push_str(&format!(
                        ", with {wait_minutes:.0} min lost behind other trains"
                    ));
                }
            }
            content
        }
        RouteAnswer::Held {
            by,
            free_at_seconds,
            ..
        } => {
            let mut content = "Held".to_owned();
            if let Some(by) = *by {
                content.push_str(&format!(" by {}", train_name(simulation, by)));
            }
            if let Some(seconds) = *free_at_seconds {
                content.push_str(&format!(" until {}", time_text(seconds)));
            }
            content
        }
        RouteAnswer::Impossible { reason } => reason.clone(),
    }
}

fn layout_text(ui: &Ui, content: &str) -> std::sync::Arc<egui::Galley> {
    ui.painter().layout(
        content.to_owned(),
        FontId::proportional(TEXT_SIZE),
        STUDIO.text,
        TEXT_WIDTH,
    )
}

/// Below and right of a point, moved to stay inside the map.
fn place_box(rect: Rect, point: Pos2, size: egui::Vec2) -> Rect {
    let inside = rect.shrink(PADDING);
    let corner = point + vec2(14.0, 14.0);
    let position = pos2(
        corner.x.min(inside.right() - size.x).max(inside.left()),
        corner.y.min(inside.bottom() - size.y).max(inside.top()),
    );
    Rect::from_min_size(position, size)
}

fn draw_box(painter: &Painter, rect: Rect) {
    painter.rect(
        rect,
        CornerRadius::ZERO,
        STUDIO.window,
        Stroke::new(1.0, STUDIO.border),
        StrokeKind::Inside,
    );
}

fn show_label(ui: &Ui, rect: Rect, pointer: Pos2, content: &str) {
    let galley = layout_text(ui, content);
    let label = place_box(rect, pointer, galley.size() + vec2(2.0 * PADDING, PADDING));
    draw_box(ui.painter(), label);
    ui.painter().galley(
        label.min + vec2(PADDING, PADDING / 2.0),
        galley,
        STUDIO.text,
    );
}
