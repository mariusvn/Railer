//! Shown while a trip loads, and when it cannot. Mockup: docs/ui-mockups/loading.html.

use egui::epaint::RectShape;
use egui::{Align2, CornerRadius, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use super::style::{LIGHT, heading_font};
use super::widgets::{
    ButtonKind, FIELD_HEIGHT, WINDOW_PADDING, footer_button_top, show_button, show_field_frame,
    show_paragraph, show_text, show_text_in, show_text_within, show_window,
};
use crate::game::{PlayerCommand, Screen};
use crate::loading::{Loading, LoadingError, LoadingStep, LoadingStepState};

const WINDOW_SIZE: Vec2 = vec2(620.0, 507.0);

// Positions from the top left of the content of the window.
const SUMMARY_TOP: f32 = 13.0;
const SUMMARY_ROW_HEIGHT: f32 = 22.6;
const SUMMARY_VALUE_LEFT: f32 = 95.0;
const PROGRESS_TOP: f32 = 115.0;
const PROGRESS_HEIGHT: f32 = 16.0;
const STEPS_TOP: f32 = 145.0;
const STEP_ROW_HEIGHT: f32 = 25.6;
const BLOCK_SPACING: f32 = 14.0;

// Columns of the list of steps.
const STEP_NAME_LEFT: f32 = 8.0;
const COUNT_RIGHT: f32 = 437.0;
const STATE_LEFT: f32 = 469.0;

pub fn show_loading_screen(ui: &Ui, loading: &Loading, commands: &mut Vec<PlayerCommand>) {
    let content = show_window(ui, WINDOW_SIZE, "Railer - Loading", &LIGHT);
    let left = content.left() + WINDOW_PADDING;
    let right = content.right() - WINDOW_PADDING;

    let conditions = loading.request.conditions();
    for (index, (title, value)) in [
        ("Route", &loading.route_name),
        ("Train", &loading.train_name),
        ("Trip", &loading.trip_name),
        ("Conditions", &conditions),
    ]
    .into_iter()
    .enumerate()
    {
        let top = content.top() + SUMMARY_TOP + index as f32 * SUMMARY_ROW_HEIGHT;
        let row = Rect::from_min_max(pos2(left, top), pos2(right, top + SUMMARY_ROW_HEIGHT));
        show_text(
            ui,
            row.left_center(),
            Align2::LEFT_CENTER,
            title,
            LIGHT.muted,
        );
        let value_rect = row.with_min_x(content.left() + SUMMARY_VALUE_LEFT);
        show_text_within(ui, value_rect, value, LIGHT.text);
    }

    let steps = [&loading.track_step, &loading.train_step];
    let progress_top = content.top() + PROGRESS_TOP;
    let progress_bar = Rect::from_min_max(
        pos2(left, progress_top),
        pos2(right, progress_top + PROGRESS_HEIGHT),
    );
    show_field_frame(ui, progress_bar, &LIGHT);
    let progress = steps.iter().map(|step| step.progress()).sum::<f32>() / steps.len() as f32;
    let mut done = progress_bar.shrink(1.0);
    done.set_width(done.width() * progress);
    ui.painter()
        .rect_filled(done, CornerRadius::ZERO, LIGHT.accent);

    let steps_top = content.top() + STEPS_TOP;
    let step_list = Rect::from_min_max(
        pos2(left, steps_top),
        pos2(
            right,
            steps_top + steps.len() as f32 * STEP_ROW_HEIGHT + 2.0,
        ),
    );
    show_field_frame(ui, step_list, &LIGHT);
    for (index, step) in steps.into_iter().enumerate() {
        let top = step_list.top() + 1.0 + index as f32 * STEP_ROW_HEIGHT;
        show_step(ui, pos2(left, top + STEP_ROW_HEIGHT / 2.0), step);
    }

    let mut top = step_list.bottom() + BLOCK_SPACING;
    if let Some(error) = &loading.error {
        top = show_error(ui, pos2(left, top), right - left, error) + BLOCK_SPACING;
    }
    show_paragraph(
        ui,
        pos2(left, top),
        right - left,
        &loading.credits,
        LIGHT.muted,
    );

    let (text, width) = match loading.error {
        Some(_) => ("Back to selection", 137.0),
        None => ("Cancel", 71.0),
    };
    let button = Rect::from_min_size(
        pos2(right - width, footer_button_top(content)),
        vec2(width, FIELD_HEIGHT),
    );
    if show_button(ui, button, "cancel", text, ButtonKind::Normal, &LIGHT) {
        commands.push(PlayerCommand::ShowScreen(Screen::Launcher));
    }
}

fn show_step(ui: &Ui, left_center: Pos2, step: &LoadingStep) {
    let (state, color) = match step.state {
        LoadingStepState::Waiting => ("Waiting", LIGHT.muted),
        LoadingStepState::Loading => ("Loading", LIGHT.text),
        LoadingStepState::Loaded => ("Loaded", LIGHT.text),
        LoadingStepState::Failed => ("Failed", LIGHT.danger),
    };
    let count = format!("{} / {} {}", step.loaded_count, step.total_count, step.unit);
    for (x, anchor, text) in [
        (STEP_NAME_LEFT, Align2::LEFT_CENTER, step.name),
        (COUNT_RIGHT, Align2::RIGHT_CENTER, count.as_str()),
        (STATE_LEFT, Align2::LEFT_CENTER, state),
    ] {
        show_text(ui, left_center + vec2(x, 0.0), anchor, text, color);
    }
}

/// Returns the bottom of the box.
fn show_error(ui: &Ui, top_left: Pos2, width: f32, error: &LoadingError) -> f32 {
    // Painted once its height is known, but behind the text.
    let background = ui.painter().add(Shape::Noop);
    let text_left = top_left.x + 10.0;
    let text_width = width - 20.0;
    let mut top = top_left.y + 8.0;
    let title = show_text_in(
        ui,
        pos2(text_left, top),
        Align2::LEFT_TOP,
        error.title,
        heading_font(),
        LIGHT.danger,
    );
    top = title.bottom();
    for cause in &error.causes {
        top = show_paragraph(ui, pos2(text_left, top), text_width, cause, LIGHT.text);
    }
    let rect = Rect::from_min_max(top_left, pos2(top_left.x + width, top + 8.0));
    ui.painter().set(
        background,
        RectShape::new(
            rect,
            CornerRadius::ZERO,
            LIGHT.field,
            Stroke::new(1.0, LIGHT.danger),
            StrokeKind::Inside,
        ),
    );
    rect.bottom()
}
