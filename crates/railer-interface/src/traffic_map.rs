//! The map of the trains on the line, over the whole window while the game goes on. Mockup:
//! docs/ui-mockups/traffic-map.html.

use std::sync::Arc;

use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Align2, Color32, Context, CornerRadius, FontId, Pos2, Rect, ScrollArea, Sense, Stroke,
    StrokeKind, Theme, Ui, UiBuilder, pos2, vec2,
};
use glam::DVec2;
use railer_sim::ai_driver::DriverState;
use railer_sim::track::Track;
use railer_sim::train::{Train, TrainId};
use winit::keyboard::KeyCode;

use super::line_map::{LineMap, MapTrain, MapView, show_traffic_line_map};
use super::show_fixed_area;
use super::status_bar::key_text;
use railer_game::game::{GameState, PlayerCommand};
use railer_play::actions::Action;
use railer_play::simulation::Simulation;
use railer_play::trip_request::format_clock_time;
use railer_widgets::style::{STUDIO, heading_font};
use railer_widgets::widgets::{ButtonKind, show_button};

const GAP_COLOR: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);
const SELECTED_ROW: Color32 = Color32::from_rgb(0x3a, 0x4a, 0x5c);
const STRIPE: Color32 = Color32::from_rgb(0x2f, 0x2f, 0x2f);

const TOP_BAR_HEIGHT: f32 = 32.0;
pub const BOTTOM_BAR_HEIGHT: f32 = 26.0;
const GAP: f32 = 2.0;
const LIST_WIDTH: f32 = 400.0;
const STOPS_HEIGHT: f32 = 228.0;
const HEAD_HEIGHT: f32 = 24.0;
const COLUMNS_HEIGHT: f32 = 22.0;
const ROW_HEIGHT: f32 = 25.0;
const CELL_PADDING: f32 = 8.0;
const TEXT_SIZE: f32 = 13.0;
const BUTTON_HEIGHT: f32 = 24.0;

const EXPECTED_COLUMN_WIDTH: f32 = 72.0;
const LATE_COLUMN_WIDTH: f32 = 64.0;
const TIME_COLUMN_WIDTH: f32 = 72.0;
/// Of the departure at the end of the name of a train.
const DEPARTURE_WIDTH: f32 = 42.0;
const TRACK_COLUMN_WIDTH: f32 = 60.0;

const CARD_WIDTH: f32 = 210.0;
const CARD_TITLE_HEIGHT: f32 = 26.0;
const CARD_LABEL_WIDTH: f32 = 78.0;
const CARD_ROW_HEIGHT: f32 = 18.0;
const CARD_ROW_GAP: f32 = 2.0;

/// Metres per second, above which a train is moving.
const MOVING_SPEED: f64 = 0.01;
/// Between two sortings of the list, so that its rows do not jump.
const SORT_SECONDS: f64 = 5.0;
/// Minutes from which a train is shown as late.
const LATE_WARNING_MINUTES: i64 = 5;
const FOLLOW_PIXELS_PER_METRE: f64 = 0.15;
/// Between two points of the body of a train.
const BODY_SPACING: f64 = 10.0;
const NOSE_LENGTH: f64 = 4.0;

#[derive(Default)]
pub struct TrafficMap {
    is_open: bool,
    /// Of the loaded track, which tells when it has to be sampled again.
    line: Option<(Arc<Track>, LineMap)>,
    view: MapView,
    /// The player's train when missing.
    chosen: Option<TrainId>,
    /// Of the list.
    order: Vec<TrainId>,
    sorted_at: f64,
    pressed_key: Option<KeyCode>,
    /// Still down: its repeats are not for the train either.
    held_key: Option<KeyCode>,
}

/// What the list, the card and the map tell about one train.
struct Summary {
    id: TrainId,
    name: String,
    is_player: bool,
    /// In `Trip::stops`.
    next_stop: Option<usize>,
    /// Arrival at the next stop, in seconds of the clock. Infinite when it cannot get there.
    planned: Option<f64>,
    expected: Option<f64>,
    is_standing: bool,
    is_waiting: bool,
    middle: DVec2,
}

impl Summary {
    fn late_minutes(&self) -> Option<i64> {
        late_minutes(self.planned?, self.expected?)
    }

    fn late_text(&self) -> String {
        match (self.planned, self.expected) {
            (Some(_), Some(_)) => late_text(self.late_minutes()),
            _ => String::new(),
        }
    }

    fn is_late(&self) -> bool {
        self.late_minutes()
            .is_some_and(|minutes| minutes >= LATE_WARNING_MINUTES)
    }
}

/// Rounded down. Missing when the train cannot get there.
fn late_minutes(planned: f64, expected: f64) -> Option<i64> {
    let seconds = expected - planned;
    seconds.is_finite().then(|| (seconds / 60.0).floor() as i64)
}

fn late_text(minutes: Option<i64>) -> String {
    match minutes {
        None => "?".to_owned(),
        Some(minutes) if minutes < 1 => "on time".to_owned(),
        Some(minutes) => format!("+{minutes} min"),
    }
}

/// Hours and minutes.
fn time_text(seconds: f64) -> String {
    if !seconds.is_finite() {
        return "?".to_owned();
    }
    let mut text = format_clock_time(seconds);
    text.truncate(5);
    text
}

impl TrafficMap {
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn close(&mut self) {
        if !self.is_open {
            return;
        }
        *self = Self {
            line: self.line.take(),
            held_key: self.held_key,
            ..Default::default()
        };
    }

    /// Returns true when the key is for the open map. All the others still drive the train.
    pub fn take_key(&mut self, key: KeyCode, is_pressed: bool) -> bool {
        if self.held_key == Some(key) {
            if !is_pressed {
                self.held_key = None;
            }
            return is_pressed;
        }
        let is_for_map = matches!(
            key,
            KeyCode::KeyF
                | KeyCode::Equal
                | KeyCode::Minus
                | KeyCode::NumpadAdd
                | KeyCode::NumpadSubtract
        );
        let is_taken = is_pressed
            && self.is_open
            && (key == KeyCode::Escape || is_for_map && self.view.is_focused);
        if is_taken {
            self.pressed_key = Some(key);
            self.held_key = Some(key);
        }
        is_taken
    }

    pub fn show(
        &mut self,
        context: &Context,
        state: &GameState,
        commands: &mut Vec<PlayerCommand>,
    ) {
        self.is_open = true;
        match self.pressed_key.take() {
            Some(KeyCode::Escape) => commands.push(PlayerCommand::Press(Action::TrafficMap)),
            Some(KeyCode::KeyF) => self.view.request_fit(),
            Some(KeyCode::Equal | KeyCode::NumpadAdd) => self.view.zoom_at_centre(1.5),
            Some(KeyCode::Minus | KeyCode::NumpadSubtract) => self.view.zoom_at_centre(1.0 / 1.5),
            _ => {}
        }

        let simulation = &state.simulation;
        let track = &simulation.world.track;
        if !matches!(&self.line, Some((sampled, _)) if Arc::ptr_eq(sampled, track)) {
            // shortcut: sampled on the main thread, once per track; move it to a thread as the
            // launcher does if opening the map ever stutters.
            self.line = Some((Arc::clone(track), LineMap::new(track)));
            self.view = MapView::default();
        }

        let mut summaries: Vec<Summary> = simulation
            .world
            .trains
            .iter()
            .map(|(&id, train)| summarise(simulation, id, train))
            .collect();
        self.sort(context.input(|input| input.time), &mut summaries);
        let player = simulation.player_train_id();
        let chosen = self
            .chosen
            .filter(|chosen| summaries.iter().any(|summary| summary.id == *chosen))
            .or(player);

        let screen = context.content_rect();
        show_fixed_area(context, "traffic map", screen, |ui| {
            ui.set_style(context.style_of(Theme::Light));
            ui.painter()
                .rect_filled(screen, CornerRadius::ZERO, GAP_COLOR);
            let top = screen.with_max_y(screen.top() + TOP_BAR_HEIGHT);
            let bottom = screen.with_min_y(screen.bottom() - BOTTOM_BAR_HEIGHT);
            let middle = Rect::from_min_max(
                pos2(screen.left(), top.bottom() + GAP),
                pos2(screen.right(), bottom.top() - GAP),
            );
            let list = middle.with_max_x(middle.left() + LIST_WIDTH);
            let centre = middle.with_min_x(list.right() + GAP);
            let stops = centre.with_min_y(centre.bottom() - STOPS_HEIGHT);
            let viewer = centre.with_max_y(stops.top() - GAP);

            self.show_top_bar(ui, top, state, &summaries, commands);
            if let Some(clicked) = show_list(ui, list, &summaries, chosen) {
                self.chosen = Some(clicked);
            }
            self.show_map(ui, viewer, simulation, &summaries, chosen);
            let chosen_summary = summaries.iter().find(|summary| Some(summary.id) == chosen);
            if let Some(summary) = chosen_summary {
                show_card(ui, viewer, simulation, summary);
                show_stops(ui, stops, simulation, summary);
            } else {
                ui.painter()
                    .rect_filled(stops, CornerRadius::ZERO, STUDIO.window);
            }

            ui.painter()
                .rect_filled(bottom, CornerRadius::ZERO, STUDIO.caption);
            text(
                ui,
                pos2(bottom.left() + CELL_PADDING, bottom.center().y),
                Align2::LEFT_CENTER,
                "The game goes on while this map is open.",
                STUDIO.muted,
            );
        });
    }

    /// The player first, then from the nearest train to the furthest.
    fn sort(&mut self, now: f64, summaries: &mut [Summary]) {
        let has_same_trains = self.order.len() == summaries.len()
            && summaries
                .iter()
                .all(|summary| self.order.contains(&summary.id));
        if !has_same_trains || now - self.sorted_at >= SORT_SECONDS {
            let player = summaries
                .iter()
                .find(|summary| summary.is_player)
                .map_or(DVec2::ZERO, |summary| summary.middle);
            summaries.sort_by(|first, second| {
                second.is_player.cmp(&first.is_player).then_with(|| {
                    first
                        .middle
                        .distance_squared(player)
                        .total_cmp(&second.middle.distance_squared(player))
                })
            });
            self.order = summaries.iter().map(|summary| summary.id).collect();
            self.sorted_at = now;
        } else {
            summaries.sort_by_key(|summary| self.order.iter().position(|&id| id == summary.id));
        }
    }

    fn show_top_bar(
        &mut self,
        ui: &Ui,
        bar: Rect,
        state: &GameState,
        summaries: &[Summary],
        commands: &mut Vec<PlayerCommand>,
    ) {
        ui.painter()
            .rect_filled(bar, CornerRadius::ZERO, STUDIO.caption);
        let title = bold_text(
            ui,
            pos2(bar.left() + CELL_PADDING, bar.center().y),
            Align2::LEFT_CENTER,
            "Trains on the line",
            STUDIO.text,
        );
        text(
            ui,
            pos2(title.right() + 6.0, bar.center().y),
            Align2::LEFT_CENTER,
            &time_text(state.simulation.world.clock_seconds()),
            STUDIO.text,
        );

        let button = |right: f32, width: f32| {
            Rect::from_min_size(
                pos2(right - width, bar.center().y - BUTTON_HEIGHT / 2.0),
                vec2(width, BUTTON_HEIGHT),
            )
        };
        let close = button(bar.right() - CELL_PADDING, 72.0);
        if show_button(ui, close, "close map", "", ButtonKind::Normal, &STUDIO) {
            commands.push(PlayerCommand::Press(Action::TrafficMap));
        }
        let label = text(
            ui,
            pos2(close.left() + CELL_PADDING, close.center().y),
            Align2::LEFT_CENTER,
            "Close",
            STUDIO.text,
        );
        text(
            ui,
            pos2(label.right() + 5.0, close.center().y),
            Align2::LEFT_CENTER,
            &key_text(state, Action::TrafficMap),
            STUDIO.muted,
        );
        let follow = button(close.left() - 6.0, 112.0);
        if show_button(
            ui,
            follow,
            "show my train",
            "Show my train",
            ButtonKind::Normal,
            &STUDIO,
        ) && let Some(player) = summaries.iter().find(|summary| summary.is_player)
        {
            self.chosen = Some(player.id);
            self.view.centre_on(player.middle, FOLLOW_PIXELS_PER_METRE);
        }
    }

    fn show_map(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        simulation: &Simulation,
        summaries: &[Summary],
        chosen: Option<TrainId>,
    ) {
        let Some((track, map)) = &self.line else {
            return;
        };
        // The chosen train and that of the player are never hidden by another one.
        let mut drawn: Vec<&Summary> = summaries.iter().collect();
        drawn.sort_by_key(|summary| {
            if Some(summary.id) == chosen {
                2
            } else {
                u8::from(summary.is_player)
            }
        });
        let trains: Vec<MapTrain> = drawn
            .iter()
            .filter_map(|summary| {
                let train = simulation.world.trains.get(&summary.id)?;
                let colour = if summary.is_player {
                    STUDIO.accent
                } else if summary.is_late() || summary.is_waiting {
                    STUDIO.warning
                } else {
                    STUDIO.text
                };
                Some(map_train(track, train, colour, Some(summary.id) == chosen))
            })
            .collect();
        if let Some(index) = show_traffic_line_map(ui, rect, map, &mut self.view, &trains) {
            self.chosen = Some(drawn[index].id);
        }
    }
}

fn flat_position(track: &Track, train: &Train, distance: f64) -> DVec2 {
    let position = train.travel_path().pose_at(track, distance).position;
    DVec2::new(position.x, position.z)
}

fn map_train(track: &Track, train: &Train, colour: Color32, is_chosen: bool) -> MapTrain {
    let (rear, front) = (train.rear_distance(), train.front_distance());
    let length = front - rear;
    let middle = (front + rear) / 2.0;
    let nose_start = front - NOSE_LENGTH.min(length / 2.0);
    let step_count = ((nose_start - rear) / BODY_SPACING).ceil().max(1.0) as usize;
    let at = |distance: f64| flat_position(track, train, distance);
    MapTrain {
        body: (0..=step_count)
            .map(|step| at(rear + (nose_start - rear) * step as f64 / step_count as f64))
            .collect(),
        front: at(front),
        middle: at(middle),
        heading: (at(middle + 1.0) - at(middle - 1.0)).normalize_or_zero(),
        length,
        colour,
        is_chosen,
    }
}

/// The stop where the train stands, if it stands at one of its trip.
fn standing_stop(simulation: &Simulation, id: TrainId, train: &Train) -> Option<usize> {
    if train.speed().abs() >= MOVING_SPEED {
        return None;
    }
    simulation
        .world
        .trips
        .get(&id)?
        .stops
        .iter()
        .position(|stop| {
            stop.start_distance < train.front_distance()
                && train.rear_distance() < stop.end_distance
        })
}

/// The times of the timetable and the expected ones are those of the last stops of the trip.
fn time_index(stop: usize, stop_count: usize, time_count: usize) -> Option<usize> {
    stop.checked_sub(stop_count.checked_sub(time_count)?)
}

fn planned_arrival(simulation: &Simulation, id: TrainId, stop: usize) -> Option<f64> {
    let stop_count = simulation.world.trips.get(&id)?.stops.len();
    let times = simulation.world.traffic.timetables.get(&id)?;
    let time = times.get(time_index(stop, stop_count, times.len())?)?;
    Some(time.arrival_seconds)
}

fn expected_arrival(simulation: &Simulation, id: TrainId, stop: usize) -> Option<f64> {
    let stop_count = simulation.world.trips.get(&id)?.stops.len();
    let times = simulation.world.traffic.expected_arrivals.get(&id)?;
    times
        .get(time_index(stop, stop_count, times.len())?)
        .copied()
}

fn station_and_track(simulation: &Simulation, id: TrainId, stop: usize) -> Option<(&str, &str)> {
    let stop = simulation.world.trips.get(&id)?.stops.get(stop)?;
    let platform = simulation.world.track.platform(stop.platform)?;
    Some((&platform.station, &platform.track))
}

fn train_name(simulation: &Simulation, id: TrainId) -> String {
    if Some(id) != simulation.player_train_id() {
        let service = simulation.day_traffic().and_then(|day| day.trains.get(&id));
        return service.map_or_else(|| format!("Train {}", id.0), |train| train.name.clone());
    }
    let last_stop = simulation
        .trip()
        .and_then(|trip| trip.stops.len().checked_sub(1));
    let ends = last_stop.and_then(|last| {
        Some((
            station_and_track(simulation, id, 0)?.0,
            station_and_track(simulation, id, last)?.0,
        ))
    });
    let Some((origin, destination)) = ends else {
        return "Your train".to_owned();
    };
    let departure = simulation
        .world
        .traffic
        .timetables
        .get(&id)
        .and_then(|times| times.first()?.departure_seconds);
    match departure {
        Some(seconds) => format!("{origin} - {destination} {}", time_text(seconds)),
        None => format!("{origin} - {destination}"),
    }
}

fn summarise(simulation: &Simulation, id: TrainId, train: &Train) -> Summary {
    let front = train.front_distance();
    let next_stop = simulation.world.trips.get(&id).and_then(|trip| {
        standing_stop(simulation, id, train).or_else(|| {
            let next = trip.next_stop(front);
            next.and_then(|next| {
                trip.stops
                    .iter()
                    .position(|stop| stop.end_distance == next.end_distance)
            })
            .or_else(|| trip.stops.len().checked_sub(1))
        })
    });
    // The origin has no time of its own.
    let next_stop = next_stop.map(|stop| {
        let stop_count = simulation
            .world
            .trips
            .get(&id)
            .map_or(0, |trip| trip.stops.len());
        if stop == 0 && stop_count > 1 { 1 } else { stop }
    });
    let is_standing = train.speed().abs() < MOVING_SPEED;
    Summary {
        id,
        name: train_name(simulation, id),
        is_player: Some(id) == simulation.player_train_id(),
        next_stop,
        planned: next_stop.and_then(|stop| planned_arrival(simulation, id, stop)),
        expected: next_stop.and_then(|stop| expected_arrival(simulation, id, stop)),
        is_standing,
        is_waiting: is_standing && simulation.world.train_wait(id).is_some(),
        middle: flat_position(
            &simulation.world.track,
            train,
            (front + train.rear_distance()) / 2.0,
        ),
    }
}

fn state_text(simulation: &Simulation, summary: &Summary) -> String {
    let id = summary.id;
    let Some(train) = simulation.world.trains.get(&id) else {
        return String::new();
    };
    let stop = standing_stop(simulation, id, train);
    let stop_count = simulation
        .world
        .trips
        .get(&id)
        .map_or(0, |trip| trip.stops.len());
    let driver = simulation.world.ai_drivers.get(&id);
    let state = match driver {
        Some(driver) => driver.state(),
        None if !summary.is_standing => DriverState::Running,
        None if summary.is_waiting => DriverState::WaitingForSignal,
        None if stop_count == 0 || stop.is_some_and(|stop| stop + 1 == stop_count) => {
            DriverState::Finished
        }
        None if stop.is_some() => DriverState::AtStop,
        None => return "Stopped".to_owned(),
    };
    match state {
        DriverState::Running => "Running".to_owned(),
        DriverState::WaitingForSignal => "Waits at a signal".to_owned(),
        DriverState::AtStop => "At the platform".to_owned(),
        DriverState::WaitingToDepart => driver
            .and_then(|driver| *driver.departure_times.get(stop.unwrap_or(0))?)
            .map_or_else(
                || "At the platform".to_owned(),
                |seconds| format!("Leaves at {}", time_text(seconds)),
            ),
        DriverState::Finished | DriverState::WithoutTrip => "Ends here".to_owned(),
    }
}

fn wait_text(simulation: &Simulation, summary: &Summary) -> Option<String> {
    if !summary.is_standing {
        return None;
    }
    let wait = simulation.world.train_wait(summary.id)?;
    let name = if Some(wait.waits_for) == simulation.player_train_id() {
        "your train".to_owned()
    } else {
        train_name(simulation, wait.waits_for)
    };
    Some(match wait.platform {
        Some((station, track)) => format!("Waits for {name} to leave track {track} of {station}."),
        None => format!("Waits for {name}."),
    })
}

fn bold_font() -> FontId {
    FontId::new(TEXT_SIZE, heading_font().family)
}

fn text(ui: &Ui, position: Pos2, anchor: Align2, content: &str, colour: Color32) -> Rect {
    let font = FontId::proportional(TEXT_SIZE);
    ui.painter().text(position, anchor, content, font, colour)
}

fn bold_text(ui: &Ui, position: Pos2, anchor: Align2, content: &str, colour: Color32) -> Rect {
    ui.painter()
        .text(position, anchor, content, bold_font(), colour)
}

/// On one line, cut with an ellipsis, in the middle of the height of the cell.
/// Returns the right end of the text.
fn cut_text(ui: &Ui, cell: Rect, content: &str, font: FontId, colour: Color32) -> f32 {
    let width = cell.width() - 2.0 * CELL_PADDING;
    let mut job = LayoutJob::simple_singleline(content.to_owned(), font, colour);
    job.wrap = TextWrapping::truncate_at_width(width.max(0.0));
    let galley = ui.painter().layout_job(job);
    let position = pos2(
        cell.left() + CELL_PADDING,
        cell.center().y - galley.size().y / 2.0,
    );
    let end = position.x + galley.size().x;
    ui.painter().galley(position, galley, colour);
    end
}

fn number_text(ui: &Ui, cell: Rect, content: &str, colour: Color32) {
    let position = pos2(cell.right() - CELL_PADDING, cell.center().y);
    text(ui, position, Align2::RIGHT_CENTER, content, colour);
}

/// A panel with its head. Returns what is below the head.
fn show_head(ui: &Ui, panel: Rect, title: &str) -> Rect {
    let painter = ui.painter();
    painter.rect_filled(panel, CornerRadius::ZERO, STUDIO.window);
    let head = panel.with_max_y(panel.top() + HEAD_HEIGHT);
    painter.rect_filled(head, CornerRadius::ZERO, STUDIO.caption);
    painter.hline(head.x_range(), head.bottom() - 0.5, (1.0, GAP_COLOR));
    cut_text(ui, head, title, bold_font(), STUDIO.text);
    panel.with_min_y(head.bottom())
}

/// The names of the columns, each with its place and whether it holds numbers. Returns what is below.
fn show_columns(ui: &Ui, rect: Rect, columns: &[(&str, f32, f32, bool)]) -> Rect {
    let row = rect.with_max_y(rect.top() + COLUMNS_HEIGHT);
    for &(title, left, width, is_number) in columns {
        let cell = Rect::from_min_size(
            pos2(row.left() + left, row.top()),
            vec2(width, row.height()),
        );
        if is_number {
            number_text(ui, cell, title, STUDIO.muted);
        } else {
            cut_text(
                ui,
                cell,
                title,
                FontId::proportional(TEXT_SIZE),
                STUDIO.muted,
            );
        }
    }
    ui.painter()
        .hline(row.x_range(), row.bottom() - 0.5, (1.0, STUDIO.border));
    rect.with_min_y(row.bottom())
}

/// Striped rows that scroll. `add_row` draws the cells.
fn show_rows(
    ui: &mut Ui,
    rect: Rect,
    name: &str,
    row_count: usize,
    selected: Option<usize>,
    mut add_row: impl FnMut(&Ui, Rect, usize),
) -> Option<usize> {
    let mut clicked = None;
    let mut body = ui.new_child(UiBuilder::new().id_salt(name).max_rect(rect));
    body.set_clip_rect(rect.intersect(ui.clip_rect()));
    body.spacing_mut().item_spacing.y = 0.0;
    ScrollArea::vertical()
        .id_salt(name)
        .auto_shrink(false)
        .show_rows(&mut body, ROW_HEIGHT, row_count, |ui, range| {
            for index in range {
                let size = vec2(ui.available_width(), ROW_HEIGHT);
                let (row, response) = ui.allocate_exact_size(size, Sense::click());
                let fill = if selected == Some(index) {
                    SELECTED_ROW
                } else if response.hovered() {
                    STUDIO.caption
                } else if index % 2 == 1 {
                    STRIPE
                } else {
                    STUDIO.window
                };
                ui.painter().rect_filled(row, CornerRadius::ZERO, fill);
                add_row(ui, row, index);
                if response.clicked() {
                    clicked = Some(index);
                }
            }
        });
    clicked
}

fn cell(row: Rect, left: f32, width: f32) -> Rect {
    Rect::from_min_size(
        pos2(row.left() + left, row.top()),
        vec2(width, row.height()),
    )
}

fn show_list(
    ui: &mut Ui,
    panel: Rect,
    summaries: &[Summary],
    chosen: Option<TrainId>,
) -> Option<TrainId> {
    let below_head = show_head(ui, panel, "Trains");
    number_text(
        ui,
        panel.with_max_y(panel.top() + HEAD_HEIGHT),
        &summaries.len().to_string(),
        STUDIO.muted,
    );
    let name_width = panel.width() - EXPECTED_COLUMN_WIDTH - LATE_COLUMN_WIDTH;
    let expected_left = name_width;
    let late_left = name_width + EXPECTED_COLUMN_WIDTH;
    let body = show_columns(
        ui,
        below_head,
        &[
            ("Train", 0.0, name_width, false),
            ("Next stop", expected_left, EXPECTED_COLUMN_WIDTH, true),
            ("Late", late_left, LATE_COLUMN_WIDTH, true),
        ],
    );
    let selected = summaries
        .iter()
        .position(|summary| Some(summary.id) == chosen);
    let clicked = show_rows(
        ui,
        body,
        "traffic trains",
        summaries.len(),
        selected,
        |ui, row, index| {
            let summary = &summaries[index];
            let name_cell = cell(row, 0.0, name_width);
            let (name, font, colour) = if summary.is_player {
                let name = format!("You, {}", summary.name);
                (name, bold_font(), STUDIO.accent)
            } else {
                let font = FontId::proportional(TEXT_SIZE);
                (summary.name.clone(), font, STUDIO.text)
            };
            // The departure time tells two trains of a service apart: only the stations are cut.
            match name.rsplit_once(' ').filter(|(_, time)| time.contains(':')) {
                Some((stations, time)) => {
                    let stations_cell = name_cell.with_max_x(name_cell.right() - DEPARTURE_WIDTH);
                    let end = cut_text(ui, stations_cell, stations, font.clone(), colour);
                    let place = pos2(end + 4.0, name_cell.center().y);
                    ui.painter()
                        .text(place, Align2::LEFT_CENTER, time, font, colour);
                }
                None => {
                    cut_text(ui, name_cell, &name, font, colour);
                }
            }
            if let Some(expected) = summary.expected {
                let expected_cell = cell(row, expected_left, EXPECTED_COLUMN_WIDTH);
                number_text(ui, expected_cell, &time_text(expected), STUDIO.text);
            }
            let colour = if summary.is_late() {
                STUDIO.warning
            } else {
                STUDIO.text
            };
            let late_cell = cell(row, late_left, LATE_COLUMN_WIDTH);
            number_text(ui, late_cell, &summary.late_text(), colour);
        },
    );
    clicked.map(|index| summaries[index].id)
}

fn show_card(ui: &Ui, viewer: Rect, simulation: &Simulation, summary: &Summary) {
    let next_station = summary
        .next_stop
        .and_then(|stop| station_and_track(simulation, summary.id, stop))
        .map_or("", |(station, _)| station);
    let speed = simulation
        .world
        .trains
        .get(&summary.id)
        .map_or(0.0, |train| train.speed().abs() * 3.6);
    let warning_or_text = |is_warning: bool| {
        if is_warning {
            STUDIO.warning
        } else {
            STUDIO.text
        }
    };
    let rows = [
        (
            "State",
            state_text(simulation, summary),
            warning_or_text(summary.is_waiting),
        ),
        ("Speed", format!("{speed:.0} km/h"), STUDIO.text),
        ("Next stop", next_station.to_owned(), STUDIO.text),
        (
            "Late",
            summary.late_text(),
            warning_or_text(summary.is_late()),
        ),
    ];
    let wait = wait_text(simulation, summary).map(|wait| {
        ui.painter().layout(
            wait,
            FontId::proportional(TEXT_SIZE),
            STUDIO.text,
            CARD_WIDTH - 2.0 * CELL_PADDING,
        )
    });

    let facts_height = 12.0 + rows.len() as f32 * (CARD_ROW_HEIGHT + CARD_ROW_GAP) - CARD_ROW_GAP;
    let wait_height = wait.as_ref().map_or(0.0, |wait| wait.size().y + 13.0);
    let card = Rect::from_min_size(
        pos2(viewer.right() - 8.0 - CARD_WIDTH, viewer.top() + 8.0),
        vec2(
            CARD_WIDTH,
            2.0 + CARD_TITLE_HEIGHT + facts_height + wait_height,
        ),
    );
    // Takes the clicks meant for the map behind.
    ui.interact(
        card,
        ui.scope_id().with("traffic card"),
        Sense::click_and_drag(),
    );
    let painter = ui.painter();
    painter.rect(
        card,
        CornerRadius::ZERO,
        STUDIO.window,
        Stroke::new(1.0, STUDIO.border),
        StrokeKind::Inside,
    );
    let inside = card.shrink(1.0);
    let title = inside.with_max_y(inside.top() + CARD_TITLE_HEIGHT);
    painter.rect_filled(title, CornerRadius::ZERO, STUDIO.caption);
    let name = if summary.is_player {
        "Your train"
    } else {
        &summary.name
    };
    cut_text(ui, title, name, bold_font(), STUDIO.text);

    let value_left = inside.left() + CELL_PADDING + CARD_LABEL_WIDTH;
    let mut top = title.bottom() + 6.0;
    for (label, value, colour) in rows {
        let row = Rect::from_min_max(
            pos2(inside.left(), top),
            pos2(inside.right(), top + CARD_ROW_HEIGHT),
        );
        cut_text(
            ui,
            row.with_max_x(value_left + CELL_PADDING),
            label,
            FontId::proportional(TEXT_SIZE),
            STUDIO.muted,
        );
        let value_cell = row.with_min_x(value_left);
        cut_text(
            ui,
            value_cell,
            &value,
            FontId::proportional(TEXT_SIZE),
            colour,
        );
        top += CARD_ROW_HEIGHT + CARD_ROW_GAP;
    }
    if let Some(wait) = wait {
        let line = title.bottom() + facts_height;
        painter.hline(inside.x_range(), line, (1.0, STUDIO.border));
        painter.galley(
            pos2(inside.left() + CELL_PADDING, line + 6.0),
            wait,
            STUDIO.text,
        );
    }
}

fn show_stops(ui: &mut Ui, panel: Rect, simulation: &Simulation, summary: &Summary) {
    let standing_at = simulation
        .world
        .trains
        .get(&summary.id)
        .and_then(|train| standing_stop(simulation, summary.id, train));
    let below_head = show_head(ui, panel, &summary.name);
    let id = summary.id;
    let stop_count = simulation
        .world
        .trips
        .get(&id)
        .map_or(0, |trip| trip.stops.len());
    // As wide as the longest station, as the table of the mockup.
    let station_width = (0..stop_count)
        .filter_map(|stop| station_and_track(simulation, id, stop))
        .map(|(station, _)| {
            let font = FontId::proportional(TEXT_SIZE);
            let galley = ui
                .painter()
                .layout_no_wrap(station.to_owned(), font, STUDIO.text);
            galley.size().x.ceil() + 2.0 * CELL_PADDING
        })
        .fold(120.0_f32, f32::max);
    let planned_left = station_width;
    let expected_left = planned_left + TIME_COLUMN_WIDTH;
    let track_left = expected_left + TIME_COLUMN_WIDTH;
    let body = show_columns(
        ui,
        below_head,
        &[
            ("Station", 0.0, station_width, false),
            ("Planned", planned_left, TIME_COLUMN_WIDTH, true),
            ("Expected", expected_left, TIME_COLUMN_WIDTH, true),
            ("Track", track_left, TRACK_COLUMN_WIDTH, false),
        ],
    );
    show_rows(
        ui,
        body,
        "traffic stops",
        stop_count,
        None,
        |ui, row, stop| {
            let Some((station, track)) = station_and_track(simulation, id, stop) else {
                return;
            };
            let is_passed =
                summary.next_stop.is_some_and(|next| stop < next) && standing_at != Some(stop);
            let colour = if is_passed { STUDIO.muted } else { STUDIO.text };
            let font = FontId::proportional(TEXT_SIZE);
            cut_text(
                ui,
                cell(row, 0.0, station_width),
                station,
                font.clone(),
                colour,
            );
            let planned = planned_arrival(simulation, id, stop);
            if let Some(planned) = planned {
                let planned_cell = cell(row, planned_left, TIME_COLUMN_WIDTH);
                number_text(ui, planned_cell, &time_text(planned), colour);
            }
            let expected_cell = cell(row, expected_left, TIME_COLUMN_WIDTH);
            if is_passed {
                number_text(ui, expected_cell, "left", colour);
            } else if let Some(expected) = expected_arrival(simulation, id, stop) {
                let colour = if summary.is_late() {
                    STUDIO.warning
                } else {
                    colour
                };
                number_text(ui, expected_cell, &time_text(expected), colour);
            }
            cut_text(
                ui,
                cell(row, track_left, TRACK_COLUMN_WIDTH),
                track,
                font,
                colour,
            );
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lateness_is_rounded_down_and_times_match_the_last_stops() {
        assert_eq!(late_text(late_minutes(100.0, 159.0)), "on time");
        assert_eq!(late_text(late_minutes(100.0, 40.0)), "on time");
        assert_eq!(late_text(late_minutes(100.0, 399.0)), "+4 min");
        assert_eq!(late_text(late_minutes(100.0, f64::INFINITY)), "?");
        assert_eq!(time_index(3, 5, 2), Some(0));
        assert_eq!(time_index(2, 5, 2), None);
    }
}
