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
/// During which `Get unstuck` waits for its second click.
const SURE_SECONDS: f64 = 3.0;
const UNSTUCK_WIDTH: f32 = 290.0;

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
    let has_company = state.company.is_some();
    let has_train = state.simulation.player_train().is_some();
    // A test drive of the editor has no trip on a route.
    let has_trip = has_company || state.current_trip.is_some();
    let asked_id = Id::unique("unstuck asked");
    let now = context.input(|input| input.time);
    let is_sure_asked = context
        .data(|data| data.get_temp::<f64>(asked_id))
        .is_some_and(|at| now - at < SURE_SECONDS);

    let mut buttons = vec![(
        "Resume",
        ButtonKind::Primary,
        PlayerCommand::ShowScreen(Screen::Driving),
    )];
    let mut add = |is_shown: bool, text, command| {
        if is_shown {
            buttons.push((text, ButtonKind::Normal, command));
        }
    };
    // A company saves by itself.
    let has_saves = !has_company && has_trip;
    add(has_saves, "Save trip", PlayerCommand::SaveTrip);
    add(
        has_saves,
        "Saved trips",
        PlayerCommand::ShowScreen(Screen::Saves),
    );
    add(
        !has_company || has_train,
        "Photo mode",
        PlayerCommand::ShowScreen(Screen::Photo),
    );
    add(true, "Options", PlayerCommand::ShowScreen(Screen::Options));
    add(
        has_trip && (!has_company || has_train),
        "Your train",
        PlayerCommand::Press(Action::Shunting),
    );
    add(
        has_trip,
        "Map and contracts",
        PlayerCommand::Press(Action::TrafficMap),
    );
    if has_company {
        let title = if is_sure_asked {
            "Sure? Contracts are given up"
        } else {
            "Get unstuck"
        };
        add(true, title, PlayerCommand::Unstuck);
        add(
            true,
            "Save and leave",
            PlayerCommand::ShowScreen(Screen::Launcher),
        );
    } else {
        add(true, "Restart trip", PlayerCommand::RestartTrip);
        add(
            true,
            "End trip",
            PlayerCommand::ShowScreen(Screen::Launcher),
        );
        if state.current_trip.is_none()
            && let Some(restart) = buttons.iter_mut().find(|button| button.0 == "Restart trip")
        {
            restart.1 = ButtonKind::Disabled;
        }
    }

    let width = if has_company { UNSTUCK_WIDTH } else { WIDTH };
    let height = 2.0 * WINDOW_PADDING + (buttons.len() - 1) as f32 * BUTTON_STEP + FIELD_HEIGHT;
    show_dialog(context, "Paused", vec2(width, height), |ui, content| {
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
                        Action::Shunting => state.panels.shunting,
                        _ => state.panels.traffic_map,
                    };
                    if is_open {
                        continue;
                    }
                }
                if matches!(command, PlayerCommand::Unstuck) {
                    if !is_sure_asked {
                        ui.data_mut(|data| data.insert_temp(asked_id, now));
                        continue;
                    }
                    ui.data_mut(|data| data.remove::<f64>(asked_id));
                    commands.push(PlayerCommand::ShowScreen(Screen::Driving));
                }
                commands.push(command);
            }
        }
    });
}
