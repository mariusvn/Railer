//! Shown while a trip loads, and when it cannot. Mockup: docs/ui-mockups/loading.html.

use egui::epaint::RectShape;
use egui::{Align2, CornerRadius, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

use railer_game::game::{PlayerCommand, Screen};
use railer_game::loading::{Loading, LoadingError, LoadingStep, LoadingStepState};
use railer_widgets::style::{STUDIO, heading_font};
use railer_widgets::widgets::{
    ButtonKind, CONTROL_HEIGHT, PANEL_PADDING, show_button, show_field_frame, show_panel_head,
    show_paragraph, show_screen, show_text, show_text_in, show_text_within,
};

/// The progress and the errors do not stretch with the screen.
const CONTENT_WIDTH: f32 = 600.0;
const SUMMARY_ROW_HEIGHT: f32 = 22.6;
const SUMMARY_VALUE_LEFT: f32 = 95.0;
const PROGRESS_HEIGHT: f32 = 16.0;
const STEP_ROW_HEIGHT: f32 = 25.6;
const BLOCK_SPACING: f32 = 14.0;

// Columns of the list of steps.
const STEP_NAME_LEFT: f32 = 8.0;
const COUNT_RIGHT: f32 = 437.0;
const STATE_LEFT: f32 = 469.0;

pub fn show_loading_screen(ui: &mut Ui, loading: &Loading, commands: &mut Vec<PlayerCommand>) {
    let frame = show_screen(ui, "Loading", &STUDIO);
    let summary = show_panel_head(ui, frame.side, "Trip", &STUDIO);
    let summary_left = summary.left() + PANEL_PADDING;
    let summary_right = summary.right() - PANEL_PADDING;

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
        let top = summary.top() + PANEL_PADDING + index as f32 * SUMMARY_ROW_HEIGHT;
        let row = Rect::from_min_max(
            pos2(summary_left, top),
            pos2(summary_right, top + SUMMARY_ROW_HEIGHT),
        );
        show_text(
            ui,
            row.left_center(),
            Align2::LEFT_CENTER,
            title,
            STUDIO.muted,
        );
        let value_rect = row.with_min_x(summary.left() + SUMMARY_VALUE_LEFT);
        show_text_within(ui, value_rect, value, STUDIO.text);
    }

    let credits_top = summary.top() + 2.0 * PANEL_PADDING + 4.0 * SUMMARY_ROW_HEIGHT;
    let credits = show_panel_head(ui, frame.side.with_min_y(credits_top), "Credits", &STUDIO);
    let text_area = Rect::from_min_max(
        pos2(summary_left, credits.top() + PANEL_PADDING),
        pos2(summary_right, frame.side.bottom() - PANEL_PADDING),
    );
    let mut credits_ui = ui.new_child(egui::UiBuilder::new().max_rect(text_area));
    egui::ScrollArea::vertical()
        .id_salt("credits")
        .show(&mut credits_ui, |ui| {
            ui.colored_label(STUDIO.muted, &loading.credits);
        });

    let steps = [&loading.track_step, &loading.train_step];
    let content = show_panel_head(ui, frame.main, "Progress", &STUDIO);
    let left = content.left() + 2.0 * PANEL_PADDING;
    let right = (content.right() - 2.0 * PANEL_PADDING).min(left + CONTENT_WIDTH);
    let progress_top = content.top() + 2.0 * PANEL_PADDING;
    let progress_bar = Rect::from_min_max(
        pos2(left, progress_top),
        pos2(right, progress_top + PROGRESS_HEIGHT),
    );
    show_field_frame(ui, progress_bar, &STUDIO);
    let progress = steps.iter().map(|step| step.progress()).sum::<f32>() / steps.len() as f32;
    let mut done = progress_bar.shrink(1.0);
    done.set_width(done.width() * progress);
    ui.painter()
        .rect_filled(done, CornerRadius::ZERO, STUDIO.accent);

    let steps_top = progress_bar.bottom() + BLOCK_SPACING;
    let step_list = Rect::from_min_max(
        pos2(left, steps_top),
        pos2(
            right,
            steps_top + steps.len() as f32 * STEP_ROW_HEIGHT + 2.0,
        ),
    );
    show_field_frame(ui, step_list, &STUDIO);
    for (index, step) in steps.into_iter().enumerate() {
        let top = step_list.top() + 1.0 + index as f32 * STEP_ROW_HEIGHT;
        show_step(ui, pos2(left, top + STEP_ROW_HEIGHT / 2.0), step);
    }

    if let Some(error) = &loading.error {
        let top = step_list.bottom() + BLOCK_SPACING;
        show_error(ui, pos2(left, top), right - left, error);
    }

    let (text, width) = match loading.error {
        Some(_) => ("Back to selection", 137.0),
        None => ("Cancel", 71.0),
    };
    let button = Rect::from_min_size(
        pos2(
            frame.bottom_bar.right() - PANEL_PADDING - width,
            frame.bottom_bar.center().y - CONTROL_HEIGHT / 2.0,
        ),
        vec2(width, CONTROL_HEIGHT),
    );
    if show_button(ui, button, "cancel", text, ButtonKind::Normal, &STUDIO) {
        commands.push(PlayerCommand::ShowScreen(Screen::Launcher));
    }
}

fn show_step(ui: &Ui, left_center: Pos2, step: &LoadingStep) {
    let (state, color) = match step.state {
        LoadingStepState::Waiting => ("Waiting", STUDIO.muted),
        LoadingStepState::Loading => ("Loading", STUDIO.text),
        LoadingStepState::Loaded => ("Loaded", STUDIO.text),
        LoadingStepState::Failed => ("Failed", STUDIO.danger),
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

fn show_error(ui: &Ui, top_left: Pos2, width: f32, error: &LoadingError) {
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
        STUDIO.danger,
    );
    top = title.bottom();
    for cause in &error.causes {
        top = show_paragraph(ui, pos2(text_left, top), text_width, cause, STUDIO.text);
    }
    let rect = Rect::from_min_max(top_left, pos2(top_left.x + width, top + 8.0));
    ui.painter().set(
        background,
        RectShape::new(
            rect,
            CornerRadius::ZERO,
            STUDIO.field,
            Stroke::new(1.0, STUDIO.danger),
            StrokeKind::Inside,
        ),
    );
}
