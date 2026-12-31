//! The notices about trips, and what several screens share about them.

use egui::{Context, CornerRadius, FontId, LayerId, Rect, Stroke, StrokeKind, Ui, pos2, vec2};
use railer_sim::format::track::Platform;

use super::show_fixed_area;
use super::status_bar::key_text;
use super::traffic_map::train_before_player;
use railer_game::game::{GameState, PlayerCommand};
use railer_play::actions::Action;
use railer_play::trip_request::format_clock_time;
use railer_widgets::style::{DARK, heading_font, text_font};
use railer_widgets::widgets::{ButtonKind, FIELD_HEIGHT, show_button, text_width};

const BUTTON_PADDING: f32 = 14.0;
const KEY_MARGIN: f32 = 8.0;
const KEY_OPACITY: f32 = 0.75;

const NOTICE_HEIGHT: f32 = 44.0;
const DISTANCE_TO_EDGE: f32 = 16.0;
/// Border included.
const NOTICE_PADDING: f32 = 15.0;
const NOTICE_SPACING: f32 = 14.0;
const NOTICE_TITLE_SIZE: f32 = 18.0;

/// Metres per second, above which the train is moving.
pub const MOVING_SPEED: f64 = 0.01;
/// Metres per second, under which the simulation is asked what the buffers touch.
pub const CRAWLING_SPEED: f64 = 0.5;

/// `1bis` on the signs reads `1 bis` here.
pub fn track_name(track: &str) -> String {
    track.replace("bis", " bis")
}

/// Such as `08:59`.
pub fn short_time(seconds_since_midnight: f64) -> String {
    let mut time = format_clock_time(seconds_since_midnight);
    time.truncate(5);
    time
}

/// The platform of the last stop of the trip, when the train stands there.
pub fn arrived_platform(state: &GameState) -> Option<&Platform> {
    let simulation = &state.simulation;
    let assessment = simulation.assess_stop()?;
    let stops = &simulation.trip()?.stops;
    if assessment.stop_index + 1 != stops.len() {
        return None;
    }
    simulation
        .world
        .track
        .platform(stops[assessment.stop_index].platform)
}

/// Such as `4 Eaos wagons ahead`, for the train that the buffers touch.
pub fn touched_train(state: &GameState) -> Option<String> {
    let simulation = &state.simulation;
    let id = simulation.coupling_candidate()?;
    let side = if simulation.is_touching_ahead() {
        "ahead"
    } else {
        "behind"
    };
    Some(format!("{} {side}", simulation.describe_train(id)))
}

/// At the place of the safety alerts, which come first. `bottom` is that of the 3D view. Returns
/// where the notice is, if there is one.
pub fn show_trip_notice(
    context: &Context,
    bottom: f32,
    state: &GameState,
    commands: &mut Vec<PlayerCommand>,
) -> Option<Rect> {
    // A company has no timetable nor fast forward: only the buffers tell something.
    let has_company = state.company.is_some();
    if !has_company {
        state.current_trip.as_ref()?;
    }
    let simulation = &state.simulation;
    let train = simulation.player_train()?;
    let arrived = arrived_platform(state).filter(|_| !state.panels.traffic_map);
    let arrived_at = simulation
        .arrived_siding()
        .filter(|_| !state.panels.traffic_map);
    // A shunting trip that is over waits for nothing.
    let is_waiting = !has_company
        && train.speed().abs() < MOVING_SPEED
        && !simulation.may_depart()
        && simulation.arrived_siding().is_none();
    // Fast forward says what it does itself.
    let train_before = (train.speed().abs() < MOVING_SPEED && !simulation.is_fast_forwarding())
        .then(|| train_before_player(simulation))
        .flatten();
    let touched = (!state.panels.shunting && train.speed().abs() < CRAWLING_SPEED)
        .then(|| touched_train(state))
        .flatten();
    let (title, text, color, button, key, command) = if !is_waiting && let Some(touched) = touched {
        (
            "Buffers touching".to_owned(),
            touched,
            DARK.text,
            "Couple",
            key_text(state, Action::Couple),
            PlayerCommand::Press(Action::Couple),
        )
    } else if is_waiting {
        // The platform under the train, for the name of its track.
        let track = simulation.trip().and_then(|trip| {
            let stop = trip.assess_stop(train.rear_distance(), train.front_distance())?;
            let platform = trip.stops.get(stop.stop_index)?.platform;
            simulation.world.track.platform(platform)
        });
        let way = track.map_or_else(String::new, |platform| {
            format!(" of track {}", track_name(&platform.track))
        });
        (
            "Wait at the platform".to_owned(),
            train_before.unwrap_or_else(|| format!("Another train holds the way out{way}")),
            DARK.warning,
            "Cancel trip",
            String::new(),
            PlayerCommand::CancelTrip,
        )
    } else if has_company {
        return None;
    } else if let Some(train_before) = train_before {
        (
            "Signal closed".to_owned(),
            train_before,
            DARK.warning,
            "Fast forward",
            key_text(state, Action::FastForward),
            PlayerCommand::Press(Action::FastForward),
        )
    } else if let Some(place) = arrived_at {
        (
            format!("Arrived at {place}"),
            String::new(),
            DARK.text,
            "Map",
            key_text(state, Action::TrafficMap),
            PlayerCommand::Press(Action::TrafficMap),
        )
    } else {
        (
            format!("Arrived at {}", arrived?.station),
            String::new(),
            DARK.text,
            "Contracts",
            key_text(state, Action::TrafficMap),
            PlayerCommand::Press(Action::TrafficMap),
        )
    };

    let painter = context.layer_painter(LayerId::background());
    let title_font = FontId::new(NOTICE_TITLE_SIZE, heading_font().family);
    let title = painter.layout_no_wrap(title, title_font, color);
    let text = painter.layout_no_wrap(text, text_font(), DARK.text);
    let measure = |text: &str| {
        painter
            .layout_no_wrap(text.to_owned(), text_font(), DARK.text)
            .size()
            .x
    };
    let mut button_width = 2.0 * BUTTON_PADDING + measure(button);
    if !key.is_empty() {
        button_width += KEY_MARGIN + measure(&key);
    }
    let mut width = 2.0 * NOTICE_PADDING + title.size().x + NOTICE_SPACING + button_width;
    if !text.is_empty() {
        width += NOTICE_SPACING + text.size().x;
    }
    let center = pos2(
        context.content_rect().center().x,
        bottom - DISTANCE_TO_EDGE - NOTICE_HEIGHT / 2.0,
    );
    let size = vec2(width, NOTICE_HEIGHT);
    let rect = Rect::from_min_size((center - size / 2.0).round(), size.round());

    let mut is_clicked = false;
    show_fixed_area(context, "trip notice", rect, |ui| {
        let border = if color == DARK.warning {
            DARK.warning
        } else {
            DARK.border
        };
        ui.painter().rect(
            rect,
            CornerRadius::ZERO,
            DARK.window,
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        let mut left = rect.left() + NOTICE_PADDING;
        for galley in [title, text] {
            if galley.is_empty() {
                continue;
            }
            let width = galley.size().x;
            let position = pos2(left, rect.center().y - galley.size().y / 2.0);
            ui.painter().galley(position, galley, DARK.text);
            left += width + NOTICE_SPACING;
        }
        let button_rect = Rect::from_min_size(
            pos2(left, rect.center().y - FIELD_HEIGHT / 2.0),
            vec2(button_width, FIELD_HEIGHT),
        );
        is_clicked = show_keyed_button(ui, button_rect, button, &key, ButtonKind::Normal);
    });
    if is_clicked {
        commands.push(command);
    }
    Some(rect)
}

pub fn keyed_button_width(ui: &Ui, title: &str, key: &str) -> f32 {
    2.0 * BUTTON_PADDING + text_width(ui, title) + KEY_MARGIN + text_width(ui, key)
}

/// A button with the key that does the same, fainter. `key` may be empty.
pub fn show_keyed_button(ui: &Ui, rect: Rect, title: &str, key: &str, kind: ButtonKind) -> bool {
    let is_clicked = show_button(ui, rect, title, "", kind, &DARK);
    let (color, font) = match kind {
        ButtonKind::Primary => (DARK.on_accent, heading_font()),
        ButtonKind::Disabled => (DARK.muted, text_font()),
        ButtonKind::Normal | ButtonKind::Bare => (DARK.text, text_font()),
    };
    let galley = |text: &str, color| {
        ui.painter()
            .layout_no_wrap(text.to_owned(), font.clone(), color)
    };
    let title = galley(title, color);
    let key = (!key.is_empty()).then(|| galley(key, color.gamma_multiply(KEY_OPACITY)));
    let key_width = key.as_ref().map_or(0.0, |key| KEY_MARGIN + key.size().x);
    let left = rect.center().x - (title.size().x + key_width) / 2.0;
    let top = rect.center().y - title.size().y / 2.0;
    let key_left = left + title.size().x + KEY_MARGIN;
    ui.painter().galley(pos2(left, top), title, color);
    if let Some(key) = key {
        ui.painter().galley(pos2(key_left, top), key, color);
    }
    is_clicked
}
