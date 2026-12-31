//! The panel of the player's train: its vehicles, to couple and uncouple.

use std::sync::Arc;

use egui::{
    Align, Align2, Color32, Context, CornerRadius, LayerId, Layout, Pos2, Rect, ScrollArea, Sense,
    Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use winit::keyboard::KeyCode;

use super::next_trip::{
    CRAWLING_SPEED, MOVING_SPEED, keyed_button_width, show_keyed_button, touched_train,
};
use super::{VIEW_MARGIN, show_fixed_area};
use railer_game::game::{GameState, PlayerCommand};
use railer_play::actions::Action;
use railer_widgets::style::{DARK, heading_font, text_font};
use railer_widgets::widgets::{
    ButtonKind, FIELD_HEIGHT, FOOTER_HEIGHT, WINDOW_PADDING, child_ui, show_button, show_text,
    show_text_in, show_text_within,
};

const WIDTH: f32 = 480.0;
const CAPTION_HEIGHT: f32 = 39.0;
const HEAD_HEIGHT: f32 = 28.0;
const ROW_HEIGHT: f32 = 32.0;
const SHORTEST_LIST: f32 = 64.0;
const TALLEST_LIST: f32 = 272.0;
const ROW_PADDING: f32 = 10.0;
const COLUMN_GAP: f32 = 8.0;
const BODY_WIDTH: f32 = 22.0;
const LENGTH_WIDTH: f32 = 70.0;
const UNCOUPLE_WIDTH: f32 = 100.0;
const UNCOUPLE_HEIGHT: f32 = 24.0;
const NOTE_PADDING: f32 = 10.0;

#[derive(Default)]
pub struct ShuntingPanel {
    is_open: bool,
    /// Escape, until the panel is drawn.
    is_escape_pressed: bool,
    /// Still down: its repeats are not for the train either.
    held_key: Option<KeyCode>,
}

impl ShuntingPanel {
    pub fn reset(&mut self) {
        let held_key = self.held_key;
        *self = Self {
            held_key,
            ..Default::default()
        };
    }

    /// Returns true when the key is for the open panel.
    pub fn take_key(&mut self, key: KeyCode, is_pressed: bool) -> bool {
        if self.held_key == Some(key) {
            if !is_pressed {
                self.held_key = None;
            }
            return is_pressed;
        }
        let is_taken = is_pressed && self.is_open && key == KeyCode::Escape;
        if is_taken {
            self.is_escape_pressed = true;
            self.held_key = Some(key);
        }
        is_taken
    }

    pub fn show(
        &mut self,
        context: &Context,
        top_right: Pos2,
        largest_height: f32,
        state: &GameState,
        commands: &mut Vec<PlayerCommand>,
    ) {
        let simulation = &state.simulation;
        let Some(train) = simulation.player_train() else {
            return;
        };
        self.is_open = true;
        let speed = train.speed().abs();
        let is_moving = speed >= MOVING_SPEED;
        let touched = (speed < CRAWLING_SPEED)
            .then(|| touched_train(state))
            .flatten();
        let can_couple = touched.is_some();

        let (note, note_color) = if is_moving {
            ("Stop the train first.".to_owned(), DARK.warning)
        } else if let Some(touched) = touched {
            (format!("{touched}."), DARK.muted)
        } else {
            let map_key = super::status_bar::key_text(state, Action::TrafficMap);
            let what = if state.company.is_some() {
                "Set the switches"
            } else {
                "Set your route"
            };
            (format!("{what} on the map ({map_key})."), DARK.muted)
        };

        let width = WIDTH.min(context.content_rect().width() - 2.0 * VIEW_MARGIN);
        let painter = context.layer_painter(LayerId::background());
        let text_width_inside = width - 2.0 - 2.0 * WINDOW_PADDING;
        let note = painter.layout(note, text_font(), note_color, text_width_inside);
        let note_height = note.size().y + 2.0 * NOTE_PADDING;

        // Borders of the panel and of the list.
        let fixed_height = 4.0 + CAPTION_HEIGHT + HEAD_HEIGHT + note_height + FOOTER_HEIGHT;
        let train_height = (train.vehicles.len() as f32 * ROW_HEIGHT)
            .clamp(SHORTEST_LIST, TALLEST_LIST)
            .min((largest_height - fixed_height).max(SHORTEST_LIST));
        let rect = Rect::from_min_size(
            top_right - vec2(width, 0.0),
            vec2(width, (fixed_height + train_height).round()),
        );

        let mut uncoupled_after = None;
        let mut is_couple_asked = false;
        let mut is_close_asked = std::mem::take(&mut self.is_escape_pressed);
        show_fixed_area(context, "shunting", rect, |ui| {
            ui.painter().rect(
                rect,
                CornerRadius::ZERO,
                DARK.window,
                Stroke::new(1.0, DARK.border),
                StrokeKind::Inside,
            );
            let inside = rect.shrink(1.0);
            let border = Stroke::new(1.0, DARK.border);

            let caption = Rect::from_min_size(inside.min, vec2(inside.width(), CAPTION_HEIGHT));
            ui.painter()
                .rect_filled(caption, CornerRadius::ZERO, DARK.caption);
            ui.painter()
                .hline(caption.x_range(), caption.bottom() - 0.5, border);
            show_text_in(
                ui,
                caption.left_center() + vec2(WINDOW_PADDING, 0.0),
                Align2::LEFT_CENTER,
                "Your train",
                heading_font(),
                DARK.text,
            );
            let close_width = keyed_button_width(ui, "Close", "Esc");
            let close = Rect::from_min_size(
                pos2(caption.right() - close_width, caption.top() + 5.0),
                vec2(close_width, FIELD_HEIGHT),
            );
            is_close_asked |= show_keyed_button(ui, close, "Close", "Esc", ButtonKind::Bare);

            let left = inside.left() + WINDOW_PADDING;
            let right = inside.right() - WINDOW_PADDING;
            let head_center = caption.bottom() + HEAD_HEIGHT / 2.0;
            show_text(
                ui,
                pos2(left, head_center),
                Align2::LEFT_CENTER,
                "From the front",
                DARK.muted,
            );
            let length = format!("{:.0} m", train.length());
            let length_place = pos2(right, head_center);
            show_text(ui, length_place, Align2::RIGHT_CENTER, &length, DARK.muted);

            let train_list = Rect::from_min_size(
                pos2(inside.left(), caption.bottom() + HEAD_HEIGHT + 1.0),
                vec2(inside.width(), train_height.round()),
            );
            show_list(ui, train_list, "shunting train", |ui| {
                let vehicle_count = train.vehicles.len();
                let rows = train.vehicles.iter().zip(simulation.vehicle_names());
                for (index, (vehicle, name)) in rows.enumerate() {
                    let size = vec2(train_list.width(), ROW_HEIGHT);
                    let row = ui.allocate_exact_size(size, Sense::hover()).0;
                    let is_last = index + 1 == vehicle_count;
                    let is_driven = index == train.leading_vehicle_index();
                    show_body(ui, row, is_driven, is_last);
                    let button = Rect::from_min_size(
                        pos2(
                            row.right() - ROW_PADDING - UNCOUPLE_WIDTH,
                            row.center().y - UNCOUPLE_HEIGHT / 2.0,
                        ),
                        vec2(UNCOUPLE_WIDTH, UNCOUPLE_HEIGHT),
                    );
                    let length_right = button.left() - COLUMN_GAP;
                    let name_rect = Rect::from_min_max(
                        pos2(
                            row.left() + ROW_PADDING + BODY_WIDTH + COLUMN_GAP,
                            row.top(),
                        ),
                        pos2(length_right - LENGTH_WIDTH - COLUMN_GAP, row.bottom()),
                    );
                    show_text_within(ui, name_rect, name, DARK.text);
                    let length = format!("{:.1} m", vehicle.shape.length);
                    let place = pos2(length_right, row.center().y);
                    show_text(ui, place, Align2::RIGHT_CENTER, &length, DARK.muted);
                    let kind = if is_moving {
                        ButtonKind::Disabled
                    } else {
                        ButtonKind::Normal
                    };
                    let name = format!("uncouple {index}");
                    if !is_last && show_button(ui, button, &name, "Uncouple", kind, &DARK) {
                        uncoupled_after = Some(index);
                    }
                }
            });

            let note_top = train_list.bottom() + 1.0 + NOTE_PADDING;
            ui.painter()
                .galley(pos2(left, note_top), Arc::clone(&note), note_color);

            let footer_top = inside.bottom() - FOOTER_HEIGHT;
            ui.painter()
                .hline(inside.x_range(), footer_top + 0.5, border);
            let couple_key = super::status_bar::key_text(state, Action::Couple);
            let couple_width = keyed_button_width(ui, "Couple", &couple_key);
            let couple = Rect::from_min_size(
                pos2(right - couple_width, footer_top + 11.0),
                vec2(couple_width, FIELD_HEIGHT),
            );
            let couple_kind = if can_couple {
                ButtonKind::Normal
            } else {
                ButtonKind::Disabled
            };
            is_couple_asked = show_keyed_button(ui, couple, "Couple", &couple_key, couple_kind);
        });

        if is_close_asked {
            commands.push(PlayerCommand::Press(Action::Shunting));
        } else if is_couple_asked {
            commands.push(PlayerCommand::Press(Action::Couple));
        } else if let Some(after_vehicle) = uncoupled_after {
            commands.push(PlayerCommand::Uncouple(after_vehicle));
        }
    }
}

fn show_list(ui: &mut Ui, rect: Rect, name: &str, add_rows: impl FnOnce(&mut Ui)) {
    let border = Stroke::new(1.0, DARK.border);
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, DARK.field);
    ui.painter().hline(rect.x_range(), rect.top() - 0.5, border);
    ui.painter()
        .hline(rect.x_range(), rect.bottom() + 0.5, border);
    let mut list_ui = child_ui(ui, rect.min, rect.size(), Layout::top_down(Align::Min));
    list_ui.spacing_mut().item_spacing = Vec2::ZERO;
    ScrollArea::vertical()
        .id_salt(name)
        .max_height(rect.height())
        .auto_shrink(false)
        .show(&mut list_ui, add_rows);
}

/// A vehicle, with the coupler that follows it.
fn show_body(ui: &Ui, row: Rect, is_driven: bool, is_last: bool) {
    let left = row.left() + ROW_PADDING;
    let body = Rect::from_min_max(
        pos2(left + 5.0, row.top() + 3.0),
        pos2(left + 17.0, row.bottom() - 3.0),
    );
    let (fill, border) = if is_driven {
        (DARK.text, DARK.text)
    } else {
        (Color32::TRANSPARENT, DARK.muted)
    };
    ui.painter().rect(
        body,
        CornerRadius::ZERO,
        fill,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    if !is_last {
        let coupler = Rect::from_min_size(pos2(left + 10.0, row.bottom() - 3.0), vec2(2.0, 6.0));
        ui.painter()
            .rect_filled(coupler, CornerRadius::ZERO, DARK.muted);
    }
}
