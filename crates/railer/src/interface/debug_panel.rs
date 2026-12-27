//! Rendering times and settings, opened with F3. Mockup: docs/ui-mockups/debug-panel.html.

use std::time::Duration;

use egui::{
    Align, Align2, Area, Button, Checkbox, Color32, ComboBox, Context, CornerRadius, Direction,
    DragValue, Frame, Id, Label, Layout, Margin, Pos2, Rect, Response, RichText, ScrollArea, Sense,
    Slider, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};

use super::style::{
    ACCENT, ACCENT_HOVER, BORDER, CAPTION, DANGER, FIELD, MUTED, TEXT, WARNING, WINDOW,
    heading_font, text_font,
};
use crate::renderer::{
    ActiveProfile, GPU_BUDGET_MILLISECONDS, PROFILE_VALUES, Renderer, WhenOff, list_profiles,
};

const PANEL_WIDTH: f32 = 400.0;
const SCREEN_MARGIN: f32 = 12.0;
const HEADER_HEIGHT: f32 = 28.0;
const TEXT_ROW_HEIGHT: f32 = 24.0;
const FIELD_ROW_HEIGHT: f32 = 28.0;
const FIELD_SPACING: f32 = 6.0;

// Columns of the list of passes, from the left of the section.
const PASS_NAME_WIDTH: f32 = 154.0;
const TIME_RIGHT: f32 = 236.0;
const BAR_LEFT: f32 = 248.0;
const BAR_SIZE: Vec2 = vec2(130.0, 8.0);

// Columns of the values of the profile.
const FIELD_LEFT: f32 = 130.0;
const SLIDER_WIDTH: f32 = 158.0;
const NUMBER_WIDTH: f32 = 80.0;

const PROBLEM_HEIGHT: f32 = 170.0;
/// Weight of the last frame in the displayed frame time.
const SMOOTHING: f64 = 0.1;

#[derive(Default)]
pub struct DebugPanel {
    frame_milliseconds: Option<f64>,
}

impl DebugPanel {
    /// Returns false when the player closed the panel.
    pub fn show(
        &mut self,
        context: &Context,
        frame_time: Duration,
        renderer: &mut Renderer,
    ) -> bool {
        let last_frame = frame_time.as_secs_f64() * 1000.0;
        let previous = self.frame_milliseconds.unwrap_or(last_frame);
        let frame_milliseconds = previous + (last_frame - previous) * SMOOTHING;
        self.frame_milliseconds = Some(frame_milliseconds);

        let screen_height = context.content_rect().height();
        let content_height = (screen_height - 2.0 * SCREEN_MARGIN - HEADER_HEIGHT - 2.0).max(0.0);
        let mut is_open = true;
        Area::new(Id::unique("debug panel"))
            .anchor(Align2::RIGHT_TOP, vec2(-SCREEN_MARGIN, SCREEN_MARGIN))
            .default_width(PANEL_WIDTH)
            .fade_in(false)
            .show(context, |ui| {
                let border = Stroke::new(1.0, BORDER);
                Frame::new().fill(WINDOW).stroke(border).show(ui, |ui| {
                    ui.set_width(PANEL_WIDTH - 2.0);
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    is_open = !show_header(ui);
                    ScrollArea::vertical()
                        .max_height(content_height)
                        .show(ui, |ui| {
                            show_section(ui, |ui| show_passes(ui, frame_milliseconds, renderer));
                            show_section(ui, |ui| show_settings(ui, renderer));
                            show_problems(ui, renderer);
                        });
                });
            });
        is_open
    }
}

/// Returns true when the close button is clicked.
fn show_header(ui: &mut Ui) -> bool {
    let row = allocate_row(ui, HEADER_HEIGHT);
    ui.painter().rect_filled(row, CornerRadius::ZERO, CAPTION);
    ui.painter().text(
        row.left_center() + vec2(10.0, 0.0),
        Align2::LEFT_CENTER,
        "Rendering",
        heading_font(),
        TEXT,
    );
    let button_position = pos2(row.right() - HEADER_HEIGHT, row.top());
    let layout = Layout::centered_and_justified(Direction::TopDown);
    child_ui(ui, button_position, Vec2::splat(HEADER_HEIGHT), layout)
        .add(Button::new("×").frame(false))
        .clicked()
}

fn show_section(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    let border = allocate_row(ui, 1.0);
    ui.painter().rect_filled(border, CornerRadius::ZERO, BORDER);
    Frame::new()
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        });
}

fn show_passes(ui: &mut Ui, frame_milliseconds: f64, renderer: &mut Renderer) {
    let row = allocate_row(ui, TEXT_ROW_HEIGHT);
    show_text(ui, row.left_center(), Align2::LEFT_CENTER, "Frame", TEXT);
    let frame_rate = 1000.0 / frame_milliseconds.max(0.001);
    let frame_text = format!("{frame_milliseconds:.1} ms, {frame_rate:.0} fps");
    show_text(
        ui,
        row.right_center(),
        Align2::RIGHT_CENTER,
        &frame_text,
        TEXT,
    );

    let row = allocate_row(ui, TEXT_ROW_HEIGHT);
    let budget_title = format!("Share of {GPU_BUDGET_MILLISECONDS} ms");
    show_text(ui, row.left_center(), Align2::LEFT_CENTER, "Pass", MUTED);
    let time_position = row.left_center() + vec2(TIME_RIGHT, 0.0);
    show_text(ui, time_position, Align2::RIGHT_CENTER, "GPU, ms", MUTED);
    let bar_position = row.left_center() + vec2(BAR_LEFT, 0.0);
    show_text(ui, bar_position, Align2::LEFT_CENTER, &budget_title, MUTED);

    let passes: Vec<_> = renderer.passes().collect();
    let mut total = 0.0;
    for pass in passes {
        let row = allocate_row(ui, TEXT_ROW_HEIGHT);
        let size = vec2(PASS_NAME_WIDTH, TEXT_ROW_HEIGHT);
        let mut name_ui = child_ui(ui, row.min, size, Layout::left_to_right(Align::Center));
        let title = pass.description.title;
        if pass.description.when_off == WhenOff::Unavailable {
            name_ui.add_enabled(false, Checkbox::without_text(&mut true));
            name_ui.add_space(name_ui.spacing().icon_spacing);
            name_ui.label(title);
        } else {
            let mut is_on = pass.is_on;
            if show_checkbox(&mut name_ui, &mut is_on, title).changed() {
                renderer.switch_pass(pass.description, is_on);
            }
        }
        if let Some(milliseconds) = pass.gpu_milliseconds {
            total += milliseconds;
            show_time(ui, row, milliseconds, TEXT);
        } else if !pass.is_on {
            let position = row.left_center() + vec2(TIME_RIGHT, 0.0);
            show_text(ui, position, Align2::RIGHT_CENTER, "off", MUTED);
        }
    }

    if renderer.can_measure_passes() {
        let line = allocate_row(ui, 7.0);
        ui.painter()
            .hline(line.x_range(), line.center().y, Stroke::new(1.0, BORDER));
        let row = allocate_row(ui, TEXT_ROW_HEIGHT);
        let color = if total > GPU_BUDGET_MILLISECONDS {
            WARNING
        } else {
            TEXT
        };
        show_text(ui, row.left_center(), Align2::LEFT_CENTER, "Total", color);
        show_time(ui, row, total, color);
    } else {
        let message = "This graphics card cannot measure the time of each pass.";
        ui.label(RichText::new(message).color(WARNING));
    }
}

/// The number and its bar, in the columns of the list of passes.
fn show_time(ui: &Ui, row: Rect, milliseconds: f64, color: Color32) {
    let time_position = row.left_center() + vec2(TIME_RIGHT, 0.0);
    let time = format!("{milliseconds:.2}");
    show_text(ui, time_position, Align2::RIGHT_CENTER, &time, color);

    let share = milliseconds / GPU_BUDGET_MILLISECONDS;
    let top_left = row.left_center() + vec2(BAR_LEFT, -BAR_SIZE.y * 0.5);
    let bar = Rect::from_min_size(top_left, BAR_SIZE);
    let mut filled_part = bar.shrink(1.0);
    filled_part.set_width(filled_part.width() * share.min(1.0) as f32);
    let fill_color = if share > 1.0 { WARNING } else { TEXT };
    ui.painter().rect(
        bar,
        CornerRadius::ZERO,
        FIELD,
        Stroke::new(1.0, BORDER),
        StrokeKind::Inside,
    );
    ui.painter()
        .rect_filled(filled_part, CornerRadius::ZERO, fill_color);
}

fn show_settings(ui: &mut Ui, renderer: &mut Renderer) {
    ui.spacing_mut().item_spacing.y = FIELD_SPACING;

    let row = allocate_row(ui, FIELD_ROW_HEIGHT);
    show_text(ui, row.left_center(), Align2::LEFT_CENTER, "Profile", TEXT);
    show_profile_choice(ui, row, renderer);

    for value in &PROFILE_VALUES {
        let row = allocate_row(ui, FIELD_ROW_HEIGHT);
        show_text(
            ui,
            row.left_center(),
            Align2::LEFT_CENTER,
            value.title,
            TEXT,
        );
        let mut number = value.get(renderer.profile.values);

        let slider_position = pos2(row.left() + FIELD_LEFT, row.top());
        let slider_size = vec2(SLIDER_WIDTH, FIELD_ROW_HEIGHT);
        let layout = Layout::left_to_right(Align::Center);
        let mut slider_ui = child_ui(ui, slider_position, slider_size, layout);
        slider_ui.spacing_mut().slider_width = SLIDER_WIDTH;
        slider_ui.spacing_mut().interact_size.y = 20.0;
        let widgets = &mut slider_ui.visuals_mut().widgets;
        widgets.inactive.bg_fill = BORDER;
        widgets.hovered.bg_fill = ACCENT;
        widgets.active.bg_fill = ACCENT_HOVER;
        let slider = Slider::new(&mut number, value.range.clone())
            .show_value(false)
            .step_by(value.step)
            .max_decimals(value.decimals);
        let is_slider_changed = slider_ui.add(slider).changed();

        let number_position = pos2(row.right() - NUMBER_WIDTH, row.top());
        let number_size = vec2(NUMBER_WIDTH, FIELD_ROW_HEIGHT);
        let layout = Layout::right_to_left(Align::Center);
        let number_field = DragValue::new(&mut number)
            .range(value.range.clone())
            .speed(value.step)
            .fixed_decimals(value.decimals)
            .min_size(number_size);
        let is_number_changed = child_ui(ui, number_position, number_size, layout)
            .add(number_field)
            .changed();

        if (is_slider_changed || is_number_changed)
            && let Err(error) = value.set(&mut renderer.profile.values, number)
        {
            log::error!("{error}");
        }
    }

    for (is_shown, title) in [
        (
            &mut renderer.is_ground_grid_shown,
            "Ground grid, 1 m and 10 m",
        ),
        (
            &mut renderer.is_material_test_shown,
            "Material test: the spheres must be invisible",
        ),
    ] {
        let row = allocate_row(ui, FIELD_ROW_HEIGHT);
        let layout = Layout::left_to_right(Align::Center);
        let mut option_ui = child_ui(ui, row.min, row.size(), layout);
        show_checkbox(&mut option_ui, is_shown, title);
    }
}

fn show_profile_choice(ui: &mut Ui, row: Rect, renderer: &mut Renderer) {
    let position = pos2(row.left() + FIELD_LEFT, row.top());
    let size = vec2(row.width() - FIELD_LEFT, FIELD_ROW_HEIGHT);
    let mut choice_ui = child_ui(ui, position, size, Layout::left_to_right(Align::Center));
    choice_ui.spacing_mut().interact_size.y = FIELD_ROW_HEIGHT;
    let mut chosen_name = None;
    ComboBox::from_id_salt("profile")
        .width(size.x)
        .selected_text(renderer.profile.name.as_str())
        .show_ui(&mut choice_ui, |ui| {
            for name in list_profiles() {
                let is_active = name == renderer.profile.name;
                if ui.selectable_label(is_active, name.as_str()).clicked() {
                    chosen_name = Some(name);
                }
            }
        });
    // Choosing the active profile again restores the values of its file.
    if let Some(name) = chosen_name {
        match ActiveProfile::load(&name) {
            Ok(profile) => renderer.profile = profile,
            Err(error) => {
                log::error!("previous rendering profile kept: {error:#}");
                renderer.profile.error = Some(format!("{error:#}"));
            }
        }
    }
}

fn show_problems(ui: &mut Ui, renderer: &Renderer) {
    let problems: Vec<&str> = renderer.reload_errors().collect();
    if problems.is_empty() {
        return;
    }
    show_section(ui, |ui| {
        let title = "Reload failed, previous version kept";
        ui.label(RichText::new(title).font(heading_font()).color(DANGER));
        ui.add_space(FIELD_SPACING);
        Frame::new()
            .fill(FIELD)
            .stroke(Stroke::new(1.0, BORDER))
            .inner_margin(Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ScrollArea::both()
                    .max_height(PROBLEM_HEIGHT)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let text = RichText::new(problems.join("\n\n")).monospace();
                        ui.add(Label::new(text).extend());
                    });
            });
    });
}

fn show_checkbox(ui: &mut Ui, is_checked: &mut bool, title: &str) -> Response {
    if *is_checked {
        let widgets = &mut ui.visuals_mut().widgets;
        for visuals in [
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
        ] {
            visuals.bg_fill = ACCENT;
        }
    }
    ui.checkbox(is_checked, title)
}

fn allocate_row(ui: &mut Ui, height: f32) -> Rect {
    let size = vec2(ui.available_width(), height);
    ui.allocate_exact_size(size, Sense::hover()).0
}

/// For widgets placed inside a row that is already allocated.
fn child_ui(ui: &mut Ui, position: Pos2, size: Vec2, layout: Layout) -> Ui {
    let max_rect = Rect::from_min_size(position, size);
    ui.new_child(UiBuilder::new().max_rect(max_rect).layout(layout))
}

fn show_text(ui: &Ui, position: Pos2, anchor: Align2, text: &str, color: Color32) {
    ui.painter()
        .text(position, anchor, text, text_font(), color);
}
