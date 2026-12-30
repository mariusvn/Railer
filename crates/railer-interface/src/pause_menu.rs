//! Over the driving screen. Mockup: the dialog of docs/ui-mockups/driving.html.

use egui::{
    Area, Color32, Context, CornerRadius, Id, Order, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
    pos2, vec2,
};

use railer_game::game::{GameState, PlayerCommand, Screen};
use railer_play::actions::Action;
use railer_widgets::style::DARK;
use railer_widgets::widgets::{
    ButtonKind, FIELD_HEIGHT, WINDOW_PADDING, show_button, show_caption,
};

const WIDTH: f32 = 260.0;
const CAPTION_HEIGHT: f32 = 31.0;
const BUTTON_STEP: f32 = 34.0;

/// In the middle of the driving screen, which gets darker. `size` leaves out the caption, but not the
/// borders on the sides. The contents get the place below the caption.
pub fn show_dialog(
    context: &Context,
    title: &str,
    size: Vec2,
    add_contents: impl FnOnce(&mut Ui, Rect),
) {
    let screen = context.content_rect();
    Area::new(Id::unique("dialog"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .default_size(screen.size())
        .fade_in(false)
        .show(context, |ui| {
            // Takes the clicks meant for what lies behind.
            ui.allocate_rect(screen, Sense::click());
            let shade = Color32::from_rgba_unmultiplied(12, 16, 17, 128);
            ui.painter().rect_filled(screen, CornerRadius::ZERO, shade);

            let size = size + vec2(0.0, 2.0 + CAPTION_HEIGHT);
            let top_left = (screen.center() - size / 2.0).round();
            let dialog = Rect::from_min_size(top_left, size);
            ui.painter().rect(
                dialog,
                CornerRadius::ZERO,
                DARK.window,
                Stroke::new(1.0, DARK.border),
                StrokeKind::Inside,
            );
            let inside = dialog.shrink(1.0);
            let caption = Rect::from_min_size(inside.min, vec2(inside.width(), CAPTION_HEIGHT));
            show_caption(ui, caption, title, &DARK);
            add_contents(ui, inside.with_min_y(caption.bottom()));
        });
}

pub fn show_pause_menu(context: &Context, state: &GameState, commands: &mut Vec<PlayerCommand>) {
    let can_restart = state.current_trip.is_some();
    let restart_kind = if can_restart {
        ButtonKind::Normal
    } else {
        ButtonKind::Disabled
    };
    let mut buttons = vec![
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
    ];
    // Above those that leave the trip. A test drive of the editor has no trip on a route.
    if state.current_trip.is_some() {
        buttons.insert(
            3,
            (
                "Next mission",
                ButtonKind::Normal,
                PlayerCommand::Press(Action::NextTrip),
            ),
        );
        if state.simulation.has_sidings() {
            buttons.insert(
                4,
                (
                    "Shunting",
                    ButtonKind::Normal,
                    PlayerCommand::Press(Action::Shunting),
                ),
            );
        }
        buttons.insert(
            4 + usize::from(state.simulation.has_sidings()),
            (
                "Trains on the line",
                ButtonKind::Normal,
                PlayerCommand::Press(Action::TrafficMap),
            ),
        );
        buttons.splice(
            1..1,
            [
                ("Save trip", ButtonKind::Normal, PlayerCommand::SaveTrip),
                (
                    "Saved trips",
                    ButtonKind::Normal,
                    PlayerCommand::ShowScreen(Screen::Saves),
                ),
            ],
        );
    }
    let height = 2.0 * WINDOW_PADDING + (buttons.len() - 1) as f32 * BUTTON_STEP + FIELD_HEIGHT;
    show_dialog(context, "Paused", vec2(WIDTH, height), |ui, content| {
        for (index, (text, kind, command)) in buttons.into_iter().enumerate() {
            let top = content.top() + WINDOW_PADDING + index as f32 * BUTTON_STEP;
            let button = Rect::from_min_max(
                pos2(content.left() + WINDOW_PADDING, top),
                pos2(content.right() - WINDOW_PADDING, top + FIELD_HEIGHT),
            );
            if show_button(ui, button, text, text, kind, &DARK) {
                if let PlayerCommand::Press(action) = command {
                    commands.push(PlayerCommand::ShowScreen(Screen::Driving));
                    // The action toggles: an open panel stays open.
                    let is_open = match action {
                        Action::NextTrip => state.panels.next_trip,
                        Action::Shunting => state.panels.shunting,
                        _ => state.panels.traffic_map,
                    };
                    if is_open {
                        continue;
                    }
                }
                commands.push(command);
            }
        }
    });
}
