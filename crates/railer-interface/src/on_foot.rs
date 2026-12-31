//! On foot: a dot in the middle of the view, and what the key would do.

use egui::{
    Align2, Context, CornerRadius, Id, LayerId, Order, Rect, Stroke, StrokeKind, pos2, vec2,
};

use super::status_bar::key_text;
use super::{VIEW_MARGIN, show_fixed_area};
use railer_game::game::GameState;
use railer_play::actions::Action;
use railer_widgets::style::{DARK, heading_font};
use railer_widgets::widgets::show_text_in;

const DOT_RADIUS: f32 = 2.5;
const HEIGHT: f32 = 40.0;
const PADDING: f32 = 10.0;
const KEY_SIZE: f32 = 22.0;

pub fn show_on_foot(context: &Context, view: Rect, bottom: f32, state: &GameState) {
    if !state.is_on_foot() {
        return;
    }
    let dot = context.layer_painter(LayerId::new(Order::Background, Id::unique("on foot dot")));
    dot.circle(
        view.center(),
        DOT_RADIUS,
        DARK.text,
        Stroke::new(1.0, DARK.window),
    );
    let Some(hint) = state.foot_hint() else {
        return;
    };
    let key = key_text(state, Action::Interact);
    let text_width = dot
        .layout_no_wrap(hint.text.clone(), heading_font(), DARK.text)
        .size()
        .x;
    let size = vec2(text_width + KEY_SIZE + 3.0 * PADDING, HEIGHT);
    let left_top = pos2(
        (view.center().x - size.x / 2.0).round(),
        bottom - VIEW_MARGIN - HEIGHT,
    );
    let rect = Rect::from_min_size(left_top, size);
    show_fixed_area(context, "on foot", rect, |ui| {
        let border = Stroke::new(1.0, DARK.border);
        ui.painter().rect(
            rect,
            CornerRadius::ZERO,
            DARK.window,
            border,
            StrokeKind::Inside,
        );
        let key_rect = Rect::from_min_size(
            pos2(rect.left() + PADDING, rect.center().y - KEY_SIZE / 2.0),
            vec2(KEY_SIZE, KEY_SIZE),
        );
        ui.painter()
            .rect_stroke(key_rect, CornerRadius::ZERO, border, StrokeKind::Inside);
        let font = heading_font();
        let center = Align2::CENTER_CENTER;
        show_text_in(ui, key_rect.center(), center, &key, font.clone(), DARK.text);
        let text_left = pos2(key_rect.right() + PADDING, rect.center().y);
        show_text_in(
            ui,
            text_left,
            Align2::LEFT_CENTER,
            &hint.text,
            font,
            DARK.text,
        );
    });
}
