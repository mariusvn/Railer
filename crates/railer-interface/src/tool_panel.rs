//! The panels opened over the 3D view: a title, a cross to close them, and what they show.

use egui::{
    Align2, Area, Context, CornerRadius, Frame, Id, Margin, Pos2, Rect, ScrollArea, Stroke, Ui,
    Vec2, vec2,
};

use railer_widgets::style::{DARK, heading_font};
use railer_widgets::widgets::{ButtonKind, allocate_row, show_button, show_text_in};

pub const PANEL_WIDTH: f32 = 400.0;
const HEADER_HEIGHT: f32 = 28.0;

/// Returns false when the player closed the panel.
pub fn show_tool_panel(
    context: &Context,
    title: &str,
    width: f32,
    top_right: Pos2,
    largest_height: f32,
    add_to_header: impl FnOnce(&mut Ui, Rect),
    add_contents: impl FnOnce(&mut Ui),
) -> bool {
    let mut is_open = true;
    Area::new(Id::unique(("tool panel", title)))
        .fixed_pos(top_right - vec2(width, 0.0))
        .default_size(vec2(width, largest_height))
        .fade_in(false)
        .show(context, |ui| {
            Frame::new()
                .fill(DARK.window)
                .stroke(Stroke::new(1.0, DARK.border))
                .show(ui, |ui| {
                    ui.set_width(width - 2.0);
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    is_open = !show_header(ui, title, add_to_header);
                    ScrollArea::vertical()
                        .max_height((largest_height - HEADER_HEIGHT - 2.0).max(0.0))
                        .show(ui, add_contents);
                });
        });
    is_open
}

/// A part of the panel, below a line.
pub fn show_section(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    let border = allocate_row(ui, 1.0);
    ui.painter()
        .rect_filled(border, CornerRadius::ZERO, DARK.border);
    Frame::new()
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        });
}

/// Returns true when the cross is clicked. `add_to_header` gets what is left of the cross.
fn show_header(ui: &mut Ui, title: &str, add_to_header: impl FnOnce(&mut Ui, Rect)) -> bool {
    let row = allocate_row(ui, HEADER_HEIGHT);
    ui.painter()
        .rect_filled(row, CornerRadius::ZERO, DARK.caption);
    let position = row.left_center() + vec2(10.0, 0.0);
    show_text_in(
        ui,
        position,
        Align2::LEFT_CENTER,
        title,
        heading_font(),
        DARK.text,
    );
    let cross = Rect::from_min_size(
        row.right_top() - vec2(HEADER_HEIGHT, 0.0),
        Vec2::splat(HEADER_HEIGHT),
    );
    add_to_header(ui, row.with_max_x(cross.left()));
    show_button(ui, cross, "close", "×", ButtonKind::Bare, &DARK)
}
