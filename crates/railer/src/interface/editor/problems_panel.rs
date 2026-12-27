//! What is probably wrong in the route. A click shows the place and the proposed fix.

use std::sync::Arc;

use egui::text::{Galley, LayoutJob, TextFormat};
use egui::{Align, Align2, CornerRadius, Layout, Rect, ScrollArea, Sense, Ui, Vec2, vec2};

use super::EditorRun;
use super::fields::{PANEL_HEADER_HEIGHT, show_panel_header};
use crate::editor::overlay::kilometre_text;
use crate::editor::problems::{Problem, Severity};
use crate::editor::view::EditorAction;
use crate::interface::style::{DARK, text_font};
use crate::interface::widgets::{child_ui, show_text};

const PADDING: Vec2 = vec2(10.0, 4.0);
const TEXT_LEFT: f32 = 72.0;
const EMPTY_HEIGHT: f32 = 36.0;

pub struct ProblemRows {
    title: String,
    texts: Vec<Arc<Galley>>,
    /// Of the panel, to show them all.
    pub height: f32,
}

/// The height decides of the place of the other panels.
pub fn measure_problems(ui: &Ui, panel_width: f32, problems: &[Problem]) -> ProblemRows {
    let texts: Vec<Arc<Galley>> = problems
        .iter()
        .map(|problem| {
            let (kind, colour) = match problem.severity {
                Severity::Error => ("Error: ", DARK.danger),
                Severity::Warning => ("Warning: ", DARK.warning),
            };
            let mut job = LayoutJob::default();
            job.wrap.max_width = panel_width - TEXT_LEFT - PADDING.x;
            job.append(kind, 0.0, TextFormat::simple(text_font(), colour));
            job.append(
                &problem.text,
                0.0,
                TextFormat::simple(text_font(), DARK.text),
            );
            ui.painter().layout_job(job)
        })
        .collect();
    let rows_height: f32 = texts.iter().map(|text| row_height(text)).sum();
    ProblemRows {
        title: title(problems),
        texts,
        height: PANEL_HEADER_HEIGHT + rows_height.max(EMPTY_HEIGHT),
    }
}

fn row_height(text: &Galley) -> f32 {
    text.size().y + 2.0 * PADDING.y
}

/// Such as `Problems: 1 error, 3 warnings`.
fn title(problems: &[Problem]) -> String {
    let error_count = problems
        .iter()
        .filter(|problem| problem.severity == Severity::Error)
        .count();
    let counts: Vec<String> = [
        (error_count, "error"),
        (problems.len() - error_count, "warning"),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, name)| format!("{count} {name}{}", if count == 1 { "" } else { "s" }))
    .collect();
    if counts.is_empty() {
        "Problems".to_owned()
    } else {
        format!("Problems: {}", counts.join(", "))
    }
}

pub fn show_problems(ui: &mut Ui, panel: Rect, rows: &ProblemRows, run: &mut EditorRun<'_>) {
    ui.painter()
        .rect_filled(panel, CornerRadius::ZERO, DARK.window);
    if show_panel_header(ui, panel, &rows.title) {
        run.view.panels.problems = false;
    }
    let body = panel.with_min_y(panel.top() + PANEL_HEADER_HEIGHT);
    if rows.texts.is_empty() {
        let position = body.min + vec2(PADDING.x, 18.0);
        show_text(
            ui,
            position,
            Align2::LEFT_CENTER,
            "Nothing found.",
            DARK.muted,
        );
        return;
    }
    let mut body_ui = child_ui(ui, body.min, body.size(), Layout::top_down(Align::Min));
    body_ui.spacing_mut().item_spacing = Vec2::ZERO;
    ScrollArea::vertical()
        .id_salt("problems")
        .auto_shrink(false)
        .show(&mut body_ui, |ui| {
            for (problem, text) in run.editor.problems().iter().zip(&rows.texts) {
                let size = vec2(ui.available_width(), row_height(text));
                let (row, response) = ui.allocate_exact_size(size, Sense::click());
                if !ui.is_rect_visible(row) {
                    continue;
                }
                if response.hovered() {
                    ui.painter()
                        .rect_filled(row, CornerRadius::ZERO, DARK.hover);
                }
                let left_top = row.min + PADDING;
                if let Some(place) = problem.kilometre_point {
                    let place = kilometre_text(place);
                    show_text(ui, left_top, Align2::LEFT_TOP, &place, DARK.muted);
                }
                let position = row.min + vec2(TEXT_LEFT, PADDING.y);
                ui.painter().galley(position, Arc::clone(text), DARK.text);
                if response.clicked() {
                    run.actions
                        .push(EditorAction::ShowProblem(Box::new(problem.clone())));
                }
            }
        });
}
