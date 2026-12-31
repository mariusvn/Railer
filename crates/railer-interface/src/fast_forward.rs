//! Says that time runs fast, then why it stopped.

use egui::{
    Align2, Context, CornerRadius, Id, LayerId, Order, Rect, Stroke, StrokeKind, pos2, vec2,
};

use super::status_bar::key_text;
use super::{VIEW_MARGIN, show_fixed_area};
use railer_game::game::GameState;
use railer_play::actions::Action;
use railer_widgets::style::{DARK, heading_font};
use railer_widgets::widgets::{show_text, show_text_in};

const WIDTH: f32 = 260.0;
const LINE_HEIGHT: f32 = 20.0;
const PADDING: f32 = 10.0;

/// `top` is that of the 3D view.
pub fn show_fast_forward(context: &Context, top: f32, state: &GameState) {
    if state.company.is_some() {
        return;
    }
    let simulation = &state.simulation;
    let (title, hint) = if simulation.is_fast_forwarding() {
        let key = key_text(state, Action::FastForward);
        (
            format!("Fast forward  {}", state.clock_text()),
            Some(format!("Press {key} to stop")),
        )
    } else if let Some(reason) = simulation.recent_fast_forward_stop_reason() {
        (reason.to_owned(), None)
    } else {
        return;
    };
    let line_count = if hint.is_some() { 2.0 } else { 1.0 };
    let size = vec2(WIDTH, line_count * LINE_HEIGHT + 2.0 * PADDING);
    let left_top = pos2(
        (context.content_rect().center().x - WIDTH / 2.0).round(),
        top + VIEW_MARGIN,
    );
    let rect = Rect::from_min_size(left_top, size);
    show_fixed_area(context, "fast forward", rect, |ui| {
        ui.painter().rect(
            rect,
            CornerRadius::ZERO,
            DARK.window,
            Stroke::new(1.0, DARK.border),
            StrokeKind::Inside,
        );
        let mut line = pos2(rect.center().x, rect.top() + PADDING + LINE_HEIGHT / 2.0);
        let anchor = Align2::CENTER_CENTER;
        show_text_in(ui, line, anchor, &title, heading_font(), DARK.text);
        if let Some(hint) = &hint {
            line.y += LINE_HEIGHT;
            show_text(ui, line, anchor, hint, DARK.muted);
        }
    });
    // The map may be open under it.
    context.move_to_top(LayerId::new(Order::Middle, Id::unique("fast forward")));
}
