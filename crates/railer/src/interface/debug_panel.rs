//! Times of the frame and rendering settings, opened with F3 on the driving screen. Mockup: docs/ui-mockups/debug-panel.html.

use std::time::Duration;

use egui::{
    Align, Align2, Checkbox, Color32, ComboBox, Context, CornerRadius, DragValue, Frame, Label,
    Layout, Margin, Pos2, Rect, RichText, ScrollArea, Slider, Stroke, StrokeKind, Ui, Vec2, pos2,
    vec2,
};

use super::style::{DARK, heading_font};
use super::tool_panel::show_tool_panel;
use super::widgets::{allocate_row, child_ui, show_checkbox, show_slider, show_text};
use crate::renderer::{
    ActiveProfile, GPU_BUDGET_MILLISECONDS, PROFILE_VALUES, Renderer, WhenOff, list_profiles,
};

const BORDER: Color32 = DARK.border;
const FIELD: Color32 = DARK.field;
const MUTED: Color32 = DARK.muted;
const TEXT: Color32 = DARK.text;
const WARNING: Color32 = DARK.warning;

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
        top_right: Pos2,
        largest_height: f32,
        frame_time: Duration,
        renderer: &mut Renderer,
    ) -> bool {
        let last_frame = frame_time.as_secs_f64() * 1000.0;
        let previous = self.frame_milliseconds.unwrap_or(last_frame);
        let frame_milliseconds = previous + (last_frame - previous) * SMOOTHING;
        self.frame_milliseconds = Some(frame_milliseconds);

        show_tool_panel(context, "Rendering", top_right, largest_height, |ui| {
            show_section(ui, |ui| show_passes(ui, frame_milliseconds, renderer));
            show_section(ui, |ui| show_cpu_steps(ui, renderer));
            show_section(ui, |ui| show_settings(ui, renderer));
            show_problems(ui, renderer);
        })
    }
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
            if show_checkbox(&mut name_ui, &mut is_on, title, &DARK).changed() {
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

/// Without bars: only the drawing steps have a goal, and the wait fills the rest of the frame.
fn show_cpu_steps(ui: &mut Ui, renderer: &Renderer) {
    let row = allocate_row(ui, TEXT_ROW_HEIGHT);
    show_text(ui, row.left_center(), Align2::LEFT_CENTER, "Step", MUTED);
    let time_position = row.left_center() + vec2(TIME_RIGHT, 0.0);
    show_text(ui, time_position, Align2::RIGHT_CENTER, "CPU, ms", MUTED);
    for (step, milliseconds) in renderer.cpu_timings.steps() {
        let row = allocate_row(ui, TEXT_ROW_HEIGHT);
        show_text(ui, row.left_center(), Align2::LEFT_CENTER, step.title, TEXT);
        let time_position = row.left_center() + vec2(TIME_RIGHT, 0.0);
        let time = format!("{milliseconds:.2}");
        show_text(ui, time_position, Align2::RIGHT_CENTER, &time, TEXT);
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

        let slider_rect = Rect::from_min_size(
            pos2(row.left() + FIELD_LEFT, row.top()),
            vec2(SLIDER_WIDTH, FIELD_ROW_HEIGHT),
        );
        let slider = Slider::new(&mut number, value.range.clone())
            .step_by(value.step)
            .max_decimals(value.decimals);
        let is_slider_changed = show_slider(ui, slider_rect, slider, true, &DARK);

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
        show_checkbox(&mut option_ui, is_shown, title, &DARK);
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
        ui.label(RichText::new(title).font(heading_font()).color(DARK.danger));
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
