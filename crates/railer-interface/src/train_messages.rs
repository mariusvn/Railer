//! Why the train does not pull, what it refuses and what it does by itself, at the bottom left of the
//! 3D view. Mockup: docs/ui-mockups/train-messages.html.

use std::time::Duration;

use egui::{Color32, Context, CornerRadius, FontId, LayerId, Rect, Stroke, StrokeKind, pos2, vec2};
use railer_train::Handling;
use railer_train::names::controls as control_names;

use super::{VIEW_MARGIN, show_fixed_area};
use railer_game::game::GameState;
use railer_widgets::style::{DARK, heading_font, text_font};

const WIDTH: f32 = 420.0;
const PADDING: egui::Vec2 = vec2(12.0, 5.0);
const LARGE_SIZE: f32 = 18.0;
/// Of the size of the text, as in the mockup.
const LINE_HEIGHT: f32 = 1.4;
const PROGRESS_HEIGHT: f32 = 3.0;
const REFUSAL_DURATION: Duration = Duration::from_secs(4);

struct Message {
    text: String,
    font: FontId,
    color: Color32,
    has_line_above: bool,
    has_line_below: bool,
}

/// `bottom` is that of the 3D view. Stays above the safety alert when the two would meet.
pub fn show_train_messages(context: &Context, bottom: f32, alert: Option<Rect>, state: &GameState) {
    let (messages, progress) = current_messages(state);
    if messages.is_empty() {
        return;
    }
    let painter = context.layer_painter(LayerId::background());
    // Inside the border.
    let text_width = WIDTH - 2.0 - 2.0 * PADDING.x;
    let mut height = 2.0;
    let laid_out: Vec<_> = messages
        .into_iter()
        .map(|message| {
            let line_height = LINE_HEIGHT * message.font.size;
            let galley = painter.layout(message.text, message.font, message.color, text_width);
            let text_height = galley.rows.len() as f32 * line_height;
            let block_height = text_height
                + 2.0 * PADDING.y
                + f32::from(u8::from(message.has_line_above))
                + f32::from(u8::from(message.has_line_below));
            height += block_height;
            (
                galley,
                message.color,
                block_height,
                message.has_line_above,
                message.has_line_below,
            )
        })
        .collect();
    if progress.is_some() {
        height += PROGRESS_HEIGHT;
    }

    let left = context.content_rect().left() + VIEW_MARGIN;
    let at_bottom = |bottom: f32| {
        Rect::from_min_size(pos2(left, (bottom - height).round()), vec2(WIDTH, height))
    };
    let mut rect = at_bottom(bottom - VIEW_MARGIN);
    if let Some(alert) = alert.filter(|alert| alert.intersects(rect)) {
        rect = at_bottom(alert.top() - VIEW_MARGIN);
    }
    show_fixed_area(context, "train messages", rect, |ui| {
        let painter = ui.painter();
        let border = Stroke::new(1.0, DARK.border);
        painter.rect(
            rect,
            CornerRadius::ZERO,
            DARK.window,
            border,
            StrokeKind::Inside,
        );
        let mut top = rect.top() + 1.0;
        for (galley, color, block_height, has_line_above, has_line_below) in laid_out {
            if has_line_above {
                painter.hline(rect.x_range(), top + 0.5, border);
            }
            if has_line_below {
                painter.hline(rect.x_range(), top + block_height - 0.5, border);
            }
            let space = block_height - galley.size().y;
            let position = pos2(rect.left() + 1.0 + PADDING.x, top + space / 2.0);
            painter.galley(position, galley, color);
            top += block_height;
        }
        if let Some(share) = progress {
            let size = vec2((rect.width() - 2.0) * share, PROGRESS_HEIGHT);
            let bar = Rect::from_min_size(pos2(rect.left() + 1.0, top), size);
            painter.rect_filled(bar, CornerRadius::ZERO, DARK.text);
        }
    });
}

/// The blocks of the box, and the share of the progress of what the train does by itself. Empty, and
/// without any allocation, when there is nothing to say.
fn current_messages(state: &GameState) -> (Vec<Message>, Option<f32>) {
    let simulation = &state.simulation;
    let mut messages = Vec::new();
    let Some(train) = simulation.player_train() else {
        return (messages, None);
    };
    let large_heading = || FontId::new(LARGE_SIZE, heading_font().family);
    let message = |text: String, font, color| Message {
        text,
        font,
        color,
        has_line_above: false,
        has_line_below: false,
    };

    let is_refusal_recent = simulation
        .refused_at
        .is_some_and(|instant| instant.elapsed() < REFUSAL_DURATION);
    if let Some(refusal) = simulation
        .last_refusal
        .as_ref()
        .filter(|_| is_refusal_recent)
    {
        let font = FontId::proportional(LARGE_SIZE);
        messages.push(Message {
            has_line_below: true,
            ..message(refusal.clone(), font, DARK.text)
        });
    }
    if let Some(failure) = simulation.failure_message() {
        messages.push(message(failure, large_heading(), DARK.warning));
    }
    // A parked train says nothing.
    if train
        .position(control_names::POWER)
        .is_some_and(|power| power > 0.0)
    {
        messages.extend(
            train
                .blocked_by()
                .map(|reason| message(reason.to_owned(), large_heading(), DARK.warning)),
        );
    }
    let activity = train.activity();
    if messages.is_empty() && activity.is_none() {
        return (messages, None);
    }
    let mut handling = match simulation.handling {
        Handling::Easy => "Easy handling".to_owned(),
        Handling::Manual => "Manual handling".to_owned(),
    };
    let mut progress = None;
    if let Some((text, activity)) = activity {
        let (step, step_count) = (activity.step, activity.step_count);
        handling = format!("{handling}. {text}, step {step} of {step_count}");
        progress = Some(step as f32 / step_count.max(1) as f32);
    }
    // One line between two blocks: the block above may already have drawn it.
    let has_line_above = messages.last().is_some_and(|above| !above.has_line_below);
    messages.push(Message {
        has_line_above,
        ..message(handling, text_font(), DARK.muted)
    });
    (messages, progress)
}
