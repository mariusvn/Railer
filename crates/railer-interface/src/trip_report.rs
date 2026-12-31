//! The mark of a mission that is over. Mockup: docs/ui-mockups/trip-report.html.

use egui::{
    Align, Align2, Color32, Context, CornerRadius, FontId, Key, Layout, Rect, ScrollArea, Sense,
    Stroke, Ui, Vec2, pos2, vec2,
};

use super::money_text;
use super::next_trip::{keyed_button_width, short_time, show_keyed_button, track_name};
use super::pause_menu::show_dialog;
use railer_game::game::PlayerCommand;
use railer_sim::economy::{Pay, Supply};
use railer_sim::mission::FinishedMission;
use railer_sim::trip_report::{EmergencyCause, Mark, StopReport, TripReport, mark};
use railer_widgets::style::{DARK, heading_font, text_font};
use railer_widgets::widgets::{
    ButtonKind, FIELD_HEIGHT, FOOTER_HEIGHT, PRIMARY_BUTTON_WIDTH, WINDOW_PADDING, child_ui,
    show_text, show_text_in,
};

/// Inside the borders.
const WIDTH: f32 = 638.0;
const MARK_WIDTH: f32 = 130.0;
const MARK_SIZE: f32 = 44.0;
const SHORTEST_RESULT: f32 = 84.0;
const TALLEST_RESULT: f32 = 220.0;
const LOSS_HEIGHT: f32 = 24.0;
const LOSSES_PADDING_Y: f32 = 10.0;
const HEAD_HEIGHT: f32 = 28.0;
const ROW_HEIGHT: f32 = 28.0;
const TALLEST_STOPS: f32 = 220.0;
/// With the pay below, so that the dialog stays in the window.
const TALLEST_STOPS_WITH_PAY: f32 = 140.0;
const PAY_LINE_HEIGHT: f32 = 20.0;
const PAY_TOTAL_HEIGHT: f32 = 34.0;
const PAY_TOTAL_SIZE: f32 = 24.0;
const PAY_WIDTH: f32 = 320.0;
/// Of the columns: stop, planned, arrived, stop board, doors.
const COLUMN_WIDTHS: [f32; 5] = [258.0, 80.0, 80.0, 100.0, 120.0];
/// Those of the times and of the distance.
const NUMBER_COLUMNS: std::ops::Range<usize> = 1..4;
const CELL_PADDING: f32 = 12.0;
const FACTS_HEIGHT: f32 = 93.0;
const FACT_HEIGHT: f32 = 19.6;
const FACT_SPACING: f32 = 5.0;
const FACT_COLUMN_GAP: f32 = 10.0;
const FACT_NAME_WIDTHS: [f32; 2] = [136.0, 110.0];
const FACT_VALUE_WIDTH: f32 = 169.0;
const BUTTON_SPACING: f32 = 8.0;

pub fn show_trip_report(
    context: &Context,
    finished: &FinishedMission,
    has_company: bool,
    commands: &mut Vec<PlayerCommand>,
) {
    let report = &finished.report;
    let pay = has_company.then_some(&finished.pay);
    let is_lent = pay.is_some_and(|pay| pay.share == Supply::LentTrain.share());
    let Mark { points, losses } = mark(report);
    let losses_height = 2.0 * LOSSES_PADDING_Y + LOSS_HEIGHT * losses.len().max(1) as f32;
    let result_height = losses_height.clamp(SHORTEST_RESULT, TALLEST_RESULT);
    // A mission that only shunts has no stop to show.
    let stops_height = if report.stops.is_empty() {
        1.0
    } else {
        let tallest = if has_company {
            TALLEST_STOPS_WITH_PAY
        } else {
            TALLEST_STOPS
        };
        (2.0 + HEAD_HEIGHT + ROW_HEIGHT * report.stops.len() as f32).min(tallest)
    };
    let pay_height = pay.map_or(0.0, |_| {
        4.0 * PAY_LINE_HEIGHT + PAY_TOTAL_HEIGHT + 2.0 * CELL_PADDING
    });
    let height = result_height + stops_height + FACTS_HEIGHT + pay_height + FOOTER_HEIGHT;

    if context.input(|input| input.key_pressed(Key::Escape)) {
        commands.push(PlayerCommand::CloseReport);
    }
    if context.input(|input| input.key_pressed(Key::N)) {
        commands.push(PlayerCommand::NextMission);
    }

    let heading = format!("Mission over: {}", finished.title);
    show_dialog(context, &heading, vec2(WIDTH, height), |ui, content| {
        let border = Stroke::new(1.0, DARK.border);
        let result = Rect::from_min_size(content.min, vec2(content.width(), result_height));
        let mark_right = result.left() + MARK_WIDTH;
        ui.painter()
            .vline(mark_right - 0.5, result.y_range(), border);
        let font = FontId::new(MARK_SIZE, heading_font().family);
        let points_rect = show_text_in(
            ui,
            result.min + vec2(CELL_PADDING, 14.0),
            Align2::LEFT_TOP,
            &points.to_string(),
            font,
            DARK.text,
        );
        show_text(
            ui,
            pos2(points_rect.right() + 4.0, points_rect.bottom() - 6.0),
            Align2::LEFT_BOTTOM,
            "/ 100",
            DARK.muted,
        );

        let list = result
            .with_min_x(mark_right)
            .shrink2(vec2(CELL_PADDING, LOSSES_PADDING_Y));
        let mut losses_ui = list_ui(ui, list);
        ScrollArea::vertical()
            .id_salt("losses")
            .auto_shrink(false)
            .show(&mut losses_ui, |ui| {
                if losses.is_empty() {
                    let row = allocate(ui, LOSS_HEIGHT);
                    let position = row.left_center();
                    show_text(ui, position, Align2::LEFT_CENTER, "No fault.", DARK.muted);
                }
                for loss in &losses {
                    let row = allocate(ui, LOSS_HEIGHT);
                    let position = row.left_center();
                    show_text(ui, position, Align2::LEFT_CENTER, &loss.reason, DARK.text);
                    let points = format!("-{}", loss.points);
                    let position = row.right_center();
                    show_text(ui, position, Align2::RIGHT_CENTER, &points, DARK.text);
                }
            });

        let stops = Rect::from_min_size(
            pos2(content.left(), result.bottom()),
            vec2(content.width(), stops_height),
        );
        ui.painter()
            .rect_filled(stops, CornerRadius::ZERO, DARK.field);
        ui.painter()
            .hline(stops.x_range(), stops.top() + 0.5, border);
        ui.painter()
            .hline(stops.x_range(), stops.bottom() - 0.5, border);
        if !report.stops.is_empty() {
            show_stops(ui, stops.shrink2(vec2(0.0, 1.0)), &report.stops);
        }

        show_facts(ui, stops.left_bottom(), report);
        if let Some(pay) = pay {
            let area = Rect::from_min_size(
                stops.left_bottom() + vec2(0.0, FACTS_HEIGHT),
                vec2(content.width(), pay_height),
            );
            ui.painter().hline(area.x_range(), area.top() + 0.5, border);
            show_pay(ui, area.shrink(CELL_PADDING), pay, finished.points);
        }

        let footer = content.with_min_y(content.bottom() - FOOTER_HEIGHT);
        ui.painter()
            .hline(footer.x_range(), footer.top() + 0.5, border);
        let top = footer.center().y - FIELD_HEIGHT / 2.0;
        let next_width = keyed_button_width(ui, "Next contract", "N").max(PRIMARY_BUTTON_WIDTH);
        let next = Rect::from_min_size(
            pos2(footer.right() - WINDOW_PADDING - next_width, top),
            vec2(next_width, FIELD_HEIGHT),
        );
        let close_title = if is_lent { "Back to the map" } else { "Close" };
        let close_width = keyed_button_width(ui, close_title, "Esc");
        let close = Rect::from_min_size(
            pos2(next.left() - BUTTON_SPACING - close_width, top),
            vec2(close_width, FIELD_HEIGHT),
        );
        if show_keyed_button(ui, close, close_title, "Esc", ButtonKind::Normal) {
            commands.push(PlayerCommand::CloseReport);
        }
        if show_keyed_button(ui, next, "Next contract", "N", ButtonKind::Primary) {
            commands.push(PlayerCommand::NextMission);
        }
    });
}

/// From what the client paid to what the player earns.
fn show_pay(ui: &Ui, area: Rect, pay: &Pay, points: u32) {
    let share = pay.price * pay.share;
    let lines = [
        ("Client paid".to_owned(), pay.price),
        (format!("Your share ({:.0} %)", pay.share * 100.0), share),
        (
            format!("Driving ({points}/100)"),
            share * (pay.mark_share - 1.0),
        ),
        ("Energy".to_owned(), -pay.energy),
    ];
    let right = area.left() + PAY_WIDTH;
    let mut y = area.top() + PAY_LINE_HEIGHT / 2.0;
    for (name, amount) in lines {
        show_text(
            ui,
            pos2(area.left(), y),
            Align2::LEFT_CENTER,
            &name,
            DARK.muted,
        );
        let position = pos2(right, y);
        let amount = money_text(amount);
        show_text(ui, position, Align2::RIGHT_CENTER, &amount, DARK.text);
        y += PAY_LINE_HEIGHT;
    }
    show_text_in(
        ui,
        pos2(area.left(), area.bottom() - PAY_TOTAL_HEIGHT / 2.0),
        Align2::LEFT_CENTER,
        &format!("You earn {}", money_text(pay.total)),
        FontId::new(PAY_TOTAL_SIZE, heading_font().family),
        DARK.text,
    );
}

fn show_stops(ui: &mut Ui, rect: Rect, stops: &[StopReport]) {
    let mut stops_ui = list_ui(ui, rect);
    ScrollArea::vertical()
        .id_salt("report stops")
        .auto_shrink(false)
        .show(&mut stops_ui, |ui| {
            let head = allocate(ui, HEAD_HEIGHT);
            let titles = ["Stop", "Planned", "Arrived", "Stop board", "Doors"];
            show_row(ui, head, titles.map(|title| (title.to_owned(), DARK.muted)));
            for stop in stops {
                let row = allocate(ui, ROW_HEIGHT);
                let is_missed = stop.arrival_seconds.is_none();
                let (doors, doors_color) = if is_missed {
                    ("", DARK.text)
                } else if stop.doors.is_wrong_side_opened {
                    ("Wrong side", DARK.warning)
                } else if stop.doors.is_right_side_opened {
                    ("Opened", DARK.text)
                } else {
                    ("Not opened", DARK.warning)
                };
                let (arrived, arrived_color) = stop.arrival_seconds.map_or_else(
                    || ("Missed".to_owned(), DARK.warning),
                    |seconds| (short_time(seconds), DARK.text),
                );
                let board = if is_missed {
                    String::new()
                } else {
                    format!("{:.0} m", stop.distance_to_end.abs())
                };
                let cells = [
                    (
                        format!("{}, track {}", stop.station, track_name(&stop.track)),
                        DARK.text,
                    ),
                    (
                        stop.planned_arrival_seconds
                            .map(short_time)
                            .unwrap_or_default(),
                        DARK.text,
                    ),
                    (arrived, arrived_color),
                    (board, DARK.text),
                    (doors.to_owned(), doors_color),
                ];
                show_row(ui, row, cells);
            }
        });
}

fn show_row(ui: &Ui, row: Rect, cells: [(String, Color32); 5]) {
    let mut left = row.left();
    for (index, ((text, color), width)) in cells.into_iter().zip(COLUMN_WIDTHS).enumerate() {
        let cell = Rect::from_min_size(pos2(left, row.top()), vec2(width, row.height()));
        left += width;
        let (position, anchor) = if NUMBER_COLUMNS.contains(&index) {
            (
                cell.right_center() - vec2(CELL_PADDING, 0.0),
                Align2::RIGHT_CENTER,
            )
        } else {
            (
                cell.left_center() + vec2(CELL_PADDING, 0.0),
                Align2::LEFT_CENTER,
            )
        };
        ui.painter_at(cell)
            .text(position, anchor, text, text_font(), color);
    }
}

fn show_facts(ui: &Ui, top_left: egui::Pos2, report: &TripReport) {
    let brakings = &report.emergency_brakings;
    let emergency_brakings = match brakings.as_slice() {
        [] => "None".to_owned(),
        [braking] => format!(
            "1, {}, {:.0} km/h",
            cause_title(braking.cause),
            braking.kilometres_per_hour
        ),
        _ => brakings.len().to_string(),
    };
    let closed_signals = match report.closed_signals_passed {
        0 => "None passed".to_owned(),
        count => format!("{count} passed"),
    };
    let above_limit = if report.seconds_above_limit < 1.0 {
        "Never".to_owned()
    } else {
        format!(
            "{:.0} s, {:.0} km/h at most",
            report.seconds_above_limit, report.largest_excess_kilometres_per_hour
        )
    };
    let minutes = (report.end_seconds - report.departure_seconds) / 60.0;
    // By row, as in the mockup.
    let facts = [
        ("Distance", format!("{:.1} km", report.metres_run / 1000.0)),
        ("Time", format!("{minutes:.0} min")),
        ("Emergency brakings", emergency_brakings),
        ("Closed signals", closed_signals),
        ("Above the limit", above_limit),
        (
            "Energy used",
            format!("{:.0} kWh", report.energy_used_kilowatt_hours),
        ),
    ];
    for (index, (name, value)) in facts.into_iter().enumerate() {
        let column = index % 2;
        let mut left = top_left.x + CELL_PADDING;
        if column == 1 {
            left += FACT_NAME_WIDTHS[0] + FACT_VALUE_WIDTH + 2.0 * FACT_COLUMN_GAP;
        }
        let y = top_left.y
            + CELL_PADDING
            + (index / 2) as f32 * (FACT_HEIGHT + FACT_SPACING)
            + FACT_HEIGHT / 2.0;
        show_text(ui, pos2(left, y), Align2::LEFT_CENTER, name, DARK.muted);
        let position = pos2(left + FACT_NAME_WIDTHS[column] + FACT_COLUMN_GAP, y);
        show_text(ui, position, Align2::LEFT_CENTER, &value, DARK.text);
    }
}

fn cause_title(cause: EmergencyCause) -> &'static str {
    match cause {
        EmergencyCause::NotAcknowledged => "not acknowledged",
        EmergencyCause::ClosedSignalPassed => "signal passed",
        EmergencyCause::TooFast => "too fast",
        EmergencyCause::BrakingTooWeak => "braking too weak",
        EmergencyCause::Vigilance => "vigilance",
        EmergencyCause::PowerLost => "power lost",
        EmergencyCause::EmergencyButton => "emergency button",
    }
}

/// For rows that touch each other.
fn list_ui(ui: &mut Ui, rect: Rect) -> Ui {
    let mut rows_ui = child_ui(ui, rect.min, rect.size(), Layout::top_down(Align::Min));
    rows_ui.set_clip_rect(rect.intersect(ui.clip_rect()));
    rows_ui.spacing_mut().item_spacing = Vec2::ZERO;
    rows_ui
}

fn allocate(ui: &mut Ui, height: f32) -> Rect {
    let size = vec2(ui.available_width(), height);
    ui.allocate_exact_size(size, Sense::hover()).0
}
