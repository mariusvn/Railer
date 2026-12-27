//! Over the driving screen. Mockup: the dialog of docs/ui-mockups/driving.html.

use egui::{
    Area, Color32, Context, CornerRadius, Id, Order, Rect, Sense, Stroke, StrokeKind, pos2, vec2,
};

use super::style::DARK;
use super::widgets::{ButtonKind, FIELD_HEIGHT, WINDOW_PADDING, show_button, show_caption};
use crate::game::{PlayerCommand, Screen};

const WIDTH: f32 = 260.0;
const CAPTION_HEIGHT: f32 = 31.0;
const BUTTON_STEP: f32 = 34.0;

pub fn show_pause_menu(context: &Context, can_restart: bool, commands: &mut Vec<PlayerCommand>) {
    let screen = context.content_rect();
    Area::new(Id::unique("pause menu"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .default_size(screen.size())
        .fade_in(false)
        .show(context, |ui| {
            // Takes the clicks meant for what lies behind.
            ui.allocate_rect(screen, Sense::click());
            let shade = Color32::from_rgba_unmultiplied(12, 16, 17, 128);
            ui.painter().rect_filled(screen, CornerRadius::ZERO, shade);

            let height =
                2.0 + CAPTION_HEIGHT + 2.0 * WINDOW_PADDING + 4.0 * BUTTON_STEP + FIELD_HEIGHT;
            let top_left = (screen.center() - vec2(WIDTH, height) / 2.0).round();
            let dialog = Rect::from_min_size(top_left, vec2(WIDTH, height));
            ui.painter().rect(
                dialog,
                CornerRadius::ZERO,
                DARK.window,
                Stroke::new(1.0, DARK.border),
                StrokeKind::Inside,
            );
            let inside = dialog.shrink(1.0);
            let caption = Rect::from_min_size(inside.min, vec2(inside.width(), CAPTION_HEIGHT));
            show_caption(ui, caption, "Paused", &DARK);

            let restart_kind = if can_restart {
                ButtonKind::Normal
            } else {
                ButtonKind::Disabled
            };
            for (index, (text, kind, command)) in [
                (
                    "Resume",
                    ButtonKind::Primary,
                    PlayerCommand::ShowScreen(Screen::Driving),
                ),
                (
                    "Photo mode",
                    ButtonKind::Normal,
                    PlayerCommand::ShowScreen(Screen::Photo),
                ),
                (
                    "Options",
                    ButtonKind::Normal,
                    PlayerCommand::ShowScreen(Screen::Options),
                ),
                ("Restart trip", restart_kind, PlayerCommand::RestartTrip),
                (
                    "End trip",
                    ButtonKind::Normal,
                    PlayerCommand::ShowScreen(Screen::Launcher),
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let top = caption.bottom() + WINDOW_PADDING + index as f32 * BUTTON_STEP;
                let button = Rect::from_min_max(
                    pos2(inside.left() + WINDOW_PADDING, top),
                    pos2(inside.right() - WINDOW_PADDING, top + FIELD_HEIGHT),
                );
                if show_button(ui, button, text, text, kind, &DARK) {
                    commands.push(command);
                }
            }
        });
}
