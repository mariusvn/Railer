//! Pieces shared by the screens, with the look of docs/ui-mockups/style.css.

use egui::{
    Align, Align2, Button, Color32, ComboBox, CornerRadius, FontId, Layout, Pos2, Rect, Response,
    Sense, Shadow, Slider, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};

use super::style::{DESKTOP, Palette, WINDOW_BORDER, heading_font, text_font};

/// Of the buttons, lists and fields.
pub const FIELD_HEIGHT: f32 = 28.0;
pub const PRIMARY_BUTTON_WIDTH: f32 = 110.0;
pub const FOOTER_HEIGHT: f32 = 49.0;
/// Between the edge of a window and what it holds.
pub const WINDOW_PADDING: f32 = 12.0;
const CAPTION_HEIGHT: f32 = 31.0;
const CORNER_RADIUS: CornerRadius = CornerRadius::same(2);

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum ButtonKind {
    Normal,
    Primary,
    /// Without a border or a background of its own.
    Bare,
    Disabled,
}

pub fn show_text(ui: &Ui, position: Pos2, anchor: Align2, text: &str, color: Color32) -> Rect {
    show_text_in(ui, position, anchor, text, text_font(), color)
}

pub fn show_text_in(
    ui: &Ui,
    position: Pos2,
    anchor: Align2,
    text: &str,
    font: FontId,
    color: Color32,
) -> Rect {
    ui.painter().text(position, anchor, text, font, color)
}

/// Cut at the right edge, for names of unknown length.
pub fn show_text_within(ui: &Ui, rect: Rect, text: &str, color: Color32) -> Rect {
    ui.painter_at(rect).text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        text,
        text_font(),
        color,
    )
}

pub fn text_width(ui: &Ui, text: &str) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), text_font(), Color32::PLACEHOLDER)
        .size()
        .x
}

/// On several lines when needed. Returns the bottom of the text.
pub fn show_paragraph(ui: &Ui, position: Pos2, width: f32, text: &str, color: Color32) -> f32 {
    show_paragraph_in(ui, position, width, text, text_font(), color)
}

pub fn show_paragraph_in(
    ui: &Ui,
    position: Pos2,
    width: f32,
    text: &str,
    font: FontId,
    color: Color32,
) -> f32 {
    let galley = ui.painter().layout(text.to_owned(), font, color, width);
    let bottom = position.y + galley.size().y;
    ui.painter().galley(position, galley, color);
    bottom
}

pub fn allocate_row(ui: &mut Ui, height: f32) -> Rect {
    let size = vec2(ui.available_width(), height);
    ui.allocate_exact_size(size, Sense::hover()).0
}

/// For widgets placed inside a row that is already allocated.
pub fn child_ui(ui: &mut Ui, position: Pos2, size: Vec2, layout: Layout) -> Ui {
    let max_rect = Rect::from_min_size(position, size);
    ui.new_child(UiBuilder::new().max_rect(max_rect).layout(layout))
}

/// The desktop, and a window in its middle. Returns what is left between the caption and the footer.
pub fn show_window(ui: &Ui, size: Vec2, title: &str, palette: &Palette) -> Rect {
    let screen = ui.ctx().content_rect();
    let painter = ui.painter();
    painter.rect_filled(screen, CornerRadius::ZERO, DESKTOP);
    let top_left = (screen.center() - size / 2.0).round();
    let window = Rect::from_min_size(top_left, size);
    let shadow = Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(20, 28, 26, 89),
    };
    painter.add(shadow.as_shape(window, CornerRadius::ZERO));
    painter.rect_filled(window, CornerRadius::ZERO, palette.window);
    painter.rect_stroke(
        window,
        CornerRadius::ZERO,
        Stroke::new(1.0, WINDOW_BORDER),
        StrokeKind::Inside,
    );

    let inside = window.shrink(1.0);
    let caption = Rect::from_min_size(inside.min, vec2(inside.width(), CAPTION_HEIGHT));
    show_caption(ui, caption, title, palette);
    let footer_top = inside.bottom() - FOOTER_HEIGHT;
    painter.hline(
        inside.x_range(),
        footer_top + 0.5,
        Stroke::new(1.0, palette.border),
    );
    Rect::from_min_max(
        pos2(inside.left(), caption.bottom()),
        pos2(inside.right(), footer_top),
    )
}

pub fn show_caption(ui: &Ui, rect: Rect, title: &str, palette: &Palette) {
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::ZERO, palette.caption);
    painter.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, palette.border),
    );
    let position = rect.left_center() + vec2(WINDOW_PADDING, 0.0);
    show_text(ui, position, Align2::LEFT_CENTER, title, palette.text);
}

/// Where the buttons of the footer stand, below what `show_window` returned.
pub fn footer_button_top(content: Rect) -> f32 {
    content.bottom() + (FOOTER_HEIGHT - FIELD_HEIGHT) / 2.0
}

pub fn show_field_frame(ui: &Ui, rect: Rect, palette: &Palette) {
    ui.painter().rect(
        rect,
        CornerRadius::ZERO,
        palette.field,
        Stroke::new(1.0, palette.border),
        StrokeKind::Inside,
    );
}

/// Around what the keyboard would act on.
pub fn show_focus(ui: &Ui, rect: Rect, response: &Response, color: Color32) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(1.0),
            CORNER_RADIUS,
            Stroke::new(2.0, color),
            StrokeKind::Outside,
        );
    }
}

/// Returns true when it is clicked. The name tells it apart from the other buttons of the screen.
pub fn show_button(
    ui: &Ui,
    rect: Rect,
    name: &str,
    text: &str,
    kind: ButtonKind,
    palette: &Palette,
) -> bool {
    let sense = if kind == ButtonKind::Disabled {
        Sense::hover()
    } else {
        Sense::click()
    };
    let response = ui.interact(rect, ui.make_persistent_id(name), sense);
    let is_down = response.is_pointer_button_down_on();
    let is_hovered = response.hovered();
    let (fill, border, text_color, font) = match kind {
        ButtonKind::Normal => (
            match (is_down, is_hovered) {
                (true, _) => palette.border,
                (false, true) => palette.hover,
                (false, false) => palette.field,
            },
            palette.border,
            palette.text,
            text_font(),
        ),
        ButtonKind::Primary => (
            if is_hovered {
                palette.accent_hover
            } else {
                palette.accent
            },
            palette.accent,
            palette.on_accent,
            heading_font(),
        ),
        ButtonKind::Bare => {
            let fill = if is_hovered {
                palette.hover
            } else {
                Color32::TRANSPARENT
            };
            (fill, fill, palette.text, text_font())
        }
        ButtonKind::Disabled => (
            Color32::TRANSPARENT,
            palette.border,
            palette.muted,
            text_font(),
        ),
    };
    let border = Stroke::new(1.0, border);
    ui.painter()
        .rect(rect, CORNER_RADIUS, fill, border, StrokeKind::Inside);
    show_focus(ui, rect, &response, palette.accent);
    show_text_in(
        ui,
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        font,
        text_color,
    );
    response.clicked()
}

/// A drop-down list. Returns the option just chosen. An option that cannot be chosen is greyed out.
pub fn show_choice(
    ui: &mut Ui,
    rect: Rect,
    name: &str,
    selected: &str,
    options: &[&str],
    is_available: impl Fn(usize) -> bool,
) -> Option<usize> {
    let layout = Layout::left_to_right(Align::Center);
    let mut choice_ui = child_ui(ui, rect.min, rect.size(), layout);
    if !(0..options.len()).any(&is_available) {
        choice_ui.disable();
    }
    choice_ui.spacing_mut().interact_size.y = rect.height();
    let mut chosen = None;
    ComboBox::from_id_salt(name)
        .width(rect.width())
        .truncate()
        .selected_text(selected)
        .show_ui(&mut choice_ui, |ui| {
            for (index, option) in options.iter().enumerate() {
                let button = Button::selectable(*option == selected, *option);
                if ui.add_enabled(is_available(index), button).clicked() {
                    chosen = Some(index);
                }
            }
        });
    chosen
}

pub fn show_checkbox(
    ui: &mut Ui,
    is_checked: &mut bool,
    title: &str,
    palette: &Palette,
) -> Response {
    let text_color = palette.text;
    ui.scope(|ui| {
        if *is_checked {
            let widgets = &mut ui.visuals_mut().widgets;
            for visuals in [
                &mut widgets.inactive,
                &mut widgets.hovered,
                &mut widgets.active,
            ] {
                visuals.bg_fill = palette.accent;
                visuals.fg_stroke.color = palette.on_accent;
            }
        }
        ui.checkbox(is_checked, egui::RichText::new(title).color(text_color))
    })
    .inner
}

/// Returns true when it moved.
pub fn show_slider(
    ui: &mut Ui,
    rect: Rect,
    slider: Slider,
    is_enabled: bool,
    palette: &Palette,
) -> bool {
    let layout = Layout::left_to_right(Align::Center);
    let mut slider_ui = child_ui(ui, rect.min, rect.size(), layout);
    slider_ui.spacing_mut().slider_width = rect.width();
    slider_ui.spacing_mut().interact_size.y = 20.0;
    let widgets = &mut slider_ui.visuals_mut().widgets;
    widgets.inactive.bg_fill = palette.border;
    widgets.hovered.bg_fill = palette.accent;
    widgets.active.bg_fill = palette.accent_hover;
    slider_ui
        .add_enabled(is_enabled, slider.show_value(false))
        .changed()
}
