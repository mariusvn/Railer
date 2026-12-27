//! Clock, next stop, views and panels, at the bottom of the driving screen. Mockup:
//! docs/ui-mockups/driving.html.

use egui::{Align2, CornerRadius, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use railer_sim::track::PathPlatform;

use super::driving_display::format_distance;
use super::style::DARK;
use super::widgets::{FIELD_HEIGHT, show_focus, show_text, show_text_within, text_width};
use crate::actions::{Action, key_label};
use crate::cameras::View;
use crate::game::{GameState, PlayerCommand};

pub const STATUS_BAR_HEIGHT: f32 = 37.0;
const PADDING_X: f32 = 14.0;
const BUTTON_PADDING: f32 = 15.0;
const KEY_SPACING: f32 = 6.0;
const BUTTON_SPACING: f32 = 4.0;
const GROUP_SPACING: f32 = 20.0;

struct StatusButton {
    title: &'static str,
    action: Action,
    is_on: bool,
}

pub fn show_status_bar(ui: &Ui, rect: Rect, state: &GameState, commands: &mut Vec<PlayerCommand>) {
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, DARK.caption);
    ui.painter().hline(
        rect.x_range(),
        rect.top() + 0.5,
        Stroke::new(1.0, DARK.border),
    );

    let button = |title, action, is_on| StatusButton {
        title,
        action,
        is_on,
    };
    let view = state.cameras.view();
    let panels = state.panels;
    // From the right edge towards the left.
    let groups = [
        vec![button("Menu", Action::PauseMenu, false)],
        vec![
            button(
                "Rendering time",
                Action::RenderingTime,
                panels.rendering_time,
            ),
            button("Train forces", Action::TrainForces, panels.train_forces),
            button(
                "Driving display",
                Action::DrivingDisplay,
                state.is_driving_display_open(),
            ),
        ],
        vec![
            button("Trackside", Action::TracksideView, view == View::Trackside),
            button("External", Action::ExternalView, view == View::External),
            button("Cab", Action::CabView, view == View::Cab),
        ],
    ];
    let mut right = rect.right() - PADDING_X;
    for group in &groups {
        for status_button in group {
            let left = show_status_button(ui, rect, right, status_button, state, commands);
            right = left - BUTTON_SPACING;
        }
        right -= GROUP_SPACING - BUTTON_SPACING;
    }

    let clock = state.clock_text();
    let left_center = rect.left_center() + vec2(PADDING_X, 0.5);
    show_text(ui, left_center, Align2::LEFT_CENTER, &clock, DARK.text);
    // The width of a fixed text, so that the next one does not follow the digits.
    let stop_left = left_center.x + text_width(ui, "00:00:00") + GROUP_SPACING;
    let stop_rect = Rect::from_min_max(
        pos2(stop_left, rect.top() + 1.0),
        pos2(right.max(stop_left), rect.bottom()),
    );
    show_text_within(ui, stop_rect, &describe_next_stop(state), DARK.text);
}

/// Returns its left edge.
fn show_status_button(
    ui: &Ui,
    bar: Rect,
    right: f32,
    button: &StatusButton,
    state: &GameState,
    commands: &mut Vec<PlayerCommand>,
) -> f32 {
    let key = match state.settings.key(button.action).map(key_label) {
        Some(label) if label == "Escape" => "Esc".to_owned(),
        label => label.unwrap_or_default(),
    };
    let title_width = text_width(ui, button.title);
    let width = 2.0 * BUTTON_PADDING + title_width + KEY_SPACING + text_width(ui, &key);
    let rect = Rect::from_min_size(
        pos2(right - width, bar.top() + 5.0),
        vec2(width, FIELD_HEIGHT),
    );
    let id = ui.make_persistent_id(button.title);
    let response = ui.interact(rect, id, Sense::click());
    let (fill, border) = if button.is_on {
        (DARK.hover, DARK.text)
    } else if response.hovered() {
        (DARK.hover, DARK.border)
    } else {
        (DARK.field, DARK.border)
    };
    let radius = CornerRadius::same(2);
    let border = Stroke::new(1.0, border);
    ui.painter()
        .rect(rect, radius, fill, border, StrokeKind::Inside);
    show_focus(ui, rect, &response, DARK.accent);
    let title_position = rect.left_center() + vec2(BUTTON_PADDING, 0.0);
    show_text(
        ui,
        title_position,
        Align2::LEFT_CENTER,
        button.title,
        DARK.text,
    );
    let key_position = title_position + vec2(title_width + KEY_SPACING, 0.0);
    show_text(ui, key_position, Align2::LEFT_CENTER, &key, DARK.muted);
    if response.clicked() {
        commands.push(PlayerCommand::Press(button.action));
    }
    rect.left()
}

fn describe_next_stop(state: &GameState) -> String {
    let simulation = &state.simulation;
    let Some((trip, train)) = simulation.trip.as_ref().zip(simulation.player_train()) else {
        return String::new();
    };
    let station_of = |stop: &PathPlatform| {
        simulation
            .world
            .track
            .platform(stop.platform)
            .map_or("?", |platform| platform.station.as_str())
    };
    // At the origin, the next stop says more than the place the train was put at.
    if let Some(assessment) = simulation
        .assess_stop()
        .filter(|assessment| assessment.stop_index > 0)
    {
        let station = station_of(&trip.stops[assessment.stop_index]);
        let distance = format_distance(assessment.distance_to_end.abs());
        let place = if assessment.distance_to_end >= 0.0 {
            "before"
        } else {
            "past"
        };
        return format!("Stopped at {station}, {distance} {place} the platform end");
    }
    match trip.next_stop(train.front_distance()) {
        Some(stop) => {
            let distance = format_distance(stop.end_distance - train.front_distance());
            format!("Next stop: {}, {distance}", station_of(stop))
        }
        None => "No more stops".to_owned(),
    }
}
