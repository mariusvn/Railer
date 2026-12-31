//! Clock, next stop, views and panels, at the bottom of the driving screen. Mockup:
//! docs/ui-mockups/driving.html.

use egui::{Align2, CornerRadius, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use railer_sim::mission::{Mission, MissionKind};
use railer_sim::track::PathPlatform;

use super::career_panel::contract_colour;
use super::contract_report::cause_text;
use super::driving_display::format_distance;
use super::money_text;
use super::next_trip::{arrived_platform, short_time, track_name};
use railer_game::game::{GameState, PlayerCommand};
use railer_play::actions::{Action, key_label};
use railer_play::cameras::View;
use railer_widgets::style::DARK;
use railer_widgets::widgets::{FIELD_HEIGHT, show_focus, show_text, show_text_within, text_width};

pub const STATUS_BAR_HEIGHT: f32 = 37.0;
pub const PADDING_X: f32 = 14.0;
const BUTTON_PADDING: f32 = 15.0;
pub const KEY_SPACING: f32 = 6.0;
const BUTTON_SPACING: f32 = 4.0;
pub const GROUP_SPACING: f32 = 20.0;

struct StatusButton {
    title: &'static str,
    action: Action,
    is_on: bool,
}

/// What `show_key_button` returns.
pub struct ShownButton {
    pub is_clicked: bool,
    /// Of the next button towards the left, in the same group.
    pub next_right: f32,
}

pub fn show_bar_background(ui: &Ui, rect: Rect) {
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, DARK.caption);
    ui.painter().hline(
        rect.x_range(),
        rect.top() + 0.5,
        Stroke::new(1.0, DARK.border),
    );
}

pub fn show_status_bar(ui: &Ui, rect: Rect, state: &GameState, commands: &mut Vec<PlayerCommand>) {
    show_bar_background(ui, rect);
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
            button("Debug panel", Action::RenderingTime, panels.rendering_time),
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
            let StatusButton {
                title,
                action,
                is_on,
            } = *status_button;
            let key = key_text(state, action);
            let shown = show_key_button(ui, rect, right, title, &key, is_on);
            if shown.is_clicked {
                commands.push(PlayerCommand::Press(action));
            }
            right = shown.next_right;
        }
        right -= GROUP_SPACING - BUTTON_SPACING;
    }

    if let Some(company) = &state.company {
        let money = money_text(company.money);
        let position = pos2(right, rect.center().y + 0.5);
        show_text(ui, position, Align2::RIGHT_CENTER, &money, DARK.text);
        right -= text_width(ui, &money) + GROUP_SPACING;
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
    if state.company.is_some() {
        show_contract(ui, stop_rect, state);
        return;
    }
    if state.simulation.player_train().is_none() {
        show_text_within(ui, stop_rect, "Choose a contract on the map", DARK.text);
        return;
    }
    let missions = &state.simulation.missions;
    // A free trip says less than the next stop.
    let shown_mission = missions
        .current
        .as_ref()
        .filter(|mission| !matches!(mission.kind, MissionKind::Free));
    match shown_mission {
        Some(mission) => show_mission(ui, stop_rect, mission, state),
        None => {
            show_text_within(ui, stop_rect, &describe_next_stop(state), DARK.text);
        }
    }
}

/// What is to be done now for the first contract of a company.
fn show_contract(ui: &Ui, rect: Rect, state: &GameState) {
    let simulation = &state.simulation;
    let accepted = &simulation.contracts.accepted;
    let mut left = rect.left();
    let show = |left: &mut f32, text: &str, colour| {
        let rest = rect.with_min_x(left.min(rect.right()));
        *left = show_text_within(ui, rest, text, colour).right() + GROUP_SPACING;
    };
    // First, so that it is never cut.
    if let Some((_, loss)) = simulation.recent_losses().first() {
        let percent = (loss.share * 100.0).max(1.0);
        let text = format!("-{percent:.0} %  {}", cause_text(loss.cause));
        show(&mut left, &text, DARK.danger);
    }
    let Some(contract) = accepted.first() else {
        let key = key_text(state, Action::TrafficMap);
        show(
            &mut left,
            &format!("Choose a contract on the map ({key})"),
            DARK.text,
        );
        return;
    };
    let chip = Rect::from_center_size(pos2(left + 5.0, rect.center().y), vec2(10.0, 10.0));
    ui.painter()
        .rect_filled(chip, CornerRadius::ZERO, contract_colour(0));
    left += 10.0 + KEY_SPACING;
    show(
        &mut left,
        &simulation.contract_instruction(contract.id),
        DARK.text,
    );
    let condition = format!("{:.0} %", contract.condition.share * 100.0);
    show(&mut left, &condition, DARK.text);
    if accepted.len() > 1 {
        show(
            &mut left,
            &format!("+{} more", accepted.len() - 1),
            DARK.muted,
        );
    }
}

/// The mission and its present task.
fn show_mission(ui: &Ui, rect: Rect, mission: &Mission, state: &GameState) {
    let simulation = &state.simulation;
    let departure = mission
        .departure_seconds
        .filter(|&departure| state.trip_seconds() < departure)
        .map(short_time);
    let title = match &departure {
        Some(departure) => format!("Mission: {}, departs {departure}", mission.title),
        None => format!("Mission: {}", mission.title),
    };
    let Some(task) = simulation.missions.task_of(&simulation.world, mission.id) else {
        show_text_within(ui, rect, &title, DARK.text);
        return;
    };
    let mut instruction = task.instruction;
    if simulation.shunting_destination().is_some() || simulation.arrived_siding().is_some() {
        // More precise than the task: the siding and the metres left.
        if instruction == "Shunting" {
            instruction = describe_next_stop(state);
        }
    } else if let Some((trip, train)) = simulation.trip().zip(simulation.player_train())
        && let Some(stop) = trip.next_stop(train.front_distance())
        && let Some(platform) = simulation.world.track.platform(stop.platform)
        && instruction == format!("Next stop: {}", platform.station)
    {
        let distance = format_distance(stop.end_distance - train.front_distance());
        instruction = format!("{instruction}, {distance}");
    }
    if let Some(planned) = task.planned_seconds {
        instruction = format!("{instruction}, planned {}", short_time(planned));
    }
    let late_minutes = (task.late_seconds / 60.0).floor();
    let late = if late_minutes >= 1.0 {
        format!("{late_minutes:.0} min late")
    } else {
        String::new()
    };

    let contract_count = simulation.missions.accepted().count();
    let contracts = if contract_count > 1 {
        format!("{contract_count} contracts")
    } else {
        String::new()
    };
    let contracts_width = if contracts.is_empty() {
        0.0
    } else {
        text_width(ui, &contracts) + GROUP_SPACING
    };

    // What to do now comes first: the title gives way when both do not fit.
    let task_width =
        contracts_width + text_width(ui, &instruction) + KEY_SPACING + text_width(ui, &late);
    let short_title =
        departure.map_or_else(String::new, |departure| format!("Departs {departure}"));
    let title = [title, short_title]
        .into_iter()
        .find(|title| text_width(ui, title) + GROUP_SPACING + task_width <= rect.width())
        .unwrap_or_default();
    let mut left = rect.left();
    if !title.is_empty() {
        left = show_text_within(ui, rect, &title, DARK.text).right() + GROUP_SPACING;
    }
    if !contracts.is_empty() {
        let rest = rect.with_min_x(left.min(rect.right()));
        left = show_text_within(ui, rest, &contracts, DARK.muted).right() + GROUP_SPACING;
    }
    let rest = rect.with_min_x(left.min(rect.right()));
    let shown = show_text_within(ui, rest, &instruction, DARK.text);
    if !late.is_empty() {
        let rest = rect.with_min_x((shown.right() + KEY_SPACING).min(rect.right()));
        show_text_within(ui, rest, &late, DARK.warning);
    }
}

/// The key that does this action, as short as the bar needs.
pub fn key_text(state: &GameState, action: Action) -> String {
    match state.settings.key(action).map(key_label) {
        Some(label) if label == "Escape" => "Esc".to_owned(),
        label => label.unwrap_or_default(),
    }
}

/// `right` is where the button ends.
pub fn show_key_button(
    ui: &Ui,
    bar: Rect,
    right: f32,
    title: &str,
    key: &str,
    is_on: bool,
) -> ShownButton {
    let title_width = text_width(ui, title);
    let width = 2.0 * BUTTON_PADDING + title_width + KEY_SPACING + text_width(ui, key);
    let rect = Rect::from_min_size(
        pos2(right - width, bar.top() + 5.0),
        vec2(width, FIELD_HEIGHT),
    );
    let id = ui.make_persistent_id(title);
    let response = ui.interact(rect, id, Sense::click());
    let (fill, border) = if is_on {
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
    show_text(ui, title_position, Align2::LEFT_CENTER, title, DARK.text);
    let key_position = title_position + vec2(title_width + KEY_SPACING, 0.0);
    show_text(ui, key_position, Align2::LEFT_CENTER, key, DARK.muted);
    ShownButton {
        is_clicked: response.clicked(),
        next_right: rect.left() - BUTTON_SPACING,
    }
}

fn describe_next_stop(state: &GameState) -> String {
    if let Some(platform) = arrived_platform(state) {
        let track = track_name(&platform.track);
        return format!("Trip over: {}, track {track}", platform.station);
    }
    let simulation = &state.simulation;
    if let Some(siding) = simulation.arrived_siding() {
        return format!("Trip over: {siding}");
    }
    if let Some((siding, distance_left)) = simulation.shunting_destination() {
        let distance = format_distance(distance_left.max(0.0));
        return format!("Next stop: {siding}, {distance}");
    }
    let Some((trip, train)) = simulation.trip().zip(simulation.player_train()) else {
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
        return format!("Stopped at {station}, {distance} {place} the stopping point");
    }
    match trip.next_stop(train.front_distance()) {
        Some(stop) => {
            let distance = format_distance(stop.end_distance - train.front_distance());
            format!("Next stop: {}, {distance}", station_of(stop))
        }
        None => "No more stops".to_owned(),
    }
}
