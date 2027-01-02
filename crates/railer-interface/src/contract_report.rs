//! What a contract that was handed in paid, and why.

use egui::{Align2, Context, FontId, Key, Rect, pos2, vec2};
use railer_game::game::PlayerCommand;
use railer_sim::contracts::FinishedContract;
use railer_sim::load_condition::LossCause;
use railer_widgets::style::{DARK, heading_font};
use railer_widgets::widgets::{
    ButtonKind, FIELD_HEIGHT, FOOTER_HEIGHT, WINDOW_PADDING, show_text, show_text_in,
};

use super::money_text;
use super::next_trip::{keyed_button_width, show_keyed_button};
use super::pause_menu::show_dialog;

const WIDTH: f32 = 480.0;
const TITLE_HEIGHT: f32 = 24.0;
const PAY_HEIGHT: f32 = 44.0;
const PAY_SIZE: f32 = 32.0;
const LINE_HEIGHT: f32 = 22.0;

pub(super) fn cause_text(cause: LossCause) -> &'static str {
    match cause {
        LossCause::HardBraking => "Hard braking",
        LossCause::EmergencyBraking => "Emergency braking",
        LossCause::Shock => "Hit too hard",
        LossCause::SideForce => "Curve or switch too fast",
        LossCause::Jolt => "Jolt",
        LossCause::Time => "Too long on the way",
    }
}

pub(super) fn show_contract_report(
    context: &Context,
    finished: &FinishedContract,
    commands: &mut Vec<PlayerCommand>,
) {
    let mut lines = vec![format!(
        "Client pays {}  x  your share {:.0} %  x  condition {:.0} %",
        money_text(finished.price),
        finished.share * 100.0,
        finished.condition.share * 100.0
    )];
    let causes = [
        LossCause::HardBraking,
        LossCause::EmergencyBraking,
        LossCause::Shock,
        LossCause::SideForce,
        LossCause::Jolt,
        LossCause::Time,
    ];
    for cause in causes {
        let shares: Vec<f64> = finished
            .condition
            .losses
            .iter()
            .filter(|loss| loss.cause == cause)
            .map(|loss| loss.share)
            .collect();
        if !shares.is_empty() {
            let percent = shares.iter().sum::<f64>() * 100.0;
            lines.push(format!(
                "{}: {} times, -{percent:.0} %",
                cause_text(cause),
                shares.len()
            ));
        }
    }
    if lines.len() == 1 {
        lines.push("No damage.".to_owned());
    }
    for stop in finished.stops.iter().filter(|stop| !stop.is_served) {
        lines.push(format!("Stop missed: {}", stop.station));
    }

    let height = TITLE_HEIGHT
        + PAY_HEIGHT
        + LINE_HEIGHT * lines.len() as f32
        + 2.0 * WINDOW_PADDING
        + FOOTER_HEIGHT;
    if context.input(|input| input.key_pressed(Key::Escape)) {
        commands.push(PlayerCommand::CloseReport);
    }
    let heading = if finished.is_given_up {
        "Contract given up"
    } else {
        "Contract handed in"
    };
    show_dialog(context, heading, vec2(WIDTH, height), |ui, content| {
        let left = content.left() + WINDOW_PADDING;
        let mut y = content.top() + WINDOW_PADDING + TITLE_HEIGHT / 2.0;
        show_text(
            ui,
            pos2(left, y),
            Align2::LEFT_CENTER,
            &finished.title,
            DARK.text,
        );
        y += (TITLE_HEIGHT + PAY_HEIGHT) / 2.0;
        show_text_in(
            ui,
            pos2(left, y),
            Align2::LEFT_CENTER,
            &money_text(finished.total),
            FontId::new(PAY_SIZE, heading_font().family),
            DARK.text,
        );
        y += PAY_HEIGHT / 2.0 + LINE_HEIGHT / 2.0;
        for (index, line) in lines.iter().enumerate() {
            let color = if index == 0 { DARK.muted } else { DARK.text };
            show_text(ui, pos2(left, y), Align2::LEFT_CENTER, line, color);
            y += LINE_HEIGHT;
        }

        let footer = content.with_min_y(content.bottom() - FOOTER_HEIGHT);
        let width = keyed_button_width(ui, "Close", "Esc");
        let close = Rect::from_min_size(
            pos2(
                footer.right() - WINDOW_PADDING - width,
                footer.center().y - FIELD_HEIGHT / 2.0,
            ),
            vec2(width, FIELD_HEIGHT),
        );
        if show_keyed_button(ui, close, "Close", "Esc", ButtonKind::Primary) {
            commands.push(PlayerCommand::CloseReport);
        }
    });
}
