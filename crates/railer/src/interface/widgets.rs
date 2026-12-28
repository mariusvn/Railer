//! Pieces shared by the screens, with the look of docs/ui-mockups/style.css.

use egui::{
    Align, Align2, Button, Color32, ComboBox, CornerRadius, FontId, Layout, Pos2, Rect, Response,
    Sense, Slider, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};

use super::style::{DESKTOP, Palette, heading_font, text_font};

/// Of the buttons, lists and fields.
pub const FIELD_HEIGHT: f32 = 28.0;
pub const PRIMARY_BUTTON_WIDTH: f32 = 110.0;
pub const FOOTER_HEIGHT: f32 = 49.0;
/// Between the edge of a window and what it holds.
pub const WINDOW_PADDING: f32 = 12.0;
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

/// Of the buttons and fields of the full screens.
pub const CONTROL_HEIGHT: f32 = 24.0;
pub const PANEL_PADDING: f32 = 8.0;
const BAR_HEIGHT: f32 = 32.0;
const GUTTER: f32 = 2.0;
const SIDE_WIDTH: f32 = 280.0;
const PANEL_HEAD_HEIGHT: f32 = 24.0;

pub struct ScreenFrame {
    pub side: Rect,
    pub main: Rect,
    pub bottom_bar: Rect,
}

/// A full screen: a title bar, a left column, a main panel and a bar for the buttons.
pub fn show_screen(ui: &Ui, title: &str, palette: &Palette) -> ScreenFrame {
    let screen = ui.ctx().content_rect();
    let painter = ui.painter();
    painter.rect_filled(screen, CornerRadius::ZERO, DESKTOP);
    let top_bar = Rect::from_min_size(screen.min, vec2(screen.width(), BAR_HEIGHT));
    let bottom_bar = screen.with_min_y(screen.bottom() - BAR_HEIGHT);
    let side = Rect::from_min_max(
        pos2(screen.left(), top_bar.bottom() + GUTTER),
        pos2(screen.left() + SIDE_WIDTH, bottom_bar.top() - GUTTER),
    );
    let main = Rect::from_min_max(
        pos2(side.right() + GUTTER, side.top()),
        pos2(screen.right(), side.bottom()),
    );
    for bar in [top_bar, bottom_bar] {
        painter.rect_filled(bar, CornerRadius::ZERO, palette.caption);
    }
    for panel in [side, main] {
        painter.rect_filled(panel, CornerRadius::ZERO, palette.window);
    }
    let position = top_bar.left_center() + vec2(PANEL_PADDING, 0.0);
    show_text_in(
        ui,
        position,
        Align2::LEFT_CENTER,
        title,
        heading_font(),
        palette.text,
    );
    ScreenFrame {
        side,
        main,
        bottom_bar,
    }
}

/// The title band of a panel. Returns what is left below it.
pub fn show_panel_head(ui: &Ui, panel: Rect, title: &str, palette: &Palette) -> Rect {
    let head = Rect::from_min_size(panel.min, vec2(panel.width(), PANEL_HEAD_HEIGHT));
    ui.painter()
        .rect_filled(head, CornerRadius::ZERO, palette.caption);
    let position = head.left_center() + vec2(PANEL_PADDING, 0.0);
    show_text_in(
        ui,
        position,
        Align2::LEFT_CENTER,
        title,
        heading_font(),
        palette.text,
    );
    panel.with_min_y(head.bottom())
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
