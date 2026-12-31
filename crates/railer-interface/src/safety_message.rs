//! Why the safety systems stopped the train, and how to start again. Mockup:
//! docs/ui-mockups/signal-passed.html.

use std::sync::Arc;

use egui::{Align2, Context, FontId, Galley, LayerId, Rect, Stroke, Ui, pos2, vec2};
use railer_sim::format::track::Signal;
use railer_sim::train::ON_SIGHT_SPEED;

use super::driving_display::format_distance;
use super::pause_menu::show_dialog;
use super::safety_alert::describe_reason;
use super::signals::{
    aspect_order, describe_signal, find_signal, show_signal_target, target_height,
};
use super::status_bar::key_text;
use railer_game::game::{GameState, PlayerCommand, Screen};
use railer_play::actions::Action;
use railer_play::safety_watch::{RepeatedPlace, SafetyStop, SeenSignal, StopReason};
use railer_widgets::style::{DARK, heading_font, text_font};
use railer_widgets::widgets::{
    ButtonKind, FIELD_HEIGHT, FOOTER_HEIGHT, PRIMARY_BUTTON_WIDTH, WINDOW_PADDING, show_button,
    show_text, show_text_in,
};

const WIDTH: f32 = 460.0;
const LINE_HEIGHT: f32 = 19.6;

const HAPPENED_PADDING_Y: f32 = 14.0;
const TARGET_WIDTH: f32 = 76.0;
const TARGET_SPACING: f32 = 16.0;
const TARGET_STEP: f32 = 20.0;
const REASON_SIZE: f32 = 18.0;
/// Of the reason, with the space below it.
const REASON_HEIGHT: f32 = 33.2;
const FACT_NAME_WIDTH: f32 = 140.0;
const FACT_SPACING: f32 = 4.0;

const STEPS_TOP: f32 = 34.6;
const STEP_HEIGHT: f32 = 26.0;
const STEP_TEXT_LEFT: f32 = 22.0;
const RESTART_BUTTON_WIDTH: f32 = 98.0;

struct Fact {
    name: &'static str,
    value: Arc<Galley>,
}

struct RestartStep {
    text: String,
    /// Empty when it is not done with a key.
    key: String,
}

pub fn show_safety_message(
    context: &Context,
    state: &GameState,
    commands: &mut Vec<PlayerCommand>,
) {
    let Some(stop) = state.simulation.safety_watch.last_stop() else {
        return;
    };
    let seen = match &stop.reason {
        StopReason::ClosedSignalPassed(seen)
        | StopReason::TooFastBeforeSignal(seen)
        | StopReason::NotAcknowledged(RepeatedPlace::Signal(seen)) => Some(seen),
        _ => None,
    };
    let track = &state.simulation.world.track;
    let shown_signal = seen.and_then(|seen| Some((find_signal(track, seen.signal)?, seen)));

    let text_left = if shown_signal.is_some() {
        TARGET_WIDTH + TARGET_SPACING
    } else {
        0.0
    };
    let value_width = WIDTH - 2.0 - 2.0 * WINDOW_PADDING - text_left - FACT_NAME_WIDTH;
    let painter = context.layer_painter(LayerId::background());
    let facts: Vec<Fact> = describe_facts(state, stop)
        .into_iter()
        .map(|(name, value)| Fact {
            name,
            value: painter.layout(value, text_font(), DARK.text, value_width),
        })
        .collect();
    let facts_height: f32 = facts
        .iter()
        .map(|fact| fact_height(fact) + FACT_SPACING)
        .sum();
    let signal_height = shown_signal.map_or(0.0, |(signal, _)| target_height(signal, TARGET_STEP));
    let happened_height =
        2.0 * HAPPENED_PADDING_Y + signal_height.max(REASON_HEIGHT + facts_height - FACT_SPACING);
    let steps = restart_steps(state, stop);
    let steps_height = STEPS_TOP + steps.len() as f32 * STEP_HEIGHT + WINDOW_PADDING;

    let heading = match stop.reason {
        StopReason::NotAcknowledged(_) => "Train stopped by the signal repetition",
        StopReason::Vigilance => "Train stopped by the vigilance device",
        StopReason::PowerLost => "Train stopped by a safety system",
        StopReason::EmergencyButton => "Train stopped by the emergency button",
        _ => "Train stopped by the speed control",
    };
    let size = vec2(WIDTH, happened_height + steps_height + FOOTER_HEIGHT);
    show_dialog(context, heading, size, |ui, content| {
        let happened = content.with_max_y(content.top() + happened_height);
        let happened = happened.shrink2(vec2(WINDOW_PADDING, HAPPENED_PADDING_Y));
        if let Some((signal, seen)) = shown_signal {
            show_target(ui, happened, signal, seen);
        }
        show_facts(
            ui,
            happened.with_min_x(happened.left() + text_left),
            stop,
            &facts,
        );
        let steps_top = content.top() + happened_height;
        show_steps(ui, content.with_min_y(steps_top), &steps);
        let can_restart = state.current_trip.is_some() && state.company.is_none();
        show_footer(ui, content, can_restart, commands);
    });
}

fn show_target(ui: &Ui, happened: Rect, signal: &Signal, seen: &SeenSignal) {
    let center = pos2(happened.left() + TARGET_WIDTH / 2.0, happened.center().y);
    // The time stands still behind the message: a flashing lamp is shown lit.
    show_signal_target(ui, center, TARGET_STEP, signal, &seen.aspect.lamps, 0.0);
}

fn show_facts(ui: &Ui, rect: Rect, stop: &SafetyStop, facts: &[Fact]) {
    show_text_in(
        ui,
        pos2(rect.left(), rect.top() + 12.6),
        Align2::LEFT_CENTER,
        describe_reason(stop),
        FontId::new(REASON_SIZE, heading_font().family),
        DARK.danger,
    );
    let mut top = rect.top() + REASON_HEIGHT;
    for fact in facts {
        let name_place = pos2(rect.left(), top + LINE_HEIGHT / 2.0);
        show_text(ui, name_place, Align2::LEFT_CENTER, fact.name, DARK.muted);
        let value_place = pos2(rect.left() + FACT_NAME_WIDTH, top + 0.5);
        ui.painter()
            .galley(value_place, Arc::clone(&fact.value), DARK.text);
        top += fact_height(fact) + FACT_SPACING;
    }
}

fn fact_height(fact: &Fact) -> f32 {
    fact.value.size().y.max(LINE_HEIGHT)
}

fn show_steps(ui: &Ui, rect: Rect, steps: &[RestartStep]) {
    let border = Stroke::new(1.0, DARK.border);
    ui.painter().hline(rect.x_range(), rect.top() + 0.5, border);
    let left = rect.left() + WINDOW_PADDING;
    show_text_in(
        ui,
        pos2(left, rect.top() + 11.0 + LINE_HEIGHT / 2.0),
        Align2::LEFT_CENTER,
        "To start again",
        heading_font(),
        DARK.text,
    );
    for (index, step) in steps.iter().enumerate() {
        let y = rect.top() + STEPS_TOP + (index as f32 + 0.5) * STEP_HEIGHT;
        let number = (index + 1).to_string();
        let number_place = pos2(left, y);
        show_text(ui, number_place, Align2::LEFT_CENTER, &number, DARK.muted);
        let text_place = pos2(left + STEP_TEXT_LEFT, y);
        show_text(ui, text_place, Align2::LEFT_CENTER, &step.text, DARK.text);
        let key_place = pos2(rect.right() - WINDOW_PADDING, y);
        show_text(ui, key_place, Align2::RIGHT_CENTER, &step.key, DARK.muted);
    }
}

fn show_footer(ui: &Ui, content: Rect, can_restart: bool, commands: &mut Vec<PlayerCommand>) {
    let footer_top = content.bottom() - FOOTER_HEIGHT;
    let border = Stroke::new(1.0, DARK.border);
    ui.painter()
        .hline(content.x_range(), footer_top + 0.5, border);
    let button = |right: f32, width: f32| {
        let top_left = pos2(right - width, footer_top + 11.0);
        Rect::from_min_size(top_left, vec2(width, FIELD_HEIGHT))
    };
    let resume = button(content.right() - WINDOW_PADDING, PRIMARY_BUTTON_WIDTH);
    let restart = button(resume.left() - 8.0, RESTART_BUTTON_WIDTH);
    let restart_kind = if can_restart {
        ButtonKind::Normal
    } else {
        ButtonKind::Disabled
    };
    if show_button(ui, restart, "restart", "Restart trip", restart_kind, &DARK) {
        commands.push(PlayerCommand::RestartTrip);
    }
    let primary = ButtonKind::Primary;
    if show_button(ui, resume, "continue", "Continue", primary, &DARK) {
        commands.push(PlayerCommand::ShowScreen(Screen::Driving));
    }
}

fn describe_facts(state: &GameState, stop: &SafetyStop) -> Vec<(&'static str, String)> {
    let simulation = &state.simulation;
    let stopped_distance = stop.stopped_distance.unwrap_or(stop.start_distance);
    let describe =
        |seen: &SeenSignal| describe_signal(&simulation.world.track, seen.signal, &seen.aspect);
    let stopped = |place: f64| {
        let side = if stopped_distance <= place {
            "before"
        } else {
            "past"
        };
        let distance = format_distance((stopped_distance - place).abs());
        ("Stopped", format!("{distance} {side} it"))
    };
    let speed = format!("{:.0} km/h", stop.kilometres_per_hour);
    let excess = format!("{speed}, {:.0} allowed", stop.permitted_kilometres_per_hour);
    match &stop.reason {
        StopReason::ClosedSignalPassed(seen) => vec![
            ("Signal", describe(seen)),
            ("Speed at the signal", speed),
            stopped(seen.distance),
        ],
        StopReason::TooFastBeforeSignal(seen) => vec![
            ("Speed", excess),
            ("Next signal", describe(seen)),
            stopped(seen.distance),
        ],
        StopReason::TooFastBeforeLimit {
            kilometres_per_hour,
            distance,
        } => vec![
            ("Speed", excess),
            ("Next limit", format!("{kilometres_per_hour:.0} km/h")),
            stopped(*distance),
        ],
        StopReason::AboveLimit => {
            let distance = format_distance((stopped_distance - stop.start_distance).max(0.0));
            vec![
                ("Speed", excess),
                ("Stopped", format!("{distance} farther")),
            ]
        }
        StopReason::Vigilance | StopReason::PowerLost | StopReason::EmergencyButton => {
            let distance = format_distance((stopped_distance - stop.start_distance).max(0.0));
            vec![("Speed", speed), ("Stopped", format!("{distance} farther"))]
        }
        StopReason::NotAcknowledged(place) => {
            let (place, distance) = match place {
                RepeatedPlace::Signal(seen) => (("Signal", describe(seen)), seen.distance),
                RepeatedPlace::SpeedAnnounced {
                    kilometres_per_hour,
                    distance,
                } => (
                    ("Sign", format!("{kilometres_per_hour} km/h announced")),
                    *distance,
                ),
            };
            let seconds = simulation.acknowledge_seconds.unwrap_or(0.0);
            vec![
                place,
                ("Time to answer", format!("{seconds:.0} s")),
                stopped(distance),
            ]
        }
    }
}

fn restart_steps(state: &GameState, stop: &SafetyStop) -> Vec<RestartStep> {
    let with_key = |text: &str, action: Action| RestartStep {
        text: text.to_owned(),
        key: key_text(state, action),
    };
    let without_key = |text: String| RestartStep {
        text,
        key: String::new(),
    };
    let mut steps = Vec::new();
    let is_not_acknowledged = matches!(stop.reason, StopReason::NotAcknowledged(_));
    if !is_not_acknowledged {
        let traction_key = key_text(state, Action::IncreaseTraction);
        let brake_key = key_text(state, Action::IncreaseElectricBrake);
        steps.push(RestartStep {
            text: "Power lever to 0".to_owned(),
            key: format!("{traction_key} or {brake_key}"),
        });
    }
    // The train may also be waiting for it after another reason to brake.
    let is_waiting_for_answer = state
        .simulation
        .player_train()
        .and_then(|train| train.signal_repetition())
        .is_some_and(|repetition| repetition.seconds_to_acknowledge.is_some());
    if is_not_acknowledged || is_waiting_for_answer {
        steps.push(with_key(
            "Acknowledge: press, then release",
            Action::Acknowledge,
        ));
    }
    if matches!(stop.reason, StopReason::ClosedSignalPassed(_)) {
        steps.push(with_key(
            "Press the chequered button (BP-FC)",
            Action::PassClosedSignal,
        ));
    }
    match stop.reason {
        StopReason::Vigilance => steps.push(with_key(
            "Press the vigilance pedal, at a stand",
            Action::Vigilance,
        )),
        StopReason::PowerLost => steps.push(with_key(
            "Give the safety system its supply again",
            Action::TrainSystems,
        )),
        StopReason::EmergencyButton => steps.push(with_key(
            "Release the emergency button",
            Action::TrainSystems,
        )),
        _ => {}
    }
    if !is_not_acknowledged {
        steps.push(with_key("Release the air brake", Action::ReleaseAirBrake));
    }
    let limit_ahead = |speed: f64| format!("{speed:.0} km/h at most from the next limit");
    steps.push(without_key(match &stop.reason {
        StopReason::ClosedSignalPassed(_) => {
            format!("On sight to the next signal, {ON_SIGHT_SPEED:.0} km/h at most")
        }
        StopReason::TooFastBeforeSignal(seen) if seen.aspect.stop.is_some() => {
            "Stop before the signal, wait until it opens".to_owned()
        }
        StopReason::TooFastBeforeSignal(_) => "Stay slow up to the signal, even open".to_owned(),
        StopReason::TooFastBeforeLimit {
            kilometres_per_hour,
            ..
        } => limit_ahead(*kilometres_per_hour),
        StopReason::AboveLimit => {
            format!("{:.0} km/h at most", stop.permitted_kilometres_per_hour)
        }
        StopReason::NotAcknowledged(RepeatedPlace::Signal(seen)) => aspect_order(&seen.aspect),
        StopReason::NotAcknowledged(RepeatedPlace::SpeedAnnounced {
            kilometres_per_hour,
            ..
        }) => limit_ahead(f64::from(*kilometres_per_hour)),
        StopReason::Vigilance => "Keep using the pedal as you drive".to_owned(),
        StopReason::PowerLost | StopReason::EmergencyButton => "Drive on".to_owned(),
    }));
    steps
}
