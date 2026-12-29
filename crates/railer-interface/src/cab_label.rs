//! Name and state of the cab control under the pointer. Mockup: docs/ui-mockups/cab-tooltip.html.

use egui::{
    Align2, Color32, Context, CornerRadius, CursorIcon, Id, LayerId, Order, Rect, Stroke,
    StrokeKind, pos2, vec2,
};

use super::VIEW_MARGIN;
use railer_game::cab::PartKind;
use railer_game::game::GameState;
use railer_widgets::style::{DARK, text_font};
use railer_widgets::widgets::FIELD_HEIGHT;

const PADDING: f32 = 10.0;
const DISTANCE_TO_PART: f32 = 8.0;

/// Stays inside `view`, the part of the screen that no panel covers.
pub fn show_cab_label(context: &Context, view: Rect, state: &GameState) {
    let screen = context.content_rect();
    let Some(label) = state.cab_label(screen.width() / screen.height()) else {
        return;
    };
    context.set_cursor_icon(match label.kind {
        PartKind::Lever if label.is_held => CursorIcon::Grabbing,
        PartKind::Lever => CursorIcon::Grab,
        PartKind::Button => CursorIcon::PointingHand,
        PartKind::Gauge | PartKind::Lamp | PartKind::Screen => CursorIcon::Default,
    });

    // Painted without an area, behind the panels: the pointer has to go through the label.
    let painter = context.layer_painter(LayerId::new(Order::Background, Id::unique("cab label")));
    let layout = |text: String, color: Color32| painter.layout_no_wrap(text, text_font(), color);
    let title = layout(label.title.to_owned(), DARK.muted);
    let has_state = !label.state.is_empty();
    let value = layout(label.state, DARK.text);
    let value_width = if has_state {
        PADDING + value.size().x
    } else {
        0.0
    };
    let size = vec2(2.0 * PADDING + title.size().x + value_width, FIELD_HEIGHT);

    let part_top = pos2(
        screen.left() + label.place.x * screen.width(),
        screen.top() + label.place.y * screen.height(),
    );
    let room = view.shrink(VIEW_MARGIN);
    let left = (part_top.x - size.x / 2.0)
        .min(room.right() - size.x)
        .max(room.left());
    let top = (part_top.y - DISTANCE_TO_PART - size.y)
        .min(room.bottom() - size.y)
        .max(room.top());
    let rect = Rect::from_min_size(pos2(left, top).round(), size.round());
    let border = if label.is_held {
        DARK.text
    } else {
        DARK.border
    };
    painter.rect(
        rect,
        CornerRadius::same(2),
        DARK.window,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let title_place = Align2::LEFT_CENTER
        .align_size_within_rect(title.size(), rect.shrink2(vec2(PADDING, 0.0)))
        .min;
    let value_place = Align2::RIGHT_CENTER
        .align_size_within_rect(value.size(), rect.shrink2(vec2(PADDING, 0.0)))
        .min;
    painter.galley(title_place, title, DARK.muted);
    painter.galley(value_place, value, DARK.text);
}
