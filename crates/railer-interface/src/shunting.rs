//! The panel of shunting. Mockup: docs/ui-mockups/shunting.html.

use std::sync::Arc;

use egui::{
    Align, Align2, Color32, Context, CornerRadius, LayerId, Layout, Pos2, Rect, ScrollArea, Sense,
    Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use railer_sim::format::vehicle::VehicleEnd;
use railer_sim::next_trip::PlannedTrip;
use winit::keyboard::KeyCode;

use super::next_trip::{
    CRAWLING_SPEED, MOVING_SPEED, keyed_button_width, show_keyed_button, touched_train,
};
use super::{VIEW_MARGIN, show_fixed_area};
use railer_game::game::{GameState, PlayerCommand};
use railer_play::actions::Action;
use railer_play::simulation::SidingState;
use railer_widgets::style::{DARK, heading_font, text_font};
use railer_widgets::widgets::{
    ButtonKind, FIELD_HEIGHT, FOOTER_HEIGHT, PRIMARY_BUTTON_WIDTH, WINDOW_PADDING, child_ui,
    show_button, show_text, show_text_in, show_text_within,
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
const THERE_WIDTH: f32 = 150.0;
const DISTANCE_WIDTH: f32 = 58.0;
const NOTE_PADDING: f32 = 10.0;

#[derive(Default)]
pub struct ShuntingPanel {
    is_open: bool,
    /// In `Simulation::sidings`.
    chosen: Option<usize>,
    /// Of the chosen siding only. Worked out again when missing.
    plan: Option<Result<PlannedTrip, String>>,
    /// Front distance, leading end and vehicle count of the train that the plan was made for.
    planned_for: Option<(f64, VehicleEnd, usize)>,
    /// Enter or Escape, until the panel is drawn.
    pressed_key: Option<KeyCode>,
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
        let is_taken = is_pressed
            && self.is_open
            && matches!(key, KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Escape);
        if is_taken {
            self.pressed_key = Some(key);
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
        self.plan_choice(state);
        let touched = (speed < CRAWLING_SPEED)
            .then(|| touched_train(state))
            .flatten();
        let can_couple = touched.is_some();
        let sidings = simulation.sidings();

        let (note, note_color) = if is_moving {
            ("Stop the train first.".to_owned(), DARK.warning)
        } else if let Some(Err(error)) = &self.plan {
            (error.clone(), DARK.warning)
        } else if let Some(Ok(plan)) = &self.plan {
            let mut sentences = Vec::new();
            if plan
                .trip
                .shunting
                .as_ref()
                .is_some_and(|end| end.joins.is_some())
            {
                sentences.push(
                    "Wagons stand there: the last signal shows a white light. Run at 30 km/h at \
                     most, and stop at their buffers.",
                );
            }
            if plan.needs_cab_change {
                sentences.push("You move to the cab at the other end.");
            }
            // The end that leads on the way: without a cab there, the driver is behind wagons.
            let leading_end = match (train.leading_end(), plan.needs_cab_change) {
                (VehicleEnd::Front, false) | (VehicleEnd::Rear, true) => VehicleEnd::Front,
                _ => VehicleEnd::Rear,
            };
            let first_vehicle = match leading_end {
                VehicleEnd::Front => train.vehicles.first(),
                VehicleEnd::Rear => train.vehicles.last(),
            };
            if first_vehicle.is_some_and(|vehicle| !vehicle.cabs.contains(&leading_end)) {
                sentences.push("You push the wagons.");
            }
            (sentences.join(" "), DARK.muted)
        } else if let Some(touched) = touched {
            (format!("{touched}."), DARK.muted)
        } else if sidings.is_empty() {
            (
                "This line has no siding for shunting.".to_owned(),
                DARK.muted,
            )
        } else {
            ("Choose a siding.".to_owned(), DARK.muted)
        };

        let width = WIDTH.min(context.content_rect().width() - 2.0 * VIEW_MARGIN);
        let painter = context.layer_painter(LayerId::background());
        let text_width_inside = width - 2.0 - 2.0 * WINDOW_PADDING;
        let note = painter.layout(note, text_font(), note_color, text_width_inside);
        let note_height = note.size().y + 2.0 * NOTE_PADDING;

        let list_height =
            |rows: usize| (rows as f32 * ROW_HEIGHT).clamp(SHORTEST_LIST, TALLEST_LIST);
        let mut train_height = list_height(train.vehicles.len());
        let mut sidings_height = list_height(sidings.len());
        // Borders of the panel and of both lists.
        let fixed_height = 6.0 + CAPTION_HEIGHT + 2.0 * HEAD_HEIGHT + note_height + FOOTER_HEIGHT;
        let available = largest_height - fixed_height;
        sidings_height = sidings_height.min((available - train_height).max(SHORTEST_LIST));
        train_height = train_height.min((available - sidings_height).max(SHORTEST_LIST));
        let rect = Rect::from_min_size(
            top_right - vec2(width, 0.0),
            vec2(
                width,
                (fixed_height + train_height + sidings_height).round(),
            ),
        );

        let mut clicked_siding = None;
        let mut uncoupled_after = None;
        let mut is_couple_asked = false;
        let mut is_go_asked = matches!(
            self.pressed_key,
            Some(KeyCode::Enter | KeyCode::NumpadEnter)
        );
        let mut is_close_asked = self.pressed_key.take() == Some(KeyCode::Escape);
        let can_go = !is_moving && matches!(self.plan, Some(Ok(_)));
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
                "Shunting",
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
                "Your train, from the front",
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

            let head_top = train_list.bottom() + 1.0;
            show_text(
                ui,
                pos2(left, head_top + HEAD_HEIGHT / 2.0),
                Align2::LEFT_CENTER,
                "Take it to a siding",
                DARK.muted,
            );
            let sidings_list = Rect::from_min_size(
                pos2(inside.left(), head_top + HEAD_HEIGHT + 1.0),
                vec2(inside.width(), sidings_height.round()),
            );
            show_list(ui, sidings_list, "shunting sidings", |ui| {
                for (index, siding) in sidings.iter().enumerate() {
                    let size = vec2(sidings_list.width(), ROW_HEIGHT);
                    let row = ui.allocate_exact_size(size, Sense::hover()).0;
                    let sense = if is_moving {
                        Sense::hover()
                    } else {
                        Sense::click()
                    };
                    let id = ui.make_persistent_id(("siding", index));
                    let response = ui.interact(row, id, sense);
                    if response.clicked() {
                        clicked_siding = Some(index);
                    }
                    let is_chosen = self.chosen == Some(index);
                    show_siding(
                        ui,
                        row,
                        siding,
                        is_chosen,
                        response.hovered(),
                        self.distance(),
                    );
                }
            });

            let note_top = sidings_list.bottom() + 1.0 + NOTE_PADDING;
            ui.painter()
                .galley(pos2(left, note_top), Arc::clone(&note), note_color);

            let footer_top = inside.bottom() - FOOTER_HEIGHT;
            ui.painter()
                .hline(inside.x_range(), footer_top + 0.5, border);
            let go_width = keyed_button_width(ui, "Go there", "Enter").max(PRIMARY_BUTTON_WIDTH);
            let go = Rect::from_min_size(
                pos2(right - go_width, footer_top + 11.0),
                vec2(go_width, FIELD_HEIGHT),
            );
            let go_kind = if can_go {
                ButtonKind::Primary
            } else {
                ButtonKind::Disabled
            };
            is_go_asked |= show_keyed_button(ui, go, "Go there", "Enter", go_kind);
            let couple_key = super::status_bar::key_text(state, Action::Couple);
            let couple_width = keyed_button_width(ui, "Couple", &couple_key);
            let couple = Rect::from_min_size(
                pos2(go.left() - COLUMN_GAP - couple_width, go.top()),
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
        } else if is_go_asked
            && can_go
            && let Some(Ok(plan)) = self.plan.take()
        {
            commands.push(PlayerCommand::StartNextTrip(Box::new(plan)));
        }
        if let Some(index) = clicked_siding
            && self.chosen != Some(index)
        {
            self.chosen = Some(index);
            self.plan = None;
        }
    }

    /// Plans again once the train stands somewhere else, or was coupled or cut.
    fn plan_choice(&mut self, state: &GameState) {
        let Some(train) = state.simulation.player_train() else {
            return;
        };
        if train.speed().abs() >= MOVING_SPEED {
            self.plan = None;
            return;
        }
        let stands_as = (
            train.front_distance(),
            train.leading_end(),
            train.vehicles.len(),
        );
        if self.planned_for != Some(stands_as) {
            self.planned_for = Some(stands_as);
            self.plan = None;
        }
        if self.plan.is_none()
            && let Some(chosen) = self.chosen
        {
            let plan = state.simulation.plan_shunting(chosen);
            self.plan = Some(plan.map_err(|error| format!("{error:#}")));
        }
    }

    /// Of the chosen siding along the way, once planned.
    fn distance(&self) -> Option<f64> {
        let Some(Ok(plan)) = &self.plan else {
            return None;
        };
        let end = plan.trip.shunting.as_ref()?;
        Some(end.end_distance - plan.front_distance)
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

/// `planned_distance` replaces the straight one on the chosen row.
fn show_siding(
    ui: &Ui,
    row: Rect,
    siding: &SidingState,
    is_chosen: bool,
    is_hovered: bool,
    planned_distance: Option<f64>,
) {
    let fill = if is_chosen {
        Some(DARK.accent)
    } else {
        is_hovered.then_some(DARK.hover)
    };
    if let Some(fill) = fill {
        ui.painter().rect_filled(row, CornerRadius::ZERO, fill);
    }
    let (text_color, faint_color) = if is_chosen {
        (Color32::WHITE, Color32::WHITE)
    } else {
        (DARK.text, DARK.muted)
    };
    let distance_right = row.right() - ROW_PADDING;
    let there_right = distance_right - DISTANCE_WIDTH - COLUMN_GAP;
    let there = Rect::from_min_max(
        pos2(there_right - THERE_WIDTH, row.top()),
        pos2(there_right, row.bottom()),
    );
    let name = Rect::from_min_max(
        pos2(row.left() + ROW_PADDING, row.top()),
        pos2(there.left() - COLUMN_GAP, row.bottom()),
    );
    show_text_within(ui, name, siding.name, text_color);
    show_text_within(ui, there, &siding.what_stands_there, faint_color);
    let distance = planned_distance
        .filter(|_| is_chosen)
        .unwrap_or(siding.straight_distance);
    let place = pos2(distance_right, row.center().y);
    let distance = format!("{distance:.0} m");
    show_text(ui, place, Align2::RIGHT_CENTER, &distance, faint_color);
}
