//! The panel of the next trip and the notices about trips. Mockup: docs/ui-mockups/next-trip.html.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{
    Align, Align2, Color32, Context, CornerRadius, FontId, Galley, LayerId, Layout, Pos2, Rect,
    ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use railer_sim::format::track::{Platform, PlatformId};
use railer_sim::format::vehicle::VehicleEnd;
use railer_sim::line_stations::LineStation;
use railer_sim::mission::{MissionKind, MissionOffer};
use railer_sim::next_trip::PlannedTrip;
use winit::keyboard::KeyCode;

use super::driving_display::format_distance;
use super::status_bar::key_text;
use super::{VIEW_MARGIN, show_fixed_area};
use railer_game::game::{GameState, PlayerCommand};
use railer_play::actions::Action;
use railer_play::trip_request::format_clock_time;
use railer_widgets::style::{DARK, heading_font, text_font};
use railer_widgets::widgets::{
    ButtonKind, FIELD_HEIGHT, FOOTER_HEIGHT, PRIMARY_BUTTON_WIDTH, WINDOW_PADDING, child_ui,
    show_button, show_checkbox, show_choice, show_text, show_text_in, show_text_within, text_width,
};

pub const NEXT_TRIP_WIDTH: f32 = 480.0;
const CAPTION_HEIGHT: f32 = 39.0;
const ROW_HEIGHT: f32 = 32.0;
const HERE_HEIGHT: f32 = 58.0;
const SHORTEST_LIST: f32 = 90.0;
const ROW_PADDING: f32 = 10.0;
const COLUMN_GAP: f32 = 8.0;
const RAIL_WIDTH: f32 = 22.0;
const DISTANCE_WIDTH: f32 = 58.0;
const TIME_WIDTH: f32 = 42.0;
const END_WIDTH: f32 = 100.0;
const SMALL_SIZE: f32 = 13.0;
const LINE_HEIGHT: f32 = 19.6;
const FACT_NAME_WIDTH: f32 = 92.0;
const FACT_COLUMN_GAP: f32 = 10.0;
const FACT_ROW_GAP: f32 = 5.0;
const RESULT_GAP: f32 = 10.0;

const BUTTON_PADDING: f32 = 14.0;
const KEY_MARGIN: f32 = 8.0;
const KEY_OPACITY: f32 = 0.75;

const TABS_HEIGHT: f32 = 33.0;
const MISSION_LIST_HEIGHT: f32 = 256.0;
const MISSION_HEIGHT: f32 = 52.0;
const MISSION_TIME_WIDTH: f32 = 48.0;
const MISSION_TIME_SIZE: f32 = 16.0;
const SHORTEST_NOTE: f32 = 40.0;
const BUTTON_SPACING: f32 = 8.0;
/// Between two readings of the offers, which search ways.
const OFFERS_AGE: Duration = Duration::from_secs(1);

const NOTICE_HEIGHT: f32 = 44.0;
const DISTANCE_TO_EDGE: f32 = 16.0;
/// Border included.
const NOTICE_PADDING: f32 = 15.0;
const NOTICE_SPACING: f32 = 14.0;
const NOTICE_TITLE_SIZE: f32 = 18.0;

/// Metres per second, above which the train is moving.
pub const MOVING_SPEED: f64 = 0.01;
/// Metres per second, under which the simulation is asked what the buffers touch.
pub const CRAWLING_SPEED: f64 = 0.5;
/// Seconds, at least, before the departure.
const DEPARTURE_DELAY: f64 = 120.0;

#[derive(Default)]
pub struct NextTripPanel {
    tab: Tab,
    /// Read when the missions are shown, then once per `OFFERS_AGE`.
    offers: Vec<MissionOffer>,
    offers_read_at: Option<Instant>,
    /// Only when nothing is on offer.
    next_departure: Option<f64>,
    chosen: Option<MissionKind>,
    /// Missing while the panel is closed.
    line: Option<Line>,
    /// Station name.
    destination: Option<String>,
    /// Any track of the destination when missing.
    track: Option<PlatformId>,
    skipped: BTreeSet<String>,
    /// Worked out again when missing.
    plan: Option<Result<Plan, String>>,
    /// Enter or Escape, until the panel is drawn.
    pressed_key: Option<KeyCode>,
    /// Still down: its repeats are not for the train either.
    held_key: Option<KeyCode>,
    /// Frames left during which the list is scrolled to the train.
    scroll_frames: u8,
}

#[derive(Clone, Copy, Default, Eq, PartialEq)]
enum Tab {
    #[default]
    Missions,
    FreeTrip,
}

/// The stations in the order of the list, as seen from where the train stood.
struct Line {
    /// Between two stations, the train has a row of its own, without a name.
    rows: Vec<LineStation>,
    here: usize,
    front_distance: f64,
    leading_end: VehicleEnd,
}

struct Plan {
    trip: PlannedTrip,
    /// Since midnight.
    departure: f64,
}

impl NextTripPanel {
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
            && self.line.is_some()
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
        self.follow_train(state);
        if self.tab == Tab::Missions {
            self.show_missions(context, top_right, largest_height, state, commands);
            return;
        }
        self.plan_choice(state);
        let Some(line) = &self.line else {
            return;
        };
        let Some(train) = state.simulation.player_train() else {
            return;
        };
        let is_moving = train.speed().abs() >= MOVING_SPEED;
        let has_other_cab = train.has_other_cab();
        let width = NEXT_TRIP_WIDTH.min(context.content_rect().width() - 2.0 * VIEW_MARGIN);
        let text_width_inside = width - 2.0 - 2.0 * WINDOW_PADDING;
        let painter = context.layer_painter(LayerId::background());
        let layout = |text: String, color, width| painter.layout(text, text_font(), color, width);

        let facts: Vec<(&str, Arc<Galley>)> = self
            .facts(line)
            .into_iter()
            .map(|(name, value)| {
                let value_width = text_width_inside - FACT_NAME_WIDTH - FACT_COLUMN_GAP;
                (name, layout(value, DARK.text, value_width))
            })
            .collect();
        let (note, note_color) = if is_moving {
            ("Stop the train first.".to_owned(), DARK.warning)
        } else if self.destination.is_none() {
            ("Choose where to go.".to_owned(), DARK.muted)
        } else if let Some(Err(error)) = &self.plan {
            (error.clone(), DARK.warning)
        } else if !has_other_cab {
            let note = "This train has no cab at its other end: it can only go on.";
            (note.to_owned(), DARK.muted)
        } else {
            (String::new(), DARK.muted)
        };
        let can_start = !is_moving && matches!(self.plan, Some(Ok(_)));
        let note = (!note.is_empty()).then(|| layout(note, note_color, text_width_inside));

        let facts_height = facts
            .iter()
            .map(|(_, value)| value.size().y.max(LINE_HEIGHT) + FACT_ROW_GAP)
            .sum::<f32>();
        let facts_height = (facts_height - FACT_ROW_GAP).max(0.0);
        let note_height = note.as_ref().map_or(0.0, |note| note.size().y);
        let result_height = 2.0 * WINDOW_PADDING + facts_height + RESULT_GAP + note_height;
        // The borders of the panel and the one under the list.
        let fixed_height = 3.0 + CAPTION_HEIGHT + TABS_HEIGHT + result_height + FOOTER_HEIGHT;
        let rows_height = line.rows.len() as f32 * ROW_HEIGHT + HERE_HEIGHT - ROW_HEIGHT;
        let list_height = rows_height.min((largest_height - fixed_height).max(SHORTEST_LIST));
        let rect = Rect::from_min_size(
            top_right - vec2(width, 0.0),
            vec2(width, (fixed_height + list_height).round()),
        );

        let mut clicked_row = None;
        let mut chosen_track = None;
        let mut toggled_stop = None;
        let mut is_start_asked = matches!(
            self.pressed_key,
            Some(KeyCode::Enter | KeyCode::NumpadEnter)
        );
        let mut is_close_asked = self.pressed_key.take() == Some(KeyCode::Escape);
        let mut clicked_tab = None;
        show_fixed_area(context, "next trip", rect, |ui| {
            ui.painter().rect(
                rect,
                CornerRadius::ZERO,
                DARK.window,
                Stroke::new(1.0, DARK.border),
                StrokeKind::Inside,
            );
            let inside = rect.shrink(1.0);
            let border = Stroke::new(1.0, DARK.border);

            let head = show_head(ui, inside, Tab::FreeTrip);
            is_close_asked |= head.is_close_asked;
            clicked_tab = head.clicked_tab;

            let list = Rect::from_min_size(
                pos2(inside.left(), head.bottom),
                vec2(inside.width(), list_height.round()),
            );
            ui.painter()
                .rect_filled(list, CornerRadius::ZERO, DARK.field);
            let mut list_ui = child_ui(ui, list.min, list.size(), Layout::top_down(Align::Min));
            list_ui.spacing_mut().item_spacing = Vec2::ZERO;
            let mut scroll = ScrollArea::vertical()
                .max_height(list.height())
                .auto_shrink(false);
            if self.scroll_frames > 0 {
                let here_top = line.here as f32 * ROW_HEIGHT;
                scroll = scroll.vertical_scroll_offset((here_top - list.height() * 0.4).max(0.0));
            }
            scroll.show(&mut list_ui, |ui| {
                for (index, row) in line.rows.iter().enumerate() {
                    let is_here = index == line.here;
                    let height = if is_here { HERE_HEIGHT } else { ROW_HEIGHT };
                    let size = vec2(list.width(), height);
                    let row_rect = ui.allocate_exact_size(size, Sense::hover()).0;
                    if is_here {
                        self.show_here_row(ui, row_rect, line, state);
                        continue;
                    }
                    let is_unreachable = !has_other_cab && row.distance < 0.0;
                    let sense = if is_unreachable {
                        Sense::hover()
                    } else {
                        Sense::click()
                    };
                    let id = ui.make_persistent_id(("station", &row.station));
                    let response = ui.interact(row_rect, id, sense);
                    if response.clicked() {
                        clicked_row = Some(index);
                    }
                    let destination = self.destination_index(line);
                    let is_destination = destination == Some(index);
                    let is_used = destination.is_some_and(|destination| {
                        (destination.min(line.here)..=destination.max(line.here)).contains(&index)
                    });
                    let is_between = is_used && !is_destination;
                    let is_passed = is_between && self.skipped.contains(&row.station);
                    let fill = if is_destination {
                        Some(DARK.accent)
                    } else if response.hovered() && !is_unreachable {
                        Some(DARK.hover)
                    } else {
                        None
                    };
                    if let Some(fill) = fill {
                        ui.painter().rect_filled(row_rect, CornerRadius::ZERO, fill);
                    }
                    let columns = Columns::of(row_rect);
                    show_rail(ui, row_rect, line, index, destination, is_passed);
                    let text_color = if is_destination {
                        Color32::WHITE
                    } else if is_unreachable {
                        DARK.muted
                    } else {
                        DARK.text
                    };
                    show_text_within(ui, columns.name, &row.station, text_color);
                    let distance = format!("{:.1} km", row.distance.abs() / 1000.0);
                    let distance_color = if is_destination {
                        text_color
                    } else {
                        DARK.muted
                    };
                    let place = pos2(columns.distance_right, row_rect.center().y);
                    show_text(ui, place, Align2::RIGHT_CENTER, &distance, distance_color);
                    if let Some(time) = self.arrival_at(row).filter(|_| is_used) {
                        let place = pos2(columns.time_right, row_rect.center().y);
                        show_text(ui, place, Align2::RIGHT_CENTER, &time, text_color);
                    }
                    if is_destination {
                        chosen_track = self.show_track_choice(ui, columns.end, row, state);
                    } else if is_between {
                        let mut is_stop = !is_passed;
                        let layout = Layout::right_to_left(Align::Center);
                        let mut end_ui = child_ui(ui, columns.end.min, columns.end.size(), layout);
                        if show_checkbox(&mut end_ui, &mut is_stop, "Stop", &DARK).changed() {
                            toggled_stop = Some(row.station.clone());
                        }
                    }
                }
            });
            ui.painter()
                .hline(list.x_range(), list.bottom() + 0.5, border);

            let left = inside.left() + WINDOW_PADDING;
            let mut top = list.bottom() + 1.0 + WINDOW_PADDING;
            for (name, value) in &facts {
                let name_place = pos2(left, top + LINE_HEIGHT / 2.0);
                show_text(ui, name_place, Align2::LEFT_CENTER, name, DARK.muted);
                let value_place = pos2(left + FACT_NAME_WIDTH + FACT_COLUMN_GAP, top);
                ui.painter()
                    .galley(value_place, Arc::clone(value), DARK.text);
                top += value.size().y.max(LINE_HEIGHT) + FACT_ROW_GAP;
            }
            if let Some(note) = &note {
                let top = list.bottom() + 1.0 + WINDOW_PADDING + facts_height + RESULT_GAP;
                ui.painter()
                    .galley(pos2(left, top), Arc::clone(note), note_color);
            }

            let footer_top = inside.bottom() - FOOTER_HEIGHT;
            ui.painter()
                .hline(inside.x_range(), footer_top + 0.5, border);
            let start_width =
                keyed_button_width(ui, "Start trip", "Enter").max(PRIMARY_BUTTON_WIDTH);
            let start = Rect::from_min_size(
                pos2(
                    inside.right() - WINDOW_PADDING - start_width,
                    footer_top + 11.0,
                ),
                vec2(start_width, FIELD_HEIGHT),
            );
            let kind = if can_start {
                ButtonKind::Primary
            } else {
                ButtonKind::Disabled
            };
            is_start_asked |= show_keyed_button(ui, start, "Start trip", "Enter", kind);
        });
        self.scroll_frames = self.scroll_frames.saturating_sub(1);
        if let Some(tab) = clicked_tab {
            self.tab = tab;
        }

        if is_close_asked {
            commands.push(PlayerCommand::Press(Action::NextTrip));
        } else if is_start_asked
            && can_start
            && let Some(Ok(plan)) = self.plan.take()
        {
            commands.push(PlayerCommand::StartNextTrip(Box::new(plan.trip)));
        }
        let clicked_station = clicked_row.map(|index| line.rows[index].station.clone());
        if let Some(station) = clicked_station
            && self.destination.as_ref() != Some(&station)
        {
            self.destination = Some(station);
            self.track = None;
            self.plan = None;
        }
        if let Some(track) = chosen_track {
            self.track = track;
            self.plan = None;
        }
        if let Some(station) = toggled_stop {
            if !self.skipped.remove(&station) {
                self.skipped.insert(station);
            }
            self.plan = None;
        }
    }

    fn show_missions(
        &mut self,
        context: &Context,
        top_right: Pos2,
        largest_height: f32,
        state: &GameState,
        commands: &mut Vec<PlayerCommand>,
    ) {
        let Some(line) = &self.line else {
            return;
        };
        let simulation = &state.simulation;
        let is_outdated = self
            .offers_read_at
            .is_none_or(|read_at| read_at.elapsed() >= OFFERS_AGE);
        if is_outdated {
            self.offers_read_at = Some(Instant::now());
            self.offers = simulation.mission_offers();
            self.next_departure = self
                .offers
                .is_empty()
                .then(|| simulation.next_departure_seconds())
                .flatten();
        }
        let current = simulation.missions.current.as_ref();
        // A free trip may be left for any offer, the others are shown alone.
        let shown_current = current.filter(|mission| mission.kind != MissionKind::Free);
        let platform = line.rows[line.here]
            .standing_platform
            .and_then(|id| simulation.world.track.platform(id));
        let chosen = shown_current.is_none().then(|| {
            let chosen = self
                .offers
                .iter()
                .find(|offer| self.chosen.as_ref() == Some(&offer.kind));
            chosen.or_else(|| self.offers.first())
        });
        let chosen = chosen.flatten();

        let empty_text = (shown_current.is_none() && self.offers.is_empty()).then(|| {
            if simulation.day_traffic().is_none() {
                return "This trip has no other train, so no service runs. Choose a traffic \
                        when you start a trip."
                    .to_owned();
            }
            let Some(platform) = platform else {
                return "Stop at a station to take a service.".to_owned();
            };
            let mut text = format!(
                "No service leaves from {} with your train in the next hour.",
                platform.station
            );
            if let Some(departure) = self.next_departure {
                text = format!("{text} The next one leaves at {}.", short_time(departure));
            }
            text
        });
        let note = match (shown_current, chosen) {
            (Some(mission), _) => mission
                .departure_seconds
                .filter(|&departure| state.trip_seconds() < departure)
                .map(|_| "The way out opens a few minutes before the departure.".to_owned()),
            (None, Some(offer)) => offer.departure_seconds.map(|departure| {
                let mut note = format!("Your train leaves at {}", short_time(departure));
                if let Some(platform) = platform {
                    note = format!("{note} from track {}", track_name(&platform.track));
                }
                if let Some(arrival) = offer.arrival_seconds {
                    note = format!("{note}, arrives at {}", short_time(arrival));
                }
                format!("{note}.")
            }),
            (None, None) => None,
        };

        let width = NEXT_TRIP_WIDTH.min(context.content_rect().width() - 2.0 * VIEW_MARGIN);
        let text_width_inside = width - 2.0 - 2.0 * WINDOW_PADDING;
        let painter = context.layer_painter(LayerId::background());
        let layout =
            |text: String| painter.layout(text, text_font(), DARK.muted, text_width_inside);
        let empty_text = empty_text.map(layout);
        let note = note.map(layout);
        let note_height = note.as_ref().map_or(0.0, |note| note.size().y);
        let note_height = (note_height + 20.0).max(SHORTEST_NOTE);
        let fixed_height = 3.0 + CAPTION_HEIGHT + TABS_HEIGHT + note_height + FOOTER_HEIGHT;
        let list_height =
            MISSION_LIST_HEIGHT.min((largest_height - fixed_height).max(SHORTEST_LIST));
        let rect = Rect::from_min_size(
            top_right - vec2(width, 0.0),
            vec2(width, (fixed_height + list_height).round()),
        );

        let can_take = chosen.is_some();
        let mut clicked_offer = None;
        let mut clicked_tab = None;
        let mut is_give_up_asked = false;
        let mut is_take_asked = matches!(
            self.pressed_key,
            Some(KeyCode::Enter | KeyCode::NumpadEnter)
        );
        let mut is_close_asked = self.pressed_key.take() == Some(KeyCode::Escape);
        show_fixed_area(context, "next trip", rect, |ui| {
            ui.painter().rect(
                rect,
                CornerRadius::ZERO,
                DARK.window,
                Stroke::new(1.0, DARK.border),
                StrokeKind::Inside,
            );
            let inside = rect.shrink(1.0);
            let border = Stroke::new(1.0, DARK.border);
            let head = show_head(ui, inside, Tab::Missions);
            is_close_asked |= head.is_close_asked;
            clicked_tab = head.clicked_tab;

            let list = Rect::from_min_size(
                pos2(inside.left(), head.bottom),
                vec2(inside.width(), list_height.round()),
            );
            ui.painter()
                .rect_filled(list, CornerRadius::ZERO, DARK.field);
            let mut list_ui = child_ui(ui, list.min, list.size(), Layout::top_down(Align::Min));
            list_ui.spacing_mut().item_spacing = Vec2::ZERO;
            ScrollArea::vertical()
                .id_salt("missions")
                .max_height(list.height())
                .auto_shrink(false)
                .show(&mut list_ui, |ui| {
                    let allocate = |ui: &mut Ui, height| {
                        ui.allocate_exact_size(vec2(list.width(), height), Sense::hover())
                            .0
                    };
                    if let Some(mission) = shown_current {
                        let row = allocate(ui, MISSION_HEIGHT);
                        let task = simulation.missions.present_task(&simulation.world);
                        let details = task.map(|task| task.instruction).unwrap_or_default();
                        let time = mission.departure_seconds;
                        show_mission_row(ui, row, time, &mission.title, "", &details, DARK.text);
                        return;
                    }
                    if let Some(text) = &empty_text {
                        let row = allocate(ui, text.size().y + 28.0);
                        let position = row.min + vec2(WINDOW_PADDING, 14.0);
                        ui.painter().galley(position, Arc::clone(text), DARK.muted);
                    }
                    for (index, offer) in self.offers.iter().enumerate() {
                        let row = allocate(ui, MISSION_HEIGHT);
                        let id = ui.make_persistent_id(("mission", index));
                        let response = ui.interact(row, id, Sense::click());
                        if response.clicked() {
                            clicked_offer = Some(offer.kind.clone());
                        }
                        let is_chosen = chosen.is_some_and(|chosen| chosen.kind == offer.kind);
                        let (fill, color) = if is_chosen {
                            (Some(DARK.accent), Color32::WHITE)
                        } else {
                            (response.hovered().then_some(DARK.hover), DARK.text)
                        };
                        if let Some(fill) = fill {
                            ui.painter().rect_filled(row, CornerRadius::ZERO, fill);
                        }
                        show_mission_row(
                            ui,
                            row,
                            offer.departure_seconds,
                            &offer.title,
                            &format_distance(offer.metres),
                            &describe_offer(offer, state),
                            color,
                        );
                    }
                });
            ui.painter()
                .hline(list.x_range(), list.bottom() + 0.5, border);

            if let Some(note) = &note {
                let position = pos2(inside.left() + WINDOW_PADDING, list.bottom() + 11.0);
                ui.painter().galley(position, Arc::clone(note), DARK.muted);
            }

            let footer_top = inside.bottom() - FOOTER_HEIGHT;
            ui.painter()
                .hline(inside.x_range(), footer_top + 0.5, border);
            let take_width = keyed_button_width(ui, "Take", "Enter").max(PRIMARY_BUTTON_WIDTH);
            let take = Rect::from_min_size(
                pos2(
                    inside.right() - WINDOW_PADDING - take_width,
                    footer_top + 11.0,
                ),
                vec2(take_width, FIELD_HEIGHT),
            );
            let take_kind = if can_take {
                ButtonKind::Primary
            } else {
                ButtonKind::Disabled
            };
            is_take_asked |= show_keyed_button(ui, take, "Take", "Enter", take_kind);
            let give_up_width = text_width(ui, "Give up") + 2.0 * BUTTON_PADDING;
            let give_up = Rect::from_min_size(
                pos2(take.left() - BUTTON_SPACING - give_up_width, take.top()),
                vec2(give_up_width, FIELD_HEIGHT),
            );
            let give_up_kind = if current.is_some() {
                ButtonKind::Normal
            } else {
                ButtonKind::Disabled
            };
            is_give_up_asked = show_button(ui, give_up, "give up", "Give up", give_up_kind, &DARK)
                && current.is_some();
        });

        if is_close_asked {
            commands.push(PlayerCommand::Press(Action::NextTrip));
        } else if is_give_up_asked {
            commands.push(PlayerCommand::GiveUpMission);
            self.offers_read_at = None;
        } else if is_take_asked && let Some(offer) = chosen {
            commands.push(PlayerCommand::TakeMission(offer.clone()));
            // A refused one may be gone from the list.
            self.offers_read_at = None;
        }
        if let Some(kind) = clicked_offer {
            self.chosen = Some(kind);
        }
        if let Some(tab) = clicked_tab {
            self.tab = tab;
        }
    }

    /// Reads the line when the panel opens, then each time the train stands somewhere else.
    fn follow_train(&mut self, state: &GameState) {
        let simulation = &state.simulation;
        let Some((id, train)) = simulation.player_train_id().zip(simulation.player_train()) else {
            return;
        };
        let (front_distance, leading_end) = (train.front_distance(), train.leading_end());
        let is_opening = self.line.is_none();
        let has_moved = self.line.as_ref().is_some_and(|line| {
            line.leading_end != leading_end || (line.front_distance - front_distance).abs() > 0.01
        });
        if !(is_opening || has_moved && train.speed().abs() < MOVING_SPEED) {
            return;
        }
        let mut rows = simulation.world.stations_along_line(id);
        if rows.iter().all(|row| row.standing_platform.is_none()) {
            rows.push(LineStation {
                station: String::new(),
                platforms: Vec::new(),
                distance: 0.0,
                standing_platform: None,
            });
        }
        // The front end of the body looks down the list, whichever cab is active.
        let side = match leading_end {
            VehicleEnd::Front => 1.0,
            VehicleEnd::Rear => -1.0,
        };
        rows.sort_by(|a, b| (side * a.distance).total_cmp(&(side * b.distance)));
        let here = rows
            .iter()
            .position(|row| row.standing_platform.is_some() || row.station.is_empty())
            .unwrap_or_default();
        let line = Line {
            rows,
            here,
            front_distance,
            leading_end,
        };
        if is_opening {
            self.scroll_frames = 2;
            // Back where the trip that just ended began.
            self.destination = arrived_platform(state).and_then(|_| {
                let origin = simulation.trip()?.stops.first()?.platform;
                let station = &simulation.world.track.platform(origin)?.station;
                line.rows
                    .iter()
                    .find(|row| {
                        row.station == *station && (train.has_other_cab() || row.distance >= 0.0)
                    })
                    .map(|row| row.station.clone())
            });
        }
        if self.destination_index(&line) == Some(line.here) {
            self.destination = None;
        }
        self.line = Some(line);
        self.plan = None;
    }

    fn plan_choice(&mut self, state: &GameState) {
        if self.plan.is_some() {
            return;
        }
        let Some(line) = &self.line else {
            return;
        };
        let Some(destination) = self.destination_index(line) else {
            return;
        };
        let simulation = &state.simulation;
        if simulation
            .player_train()
            .is_none_or(|train| train.speed().abs() >= MOVING_SPEED)
        {
            return;
        }
        let platforms = match self.track {
            Some(track) => vec![track],
            None => line.rows[destination].platforms.clone(),
        };
        let stations_between: Vec<&str> = self.stations_between(line, destination).collect();
        let departure = ((state.trip_seconds() + DEPARTURE_DELAY) / 60.0).ceil() * 60.0;
        self.plan = Some(
            simulation
                .plan_next_trip(&platforms, &stations_between)
                .map(|trip| Plan { trip, departure })
                .map_err(|error| format!("{error:#}")),
        );
    }

    fn destination_index(&self, line: &Line) -> Option<usize> {
        let destination = self.destination.as_ref()?;
        line.rows.iter().position(|row| row.station == *destination)
    }

    /// Those where the train stops on the way.
    fn stations_between<'a>(
        &'a self,
        line: &'a Line,
        destination: usize,
    ) -> impl Iterator<Item = &'a str> {
        let (first, last) = (destination.min(line.here), destination.max(line.here));
        line.rows[first + 1..last]
            .iter()
            .map(|row| row.station.as_str())
            .filter(|station| !station.is_empty() && !self.skipped.contains(*station))
    }

    fn arrival_at(&self, row: &LineStation) -> Option<String> {
        let Some(Ok(plan)) = &self.plan else {
            return None;
        };
        let time = plan
            .trip
            .times
            .iter()
            .find(|time| row.platforms.contains(&time.platform))?;
        Some(short_time(plan.departure + time.arrival_seconds))
    }

    fn facts(&self, line: &Line) -> Vec<(&'static str, String)> {
        let (Some(Ok(plan)), Some(destination)) = (&self.plan, self.destination_index(line)) else {
            return Vec::new();
        };
        let row = &line.rows[destination];
        let stops = match self.stations_between(line, destination).count() {
            0 => "no stop on the way".to_owned(),
            1 => "1 stop on the way".to_owned(),
            count => format!("{count} stops on the way"),
        };
        let mut times = format!("Departs {}", short_time(plan.departure));
        if let Some(arrival) = self.arrival_at(row) {
            times = format!("{times}, arrives {arrival}");
        }
        let cab = if plan.trip.needs_cab_change {
            let next = if destination < line.here {
                line.here - 1
            } else {
                line.here + 1
            };
            format!("You move to the cab facing {}", line.rows[next].station)
        } else {
            "You stay in this cab".to_owned()
        };
        let kilometres = row.distance.abs() / 1000.0;
        vec![
            ("Trip", format!("{kilometres:.1} km, {stops}")),
            ("Times", times),
            ("Cab", cab),
        ]
    }

    fn show_here_row(&self, ui: &Ui, rect: Rect, line: &Line, state: &GameState) {
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, DARK.caption);
        let columns = Columns::of(rect);
        let destination = self.destination_index(line);
        show_rail(ui, rect, line, line.here, destination, false);

        // Points where the active cab looks.
        let origin = pos2(columns.rail_left + 3.0, rect.top() + 7.0);
        let points = [
            (1.0, 9.0),
            (8.0, 1.0),
            (15.0, 9.0),
            (15.0, 43.0),
            (1.0, 43.0),
        ]
        .map(|(x, y)| match line.leading_end {
            VehicleEnd::Front => origin + vec2(16.0 - x, 44.0 - y),
            VehicleEnd::Rear => origin + vec2(x, y),
        });
        ui.painter().add(Shape::convex_polygon(
            points.to_vec(),
            DARK.text,
            Stroke::NONE,
        ));

        let platform = line.rows[line.here]
            .standing_platform
            .and_then(|id| state.simulation.world.track.platform(id));
        let title = platform.map_or_else(
            || "On the line".to_owned(),
            |platform| {
                let track = track_name(&platform.track);
                format!("{}, track {track}", platform.station)
            },
        );
        let name = columns.name;
        ui.painter_at(name).text(
            pos2(name.left(), rect.center().y),
            Align2::LEFT_BOTTOM,
            title,
            heading_font(),
            DARK.text,
        );
        if let Some(trip) = &state.current_trip {
            ui.painter_at(name).text(
                pos2(name.left(), rect.center().y),
                Align2::LEFT_TOP,
                &trip.train_name,
                FontId::proportional(SMALL_SIZE),
                DARK.muted,
            );
        }
        if let Some(Ok(plan)) = &self.plan {
            let place = pos2(columns.time_right, rect.center().y);
            let time = short_time(plan.departure);
            show_text(ui, place, Align2::RIGHT_CENTER, &time, DARK.text);
        }
    }

    /// Returns the choice just made: any track, or one of them.
    fn show_track_choice(
        &self,
        ui: &mut Ui,
        rect: Rect,
        row: &LineStation,
        state: &GameState,
    ) -> Option<Option<PlatformId>> {
        let mut tracks: Vec<(PlatformId, String)> = row
            .platforms
            .iter()
            .filter_map(|&id| {
                let platform = state.simulation.world.track.platform(id)?;
                Some((id, format!("Track {}", track_name(&platform.track))))
            })
            .collect();
        tracks.sort_by(|a, b| a.1.cmp(&b.1));
        let options: Vec<&str> = std::iter::once("Any track")
            .chain(tracks.iter().map(|(_, title)| title.as_str()))
            .collect();
        let selected = tracks
            .iter()
            .find(|(id, _)| Some(*id) == self.track)
            .map_or("Any track", |(_, title)| title.as_str());
        let rect = Rect::from_center_size(rect.center(), vec2(rect.width(), 24.0));
        let chosen = show_choice(ui, rect, "next trip track", selected, &options, |_| true)?;
        Some(chosen.checked_sub(1).map(|index| tracks[index].0))
    }
}

/// What the caption and the tabs of the panel were asked.
struct Head {
    bottom: f32,
    is_close_asked: bool,
    clicked_tab: Option<Tab>,
}

fn show_head(ui: &Ui, inside: Rect, shown: Tab) -> Head {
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
        "Next mission",
        heading_font(),
        DARK.text,
    );
    let close_width = keyed_button_width(ui, "Close", "Esc");
    let close = Rect::from_min_size(
        pos2(caption.right() - close_width, caption.top() + 5.0),
        vec2(close_width, FIELD_HEIGHT),
    );
    let is_close_asked = show_keyed_button(ui, close, "Close", "Esc", ButtonKind::Bare);

    let tabs_top = caption.bottom();
    let tab_width = inside.width() / 2.0;
    let mut clicked_tab = None;
    for (index, (tab, title)) in [(Tab::Missions, "Missions"), (Tab::FreeTrip, "Free trip")]
        .into_iter()
        .enumerate()
    {
        let rect = Rect::from_min_size(
            pos2(inside.left() + index as f32 * tab_width, tabs_top),
            vec2(tab_width, TABS_HEIGHT - 1.0),
        );
        let response = ui.interact(rect, ui.make_persistent_id(title), Sense::click());
        if response.clicked() {
            clicked_tab = Some(tab);
        }
        let color = if tab == shown {
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, DARK.field);
            ui.painter().hline(
                rect.x_range(),
                rect.top() + 1.0,
                Stroke::new(2.0, DARK.accent),
            );
            DARK.text
        } else {
            DARK.muted
        };
        show_text(ui, rect.center(), Align2::CENTER_CENTER, title, color);
    }
    let bottom = tabs_top + TABS_HEIGHT;
    ui.painter().hline(
        inside.x_range(),
        bottom - 0.5,
        Stroke::new(1.0, DARK.border),
    );
    Head {
        bottom,
        is_close_asked,
        clicked_tab,
    }
}

/// `color` is that of the whole row when it is chosen.
fn show_mission_row(
    ui: &Ui,
    row: Rect,
    departure_seconds: Option<f64>,
    title: &str,
    length: &str,
    details: &str,
    color: Color32,
) {
    let muted = if color == DARK.text {
        DARK.muted
    } else {
        color
    };
    let left = row.left() + WINDOW_PADDING;
    let right = row.right() - WINDOW_PADDING;
    let first_line = row.top() + 7.0 + LINE_HEIGHT / 2.0;
    let time = departure_seconds.map_or_else(|| "Any".to_owned(), short_time);
    show_text_in(
        ui,
        pos2(left, first_line),
        Align2::LEFT_CENTER,
        &time,
        FontId::new(MISSION_TIME_SIZE, heading_font().family),
        color,
    );
    let place = pos2(right, first_line);
    let length = show_text(ui, place, Align2::RIGHT_CENTER, length, muted);
    let text_left = left + MISSION_TIME_WIDTH + FACT_COLUMN_GAP;
    let title_rect = Rect::from_min_max(
        pos2(text_left, first_line - LINE_HEIGHT / 2.0),
        pos2(
            length.left() - FACT_COLUMN_GAP,
            first_line + LINE_HEIGHT / 2.0,
        ),
    );
    show_text_within(ui, title_rect, title, color);
    ui.painter_at(row).text(
        pos2(text_left, first_line + LINE_HEIGHT),
        Align2::LEFT_CENTER,
        details,
        FontId::proportional(SMALL_SIZE),
        muted,
    );
    ui.painter().hline(
        row.x_range(),
        row.bottom() - 0.5,
        Stroke::new(1.0, DARK.window),
    );
}

fn describe_offer(offer: &MissionOffer, state: &GameState) -> String {
    if matches!(offer.kind, MissionKind::Wagons { .. }) {
        return "Shunting. No time limit.".to_owned();
    }
    let stops = match offer.stop_count {
        1 => "1 stop".to_owned(),
        count => format!("{count} stops"),
    };
    let world = &state.simulation.world;
    let taken_over_track = offer.takes_over.and_then(|id| {
        let train = world.trains.get(&id)?;
        let under = train
            .travel_path()
            .platforms(&world.track)
            .into_iter()
            .find(|platform| {
                platform.start_distance < train.front_distance()
                    && train.rear_distance() < platform.end_distance
            })?;
        world.track.platform(under.platform)
    });
    match taken_over_track {
        Some(platform) => format!(
            "{stops}. Takes over from the train on track {}.",
            track_name(&platform.track)
        ),
        None => stops,
    }
}

/// The columns of a row of the list.
struct Columns {
    rail_left: f32,
    name: Rect,
    distance_right: f32,
    time_right: f32,
    end: Rect,
}

impl Columns {
    fn of(row: Rect) -> Self {
        let rail_left = row.left() + ROW_PADDING;
        let end = Rect::from_min_max(
            pos2(row.right() - ROW_PADDING - END_WIDTH, row.top()),
            pos2(row.right() - ROW_PADDING, row.bottom()),
        );
        let time_right = end.left() - COLUMN_GAP;
        let distance_right = time_right - TIME_WIDTH - COLUMN_GAP;
        let name = Rect::from_min_max(
            pos2(rail_left + RAIL_WIDTH + COLUMN_GAP, row.top()),
            pos2(distance_right - DISTANCE_WIDTH - COLUMN_GAP, row.bottom()),
        );
        Self {
            rail_left,
            name,
            distance_right,
            time_right,
            end,
        }
    }
}

/// The line as a rail: thick where the trip goes.
fn show_rail(
    ui: &Ui,
    row: Rect,
    line: &Line,
    index: usize,
    destination: Option<usize>,
    is_passed: bool,
) {
    let left = row.left() + ROW_PADDING;
    let center = row.center().y;
    let part = |x: f32, width: f32, top: f32, bottom: f32, color| {
        let rect = Rect::from_min_max(pos2(left + x, top), pos2(left + x + width, bottom));
        ui.painter().rect_filled(rect, CornerRadius::ZERO, color);
    };
    let is_here = index == line.here;
    let is_used = !is_here
        && destination.is_some_and(|destination| {
            (destination.min(line.here)..=destination.max(line.here)).contains(&index)
        });
    let ends_trip = destination == Some(index);
    let is_top_cut = index == 0 || ends_trip && index < line.here;
    let is_bottom_cut = index + 1 == line.rows.len() || ends_trip && index > line.here;
    let top = if is_top_cut { center } else { row.top() };
    let bottom = if is_bottom_cut { center } else { row.bottom() };
    if is_used {
        part(9.0, 4.0, top, bottom, DARK.text);
    } else {
        part(10.0, 2.0, top, bottom, DARK.border);
    }
    if is_here {
        match destination {
            Some(destination) if destination < line.here => {
                part(9.0, 4.0, row.top(), center, DARK.text);
            }
            Some(_) => part(9.0, 4.0, center, row.bottom(), DARK.text),
            None => {}
        }
    } else if !is_passed {
        if is_used {
            part(5.0, 12.0, center - 2.0, center + 2.0, DARK.text);
        } else {
            part(6.0, 10.0, center - 1.0, center + 1.0, DARK.border);
        }
    }
}

/// `1bis` on the signs reads `1 bis` here.
pub fn track_name(track: &str) -> String {
    track.replace("bis", " bis")
}

/// Such as `08:59`.
pub fn short_time(seconds_since_midnight: f64) -> String {
    let mut time = format_clock_time(seconds_since_midnight);
    time.truncate(5);
    time
}

/// The platform of the last stop of the trip, when the train stands there.
pub fn arrived_platform(state: &GameState) -> Option<&Platform> {
    let simulation = &state.simulation;
    let assessment = simulation.assess_stop()?;
    let stops = &simulation.trip()?.stops;
    if assessment.stop_index + 1 != stops.len() {
        return None;
    }
    simulation
        .world
        .track
        .platform(stops[assessment.stop_index].platform)
}

/// Such as `4 Eaos wagons ahead`, for the train that the buffers touch.
pub fn touched_train(state: &GameState) -> Option<String> {
    let simulation = &state.simulation;
    let id = simulation.coupling_candidate()?;
    let side = if simulation.is_touching_ahead() {
        "ahead"
    } else {
        "behind"
    };
    Some(format!("{} {side}", simulation.describe_train(id)))
}

/// At the place of the safety alerts, which come first. `bottom` is that of the 3D view. Returns
/// where the notice is, if there is one.
pub fn show_trip_notice(
    context: &Context,
    bottom: f32,
    state: &GameState,
    commands: &mut Vec<PlayerCommand>,
) -> Option<Rect> {
    state.current_trip.as_ref()?;
    let simulation = &state.simulation;
    let train = simulation.player_train()?;
    let arrived = arrived_platform(state).filter(|_| !state.panels.next_trip);
    // A shunting trip that is over waits for nothing.
    let is_waiting = train.speed().abs() < MOVING_SPEED
        && !simulation.may_depart()
        && simulation.arrived_siding().is_none();
    let touched = (!state.panels.shunting && train.speed().abs() < CRAWLING_SPEED)
        .then(|| touched_train(state))
        .flatten();
    let (title, text, color, button, key, command) = if !is_waiting && let Some(touched) = touched {
        (
            "Buffers touching".to_owned(),
            touched,
            DARK.text,
            "Couple",
            key_text(state, Action::Couple),
            PlayerCommand::Press(Action::Couple),
        )
    } else if is_waiting {
        // The platform under the train, for the name of its track.
        let track = simulation.trip().and_then(|trip| {
            let stop = trip.assess_stop(train.rear_distance(), train.front_distance())?;
            let platform = trip.stops.get(stop.stop_index)?.platform;
            simulation.world.track.platform(platform)
        });
        let way = track.map_or_else(String::new, |platform| {
            format!(" of track {}", track_name(&platform.track))
        });
        (
            "Wait at the platform".to_owned(),
            format!("Another train holds the way out{way}"),
            DARK.warning,
            "Cancel trip",
            String::new(),
            PlayerCommand::CancelTrip,
        )
    } else {
        (
            format!("Arrived at {}", arrived?.station),
            String::new(),
            DARK.text,
            "Next mission",
            key_text(state, Action::NextTrip),
            PlayerCommand::Press(Action::NextTrip),
        )
    };

    let painter = context.layer_painter(LayerId::background());
    let title_font = FontId::new(NOTICE_TITLE_SIZE, heading_font().family);
    let title = painter.layout_no_wrap(title, title_font, color);
    let text = painter.layout_no_wrap(text, text_font(), DARK.text);
    let measure = |text: &str| {
        painter
            .layout_no_wrap(text.to_owned(), text_font(), DARK.text)
            .size()
            .x
    };
    let mut button_width = 2.0 * BUTTON_PADDING + measure(button);
    if !key.is_empty() {
        button_width += KEY_MARGIN + measure(&key);
    }
    let mut width = 2.0 * NOTICE_PADDING + title.size().x + NOTICE_SPACING + button_width;
    if !text.is_empty() {
        width += NOTICE_SPACING + text.size().x;
    }
    let center = pos2(
        context.content_rect().center().x,
        bottom - DISTANCE_TO_EDGE - NOTICE_HEIGHT / 2.0,
    );
    let size = vec2(width, NOTICE_HEIGHT);
    let rect = Rect::from_min_size((center - size / 2.0).round(), size.round());

    let mut is_clicked = false;
    show_fixed_area(context, "trip notice", rect, |ui| {
        let border = if is_waiting {
            DARK.warning
        } else {
            DARK.border
        };
        ui.painter().rect(
            rect,
            CornerRadius::ZERO,
            DARK.window,
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        let mut left = rect.left() + NOTICE_PADDING;
        for galley in [title, text] {
            if galley.is_empty() {
                continue;
            }
            let width = galley.size().x;
            let position = pos2(left, rect.center().y - galley.size().y / 2.0);
            ui.painter().galley(position, galley, DARK.text);
            left += width + NOTICE_SPACING;
        }
        let button_rect = Rect::from_min_size(
            pos2(left, rect.center().y - FIELD_HEIGHT / 2.0),
            vec2(button_width, FIELD_HEIGHT),
        );
        is_clicked = show_keyed_button(ui, button_rect, button, &key, ButtonKind::Normal);
    });
    if is_clicked {
        commands.push(command);
    }
    Some(rect)
}

pub fn keyed_button_width(ui: &Ui, title: &str, key: &str) -> f32 {
    2.0 * BUTTON_PADDING + text_width(ui, title) + KEY_MARGIN + text_width(ui, key)
}

/// A button with the key that does the same, fainter. `key` may be empty.
pub fn show_keyed_button(ui: &Ui, rect: Rect, title: &str, key: &str, kind: ButtonKind) -> bool {
    let is_clicked = show_button(ui, rect, title, "", kind, &DARK);
    let (color, font) = match kind {
        ButtonKind::Primary => (DARK.on_accent, heading_font()),
        ButtonKind::Disabled => (DARK.muted, text_font()),
        ButtonKind::Normal | ButtonKind::Bare => (DARK.text, text_font()),
    };
    let galley = |text: &str, color| {
        ui.painter()
            .layout_no_wrap(text.to_owned(), font.clone(), color)
    };
    let title = galley(title, color);
    let key = (!key.is_empty()).then(|| galley(key, color.gamma_multiply(KEY_OPACITY)));
    let key_width = key.as_ref().map_or(0.0, |key| KEY_MARGIN + key.size().x);
    let left = rect.center().x - (title.size().x + key_width) / 2.0;
    let top = rect.center().y - title.size().y / 2.0;
    let key_left = left + title.size().x + KEY_MARGIN;
    ui.painter().galley(pos2(left, top), title, color);
    if let Some(key) = key {
        ui.painter().galley(pos2(key_left, top), key, color);
    }
    is_clicked
}
