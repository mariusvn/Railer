//! What the safety systems ask of the driver, in every view. Mockup: docs/ui-mockups/driving.html.

use egui::{
    Align2, Color32, Context, CornerRadius, FontId, LayerId, Pos2, Rect, Sense, Stroke, StrokeKind,
    Ui, pos2, vec2,
};

use super::driving_display::limit_number;
use super::show_fixed_area;
use super::status_bar::{KEY_SPACING, key_text};
use railer_game::game::GameState;
use railer_play::actions::Action;
use railer_play::safety_watch::{RepeatedPlace, SafetyStop, StopReason};
use railer_widgets::style::{DARK, heading_font, text_font};
use railer_widgets::widgets::{FIELD_HEIGHT, show_text, text_width};

const HEIGHT: f32 = 44.0;
const DISTANCE_TO_EDGE: f32 = 16.0;
/// Border included.
const PADDING: f32 = 15.0;
const SPACING: f32 = 14.0;
const TITLE_SIZE: f32 = 18.0;
const BUTTON_WIDTH: f32 = 156.0;
const TIME_LEFT_HEIGHT: f32 = 3.0;

struct Alert {
    title: String,
    /// Empty for none.
    text: String,
    color: Color32,
    has_acknowledge_button: bool,
    /// Before the emergency braking, from 0 to 1.
    time_left: Option<f64>,
}

/// `bottom` is that of the 3D view. Returns where the alert is, if there is one, and whether the
/// mouse holds its acknowledge button down.
pub fn show_safety_alert(
    context: &Context,
    bottom: f32,
    state: &GameState,
) -> Option<(Rect, bool)> {
    let alert = current_alert(state)?;
    let painter = context.layer_painter(LayerId::background());
    let title_font = FontId::new(TITLE_SIZE, heading_font().family);
    let title = painter.layout_no_wrap(alert.title, title_font, alert.color);
    let text = painter.layout_no_wrap(alert.text, text_font(), DARK.text);
    let mut width = 2.0 * PADDING + title.size().x;
    if !text.is_empty() {
        width += SPACING + text.size().x;
    }
    if alert.has_acknowledge_button {
        width += SPACING + BUTTON_WIDTH;
    }
    let center = pos2(
        context.content_rect().center().x,
        bottom - DISTANCE_TO_EDGE - HEIGHT / 2.0,
    );
    let size = vec2(width, HEIGHT);
    let rect = Rect::from_min_size((center - size / 2.0).round(), size.round());

    let mut is_button_down = false;
    show_fixed_area(context, "safety alert", rect, |ui| {
        let border = Stroke::new(1.0, alert.color);
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::ZERO,
            DARK.window,
            border,
            StrokeKind::Inside,
        );
        if let Some(share) = alert.time_left {
            let inside = rect.shrink(1.0);
            let size = vec2(inside.width() * share as f32, TIME_LEFT_HEIGHT);
            let bar = Rect::from_min_size(inside.left_bottom() - vec2(0.0, TIME_LEFT_HEIGHT), size);
            painter.rect_filled(bar, CornerRadius::ZERO, alert.color);
        }
        let mut left = rect.left() + PADDING;
        for galley in [title, text] {
            if galley.is_empty() {
                continue;
            }
            let width = galley.size().x;
            let position = pos2(left, rect.center().y - galley.size().y / 2.0);
            painter.galley(position, galley, DARK.text);
            left += width + SPACING;
        }
        if alert.has_acknowledge_button {
            let button_center = pos2(left + BUTTON_WIDTH / 2.0, rect.center().y);
            is_button_down = show_acknowledge_button(ui, button_center, state);
        }
    });
    Some((rect, is_button_down))
}

/// Pressed, then released: only the release counts.
fn show_acknowledge_button(ui: &Ui, center: Pos2, state: &GameState) -> bool {
    let rect = Rect::from_center_size(center, vec2(BUTTON_WIDTH, FIELD_HEIGHT));
    let response = ui.interact(rect, ui.make_persistent_id("acknowledge"), Sense::click());
    let is_down = response.is_pointer_button_down_on();
    let train = state.simulation.player_train();
    let is_held = is_down || train.is_some_and(|train| train.controls().acknowledge);
    let (fill, border) = if is_held {
        (DARK.hover, DARK.text)
    } else if response.hovered() {
        (DARK.hover, DARK.border)
    } else {
        (DARK.field, DARK.border)
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(2),
        fill,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let title = if is_held { "Release" } else { "Acknowledge" };
    let key = key_text(state, Action::Acknowledge);
    let title_width = text_width(ui, title);
    let left = center.x - (title_width + KEY_SPACING + text_width(ui, &key)) / 2.0;
    let title_place = pos2(left, center.y);
    show_text(ui, title_place, Align2::LEFT_CENTER, title, DARK.text);
    let key_place = title_place + vec2(title_width + KEY_SPACING, 0.0);
    show_text(ui, key_place, Align2::LEFT_CENTER, &key, DARK.muted);
    is_down
}

fn current_alert(state: &GameState) -> Option<Alert> {
    let simulation = &state.simulation;
    let train = simulation.player_train()?;
    let seconds_to_acknowledge = train
        .signal_repetition()
        .and_then(|repetition| repetition.seconds_to_acknowledge);
    if train.is_stopped_by_safety_systems() {
        return Some(Alert {
            title: "Emergency braking".to_owned(),
            text: simulation
                .safety_watch
                .last_stop()
                .map_or_else(String::new, |stop| describe_reason(stop).to_owned()),
            color: DARK.danger,
            has_acknowledge_button: seconds_to_acknowledge.is_some(),
            time_left: None,
        });
    }
    if let Some(seconds) = seconds_to_acknowledge {
        let title = match simulation.safety_watch.last_repeated() {
            Some(RepeatedPlace::Signal(seen)) => format!("{} passed", seen.aspect.name),
            Some(RepeatedPlace::SpeedAnnounced {
                kilometres_per_hour,
                ..
            }) => format!("{kilometres_per_hour} km/h announced"),
            None => "Signal passed".to_owned(),
        };
        return Some(Alert {
            title,
            text: String::new(),
            color: DARK.warning,
            has_acknowledge_button: true,
            time_left: simulation.acknowledge_seconds.map(|total| seconds / total),
        });
    }
    let allowed = simulation.allowed_speed()?;
    let speed = train.speed().abs() * 3.6;
    let is_alarm_on = train
        .speed_control()
        .is_some_and(|speed_control| speed_control.is_alarm_on);
    let (title, color) = if is_alarm_on {
        ("Too fast", DARK.danger)
    } else if speed > allowed.kilometres_per_hour + 1.0 {
        ("Slow down", DARK.warning)
    } else {
        return None;
    };
    Some(Alert {
        title: title.to_owned(),
        text: format!(
            "{speed:.0} km/h, limit {}",
            limit_number(allowed.kilometres_per_hour)
        ),
        color,
        has_acknowledge_button: false,
        time_left: None,
    })
}

pub fn describe_reason(stop: &SafetyStop) -> &'static str {
    match &stop.reason {
        StopReason::ClosedSignalPassed(_) => "Closed signal passed",
        StopReason::TooFastBeforeSignal(seen) if seen.aspect.stop.is_some() => {
            "Too fast before a closed signal"
        }
        // It opened after the train had passed the one that announced it.
        StopReason::TooFastBeforeSignal(_) => "Too fast before a signal announced closed",
        StopReason::TooFastBeforeLimit { .. } => "Too fast before a lower limit",
        StopReason::AboveLimit => "Above the speed limit",
        StopReason::NotAcknowledged(_) => "Signal not acknowledged",
        StopReason::Vigilance => "Vigilance pedal not used in time",
        StopReason::PowerLost => "Safety system lost its supply",
        StopReason::EmergencyButton => "Emergency button pressed",
    }
}
