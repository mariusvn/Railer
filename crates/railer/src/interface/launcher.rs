//! Choice of a route, a train and a trip. Mockup: docs/ui-mockups/launcher.html.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Context;
use egui::{Align2, CornerRadius, Rect, ScrollArea, Sense, Stroke, TextEdit, Ui, Vec2, pos2, vec2};
use railer_sim::format::track::PlatformId;
use railer_sim::track::Track;
use railer_sim::trip::Trip;

use super::style::{LIGHT, TEXT_SIZE, heading_font};
use super::widgets::{
    ButtonKind, FIELD_HEIGHT, PRIMARY_BUTTON_WIDTH, WINDOW_PADDING, allocate_row, child_ui,
    footer_button_top, show_button, show_checkbox, show_choice, show_field_frame, show_focus,
    show_paragraph, show_text, show_text_in, show_text_within, show_window, text_width,
};
use crate::catalogue::{Catalogue, find_trip};
use crate::game::{PlayerCommand, Screen};
use crate::settings::UserSettings;
use crate::trip_request::{
    DEFAULT_START_TIME, HandlingChoice, IntermediateCall, Season, TrainState, TripRequest, Weather,
    parse_clock_time,
};

const WINDOW_SIZE: Vec2 = vec2(880.0, 663.0);

// Positions from the top left of the content of the window.
const LIST_SIZE: Vec2 = vec2(504.0, 245.0);
const ROUTE_LIST_TOP: f32 = 37.0;
const TRAIN_LIST_TOP: f32 = 324.0;
const DIVIDER_LEFT: f32 = 528.0;
const TRIP_LEFT: f32 = 541.0;
const TRIP_WIDTH: f32 = 325.0;
const STATION_LIST: (f32, f32) = (115.0, 150.0);
const CONDITIONS_TOP: f32 = 275.0;
const FIELD_STEP: f32 = 36.0;
/// Of the labels of the conditions.
const LABEL_WIDTH: f32 = 75.0;
/// A field with the two lines of its explanation under it.
const EXPLAINED_FIELD_STEP: f32 = 79.0;

// Columns of the lists of routes and trains.
const LIST_HEADER_HEIGHT: f32 = 29.0;
const LIST_ROW_HEIGHT: f32 = 27.6;
const NAME_LEFT: f32 = 8.0;
const LENGTH_RIGHT: f32 = 378.0;
const LAST_COLUMN_LEFT: f32 = 402.0;

// Columns of the list of stations.
const STATION_ROW_HEIGHT: f32 = 30.0;
const STATION_LINE_CENTRE: f32 = 16.0;
const STATION_NAME_LEFT: f32 = 32.0;
const STATION_NAME_RIGHT: f32 = 215.0;
const TRACK_CHOICE_SIZE: Vec2 = vec2(84.0, 24.0);
const DISTANCE_RIGHT: f32 = 259.0;
const STOP_LEFT: f32 = 275.0;

pub struct Launcher {
    catalogue: Catalogue,
    route_index: usize,
    train_index: usize,
    origin: String,
    destination: String,
    /// Chosen by the player, by station. The shortest way decides for the others.
    chosen_platforms: BTreeMap<String, PlatformId>,
    skipped_stations: BTreeSet<String>,
    start_time: String,
    season: Season,
    weather: Weather,
    /// Found again after each change.
    stations: Vec<PlannedStation>,
    problem: Option<String>,
}

struct PlannedStation {
    name: String,
    platform: PlatformId,
    /// Every platform of the station, with the name of its track.
    choices: Vec<(PlatformId, String)>,
    /// Metres from the origin.
    distance: f64,
}

struct ListRow {
    name: String,
    /// Shown after the name, fainter.
    note: &'static str,
    length: String,
    last_column: String,
}

impl Launcher {
    pub fn new() -> Self {
        let catalogue = Catalogue::load();
        // Something that can be driven at once: the shortest train with an engine.
        let train_index = catalogue
            .trains
            .iter()
            .enumerate()
            .filter_map(|(index, train)| Some((index, train.content.as_ref().ok()?)))
            .filter(|(_, content)| content.is_powered)
            .min_by(|(_, first), (_, second)| first.length.total_cmp(&second.length))
            .map_or(0, |(index, _)| index);
        let mut launcher = Self {
            catalogue,
            route_index: 0,
            train_index,
            origin: String::new(),
            destination: String::new(),
            chosen_platforms: BTreeMap::new(),
            skipped_stations: BTreeSet::new(),
            start_time: DEFAULT_START_TIME.to_owned(),
            season: Season::default(),
            weather: Weather::default(),
            stations: Vec::new(),
            problem: None,
        };
        launcher.choose_route(0);
        launcher
    }

    fn choose_route(&mut self, route_index: usize) {
        self.route_index = route_index;
        self.chosen_platforms.clear();
        self.skipped_stations.clear();
        let station_names = self.station_names();
        self.origin = station_names.first().cloned().unwrap_or_default();
        self.destination = station_names.last().cloned().unwrap_or_default();
        self.plan();
    }

    fn track(&self) -> Option<&Track> {
        let route = self.catalogue.routes.get(self.route_index)?;
        Some(&route.content.as_ref().ok()?.track)
    }

    /// In the order of the route file.
    fn station_names(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for platform in self.track().map_or(&[][..], Track::platforms) {
            if !names.contains(&platform.station) {
                names.push(platform.station.clone());
            }
        }
        names
    }

    fn plan(&mut self) {
        self.stations.clear();
        self.problem = self
            .find_stations()
            .and_then(|stations| {
                self.stations = stations;
                self.check_trip()
            })
            .err()
            .map(|error| sentence(&format!("{error:#}")));
    }

    /// Those along the way, with the platforms chosen by the player.
    fn find_stations(&self) -> anyhow::Result<Vec<PlannedStation>> {
        let route = self
            .catalogue
            .routes
            .get(self.route_index)
            .context("no route found in content/routes")?;
        let track = &route
            .content
            .as_ref()
            .map_err(|error| anyhow::anyhow!("{error}"))?
            .track;
        anyhow::ensure!(
            self.origin != self.destination,
            "choose two different stations"
        );

        let shortest_trip = self.shortest_trip(track)?;
        let platforms: Vec<PlatformId> = shortest_trip
            .platforms
            .iter()
            .filter(|met| {
                (shortest_trip.stops[0].start_distance..=shortest_trip.stops[1].start_distance)
                    .contains(&met.start_distance)
            })
            .map(|met| met.platform)
            .collect();
        let mut stations: Vec<PlannedStation> = Vec::new();
        for platform in platforms {
            let Some(platform) = track.platform(platform) else {
                continue;
            };
            if stations.iter().any(|known| known.name == platform.station) {
                continue;
            }
            let choices: Vec<(PlatformId, String)> = track
                .platforms()
                .iter()
                .filter(|other| other.station == platform.station)
                .map(|other| (other.id, other.track.clone()))
                .collect();
            stations.push(PlannedStation {
                platform: self
                    .chosen_platforms
                    .get(&platform.station)
                    .copied()
                    .unwrap_or(platform.id),
                name: platform.station.clone(),
                choices,
                distance: 0.0,
            });
        }
        let chosen: Vec<PlatformId> = stations.iter().map(|station| station.platform).collect();
        // A choice that leads nowhere is reported by `check_trip`: the list has to stay, to change it.
        if let Ok(trip) = find_trip(track, &chosen, 0.0) {
            for (station, stop) in stations.iter_mut().zip(&trip.stops) {
                station.distance = stop.end_distance - trip.stops[0].end_distance;
            }
        }
        Ok(stations)
    }

    /// Between the origin and the destination, by the best of their platforms.
    fn shortest_trip(&self, track: &Track) -> anyhow::Result<Trip> {
        let candidates = |station: &str| -> Vec<PlatformId> {
            match self.chosen_platforms.get(station) {
                Some(&platform) => vec![platform],
                None => track
                    .platforms()
                    .iter()
                    .filter(|platform| platform.station == station)
                    .map(|platform| platform.id)
                    .collect(),
            }
        };
        let trip_length = |trip: &Trip| trip.stops[1].end_distance - trip.stops[0].end_distance;
        let destinations = candidates(&self.destination);
        candidates(&self.origin)
            .into_iter()
            .flat_map(|origin| {
                destinations
                    .iter()
                    .map(move |&destination| [origin, destination])
            })
            .filter_map(|platforms| find_trip(track, &platforms, 0.0).ok())
            .min_by(|first, second| trip_length(first).total_cmp(&trip_length(second)))
            .with_context(|| {
                format!(
                    "no way from {} to {} without reversing",
                    self.origin, self.destination
                )
            })
    }

    fn check_trip(&self) -> anyhow::Result<()> {
        let train = self
            .catalogue
            .trains
            .get(self.train_index)
            .context("no train found in content/consists")?
            .content
            .as_ref()
            .map_err(|error| anyhow::anyhow!("{error}"))?;
        parse_clock_time(&self.start_time)?;
        let track = self.track().context("this route cannot be read")?;
        let platforms: Vec<PlatformId> = self
            .stations
            .iter()
            .map(|station| station.platform)
            .collect();
        find_trip(track, &platforms, train.length)?;
        Ok(())
    }

    fn request(&self, settings: &UserSettings) -> Option<TripRequest> {
        let (origin, others) = self.stations.split_first()?;
        let (destination, between) = others.split_last()?;
        Some(TripRequest {
            route: self.catalogue.routes.get(self.route_index)?.folder.clone(),
            train: self
                .catalogue
                .trains
                .get(self.train_index)?
                .file_name
                .clone(),
            origin: origin.platform,
            destination: destination.platform,
            between: between
                .iter()
                .map(|station| IntermediateCall {
                    platform: station.platform,
                    stop: !self.skipped_stations.contains(&station.name),
                })
                .collect(),
            start_time: self.start_time.clone(),
            season: self.season,
            weather: self.weather,
            weather_conditions: None,
            safety_systems_isolated: settings.are_safety_systems_isolated,
            train_state: settings.train_state,
            handling: settings.handling,
        })
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        settings: &UserSettings,
        commands: &mut Vec<PlayerCommand>,
    ) {
        let content = show_window(ui, WINDOW_SIZE, "Railer", &LIGHT);
        let border = Stroke::new(1.0, LIGHT.border);
        ui.painter().vline(
            content.left() + DIVIDER_LEFT + 0.5,
            content.y_range(),
            border,
        );
        self.show_routes(ui, content);
        self.show_trains(ui, content);
        self.show_trip(ui, content, settings, commands);
        self.show_footer(ui, content, settings, commands);
    }

    fn show_routes(&mut self, ui: &mut Ui, content: Rect) {
        let rows: Vec<ListRow> = self
            .catalogue
            .routes
            .iter()
            .map(|route| ListRow {
                name: route.name.clone(),
                note: "",
                length: route.content.as_ref().map_or_else(
                    |_| String::new(),
                    |content| format!("{:.1} km", content.length / 1000.0),
                ),
                last_column: match &route.content {
                    Ok(_) => "Installed".to_owned(),
                    Err(_) => "Invalid".to_owned(),
                },
            })
            .collect();
        let headers = ["Name", "Length", "Content"];
        let rect = list_rect(content, ROUTE_LIST_TOP);
        show_heading(ui, rect, "Route");
        if let Some(index) = show_list(ui, rect, "routes", headers, &rows, self.route_index) {
            self.choose_route(index);
        }
    }

    fn show_trains(&mut self, ui: &mut Ui, content: Rect) {
        let rows: Vec<ListRow> = self
            .catalogue
            .trains
            .iter()
            .map(|train| match &train.content {
                Ok(content) => ListRow {
                    name: train.name.clone(),
                    note: if content.is_model_missing {
                        "no 3D model"
                    } else {
                        ""
                    },
                    length: format!("{:.0} m", content.length),
                    last_column: content
                        .maximum_speed_kilometres_per_hour
                        .map_or_else(String::new, |speed| format!("{speed:.0} km/h")),
                },
                Err(_) => ListRow {
                    name: train.name.clone(),
                    note: "",
                    length: String::new(),
                    last_column: "Invalid".to_owned(),
                },
            })
            .collect();
        let headers = ["Name", "Length", "Max. speed"];
        let rect = list_rect(content, TRAIN_LIST_TOP);
        show_heading(ui, rect, "Train");
        if let Some(index) = show_list(ui, rect, "trains", headers, &rows, self.train_index) {
            self.train_index = index;
            self.plan();
        }
    }

    fn show_trip(
        &mut self,
        ui: &mut Ui,
        content: Rect,
        settings: &UserSettings,
        commands: &mut Vec<PlayerCommand>,
    ) {
        let left = content.left() + TRIP_LEFT;
        let field = |label_width: f32, top: f32| {
            Rect::from_min_size(
                pos2(left + label_width, content.top() + top),
                vec2(TRIP_WIDTH - label_width, FIELD_HEIGHT),
            )
        };
        let show_label = |ui: &Ui, field: Rect, label: &str| {
            let position = pos2(left, field.center().y);
            show_text(ui, position, Align2::LEFT_CENTER, label, LIGHT.text);
        };
        let first_field = field(44.0, 41.0);
        show_text_in(
            ui,
            pos2(left, first_field.top() - 20.0),
            Align2::LEFT_CENTER,
            "Trip",
            heading_font(),
            LIGHT.text,
        );

        let station_names = self.station_names();
        let names: Vec<&str> = station_names.iter().map(String::as_str).collect();
        show_label(ui, first_field, "From");
        let origin = show_choice(ui, first_field, "origin", &self.origin, &names, |_| true);
        let second_field = field(44.0, 41.0 + FIELD_STEP);
        show_label(ui, second_field, "To");
        let destination = show_choice(
            ui,
            second_field,
            "destination",
            &self.destination,
            &names,
            |_| true,
        );
        if let Some(index) = origin {
            self.origin.clone_from(&station_names[index]);
        }
        if let Some(index) = destination {
            self.destination.clone_from(&station_names[index]);
        }
        let mut is_changed = origin.is_some() || destination.is_some();

        let stations_rect = Rect::from_min_size(
            pos2(left, content.top() + STATION_LIST.0),
            vec2(TRIP_WIDTH, STATION_LIST.1),
        );
        is_changed |= self.show_stations(ui, stations_rect);

        let time_field = field(LABEL_WIDTH, CONDITIONS_TOP);
        show_label(ui, time_field, "Start time");
        let text_edit = TextEdit::singleline(&mut self.start_time)
            .char_limit(5)
            .margin(egui::Margin::symmetric(8, 2))
            .align(egui::Align2::LEFT_CENTER)
            .min_size(time_field.size());
        is_changed |= ui.place(time_field, text_edit).changed();

        let season_field = field(LABEL_WIDTH, CONDITIONS_TOP + FIELD_STEP);
        show_label(ui, season_field, "Season");
        let titles = Season::ALL.map(Season::title);
        let season = show_choice(
            ui,
            season_field,
            "season",
            self.season.title(),
            &titles,
            |_| true,
        );
        if let Some(index) = season {
            self.season = Season::ALL[index];
        }
        let weather_field = field(LABEL_WIDTH, CONDITIONS_TOP + 2.0 * FIELD_STEP);
        show_label(ui, weather_field, "Weather");
        let titles = Weather::ALL.map(Weather::title);
        let weather = show_choice(
            ui,
            weather_field,
            "weather",
            self.weather.title(),
            &titles,
            |_| true,
        );
        if let Some(index) = weather {
            self.weather = Weather::ALL[index];
        }

        let safety_field = field(LABEL_WIDTH, CONDITIONS_TOP + 3.0 * FIELD_STEP);
        show_label(ui, safety_field, "Safety");
        let layout = egui::Layout::left_to_right(egui::Align::Center);
        let mut safety_ui = child_ui(ui, safety_field.min, safety_field.size(), layout);
        let mut is_active = !settings.are_safety_systems_isolated;
        let title = "Speed control and signal repetition";
        if show_checkbox(&mut safety_ui, &mut is_active, title, &LIGHT).changed() {
            let mut settings = settings.clone();
            settings.are_safety_systems_isolated = !is_active;
            commands.push(PlayerCommand::ChangeSettings(settings));
        }

        let state_field = field(LABEL_WIDTH, CONDITIONS_TOP + 4.0 * FIELD_STEP);
        show_label(ui, state_field, "Train state");
        let titles = TrainState::ALL.map(TrainState::title);
        let train_state = show_choice(
            ui,
            state_field,
            "train state",
            settings.train_state.title(),
            &titles,
            |_| true,
        );
        show_explanation(ui, state_field, settings.train_state.explanation());
        if let Some(index) = train_state {
            let mut settings = settings.clone();
            settings.train_state = TrainState::ALL[index];
            commands.push(PlayerCommand::ChangeSettings(settings));
        }
        let handling_field = state_field.translate(vec2(0.0, EXPLAINED_FIELD_STEP));
        show_label(ui, handling_field, "Handling");
        let titles = HandlingChoice::ALL.map(HandlingChoice::title);
        let handling = show_choice(
            ui,
            handling_field,
            "handling",
            settings.handling.title(),
            &titles,
            |_| true,
        );
        show_explanation(ui, handling_field, settings.handling.explanation());
        if let Some(index) = handling {
            let mut settings = settings.clone();
            settings.handling = HandlingChoice::ALL[index];
            commands.push(PlayerCommand::ChangeSettings(settings));
        }
        if is_changed {
            self.plan();
        }
    }

    /// Returns true when a track or a stop changed.
    fn show_stations(&mut self, ui: &mut Ui, rect: Rect) -> bool {
        show_field_frame(ui, rect, &LIGHT);
        let inside = rect.shrink(1.0);
        let header = Rect::from_min_size(inside.min, vec2(inside.width(), STATION_ROW_HEIGHT));
        for (x, anchor, title) in [
            (STATION_NAME_LEFT, Align2::LEFT_CENTER, "Station"),
            (DISTANCE_RIGHT, Align2::RIGHT_CENTER, "km"),
            (STOP_LEFT, Align2::LEFT_CENTER, "Stop"),
        ] {
            let position = header.left_center() + vec2(x, 0.0);
            show_text(ui, position, anchor, title, LIGHT.muted);
        }
        ui.painter().hline(
            header.x_range(),
            header.bottom() - 0.5,
            Stroke::new(1.0, LIGHT.border),
        );

        let rows = Rect::from_min_max(pos2(inside.left(), header.bottom()), inside.max);
        let layout = egui::Layout::top_down(egui::Align::Min);
        let mut rows_ui = child_ui(ui, rows.min, rows.size(), layout);
        rows_ui.spacing_mut().item_spacing = Vec2::ZERO;
        let mut is_changed = false;
        ScrollArea::vertical()
            .id_salt("stations")
            .auto_shrink(false)
            .show(&mut rows_ui, |ui| {
                let last_index = self.stations.len().saturating_sub(1);
                for (index, station) in self.stations.iter().enumerate() {
                    let row = allocate_row(ui, STATION_ROW_HEIGHT);
                    let is_end = index == 0 || index == last_index;
                    let mut is_stop = is_end || !self.skipped_stations.contains(&station.name);
                    show_station_line(ui, row, index == 0, index == last_index, is_stop);

                    let name_rect = Rect::from_min_max(
                        row.left_top() + vec2(STATION_NAME_LEFT, 0.0),
                        pos2(row.left() + STATION_NAME_RIGHT, row.bottom()),
                    );
                    if station.choices.len() > 1 {
                        let choice_rect = Rect::from_center_size(
                            name_rect.right_center() - vec2(TRACK_CHOICE_SIZE.x / 2.0, 0.0),
                            TRACK_CHOICE_SIZE,
                        );
                        let text_rect = name_rect.with_max_x(choice_rect.left() - 8.0);
                        show_text_within(ui, text_rect, &station.name, LIGHT.text);
                        if let Some(platform) = show_track_choice(ui, choice_rect, station) {
                            self.chosen_platforms.insert(station.name.clone(), platform);
                            is_changed = true;
                        }
                    } else {
                        show_text_within(ui, name_rect, &station.name, LIGHT.text);
                    }

                    let distance = format!("{:.1}", station.distance / 1000.0);
                    let position = row.left_center() + vec2(DISTANCE_RIGHT, 0.0);
                    show_text(ui, position, Align2::RIGHT_CENTER, &distance, LIGHT.text);

                    let position = row.left_center() + vec2(STOP_LEFT, 0.0);
                    if is_end {
                        let title = if index == 0 { "Start" } else { "End" };
                        show_text(ui, position, Align2::LEFT_CENTER, title, LIGHT.text);
                        continue;
                    }
                    let box_size = vec2(24.0, STATION_ROW_HEIGHT);
                    let layout = egui::Layout::left_to_right(egui::Align::Center);
                    let box_position = pos2(position.x + 4.0, row.top());
                    let mut box_ui = child_ui(ui, box_position, box_size, layout);
                    if show_checkbox(&mut box_ui, &mut is_stop, "", &LIGHT).changed() {
                        if is_stop {
                            self.skipped_stations.remove(&station.name);
                        } else {
                            self.skipped_stations.insert(station.name.clone());
                        }
                    }
                }
            });
        is_changed
    }

    fn show_footer(
        &self,
        ui: &Ui,
        content: Rect,
        settings: &UserSettings,
        commands: &mut Vec<PlayerCommand>,
    ) {
        let top = footer_button_top(content);
        let options = Rect::from_min_size(
            pos2(content.left() + WINDOW_PADDING, top),
            vec2(79.0, FIELD_HEIGHT),
        );
        if show_button(
            ui,
            options,
            "options",
            "Options",
            ButtonKind::Normal,
            &LIGHT,
        ) {
            commands.push(PlayerCommand::ShowScreen(Screen::Options));
        }
        let start = Rect::from_min_size(
            pos2(content.right() - WINDOW_PADDING - PRIMARY_BUTTON_WIDTH, top),
            vec2(PRIMARY_BUTTON_WIDTH, FIELD_HEIGHT),
        );
        let message_rect = Rect::from_min_max(
            options.right_top() + vec2(16.0, 0.0),
            start.left_bottom() - vec2(16.0, 0.0),
        );
        if let Some(problem) = &self.problem {
            show_text_within(ui, message_rect, problem, LIGHT.danger);
            show_button(ui, start, "start", "Start", ButtonKind::Disabled, &LIGHT);
        } else if show_button(ui, start, "start", "Start", ButtonKind::Primary, &LIGHT)
            && let Some(request) = self.request(settings)
        {
            commands.push(PlayerCommand::StartTrip(request));
        }
    }
}

fn show_explanation(ui: &Ui, field: Rect, text: &str) {
    let position = field.left_bottom() + vec2(0.0, 4.0);
    show_paragraph(ui, position, field.width(), text, LIGHT.muted);
}

fn list_rect(content: Rect, top: f32) -> Rect {
    Rect::from_min_size(content.min + vec2(WINDOW_PADDING, top), LIST_SIZE)
}

fn show_heading(ui: &Ui, list: Rect, title: &str) {
    let position = list.left_top() - vec2(0.0, 16.0);
    show_text_in(
        ui,
        position,
        Align2::LEFT_CENTER,
        title,
        heading_font(),
        LIGHT.text,
    );
}

/// Returns the row just clicked.
fn show_list(
    ui: &mut Ui,
    rect: Rect,
    name: &str,
    headers: [&str; 3],
    rows: &[ListRow],
    selected_index: usize,
) -> Option<usize> {
    show_field_frame(ui, rect, &LIGHT);
    let inside = rect.shrink(1.0);
    let header = Rect::from_min_size(inside.min, vec2(inside.width(), LIST_HEADER_HEIGHT));
    show_columns(ui, header, headers, LIGHT.muted);
    ui.painter().hline(
        header.x_range(),
        header.bottom() - 0.5,
        Stroke::new(1.0, LIGHT.border),
    );

    let rows_rect = Rect::from_min_max(pos2(inside.left(), header.bottom()), inside.max);
    let layout = egui::Layout::top_down(egui::Align::Min);
    let mut rows_ui = child_ui(ui, rows_rect.min, rows_rect.size(), layout);
    rows_ui.spacing_mut().item_spacing = Vec2::ZERO;
    let mut clicked_index = None;
    ScrollArea::vertical()
        .id_salt(name)
        .auto_shrink(false)
        .show(&mut rows_ui, |ui| {
            for (index, row) in rows.iter().enumerate() {
                let size = vec2(ui.available_width(), LIST_ROW_HEIGHT);
                let (row_rect, response) = ui.allocate_exact_size(size, Sense::click());
                let (text_color, note_color) = if index == selected_index {
                    ui.painter()
                        .rect_filled(row_rect, CornerRadius::ZERO, LIGHT.accent);
                    (LIGHT.on_accent, LIGHT.on_accent)
                } else {
                    if response.hovered() {
                        ui.painter()
                            .rect_filled(row_rect, CornerRadius::ZERO, LIGHT.hover);
                    }
                    (LIGHT.text, LIGHT.muted)
                };
                show_focus(ui, row_rect.shrink(3.0), &response, LIGHT.text);
                show_columns(
                    ui,
                    row_rect,
                    [&row.name, &row.length, &row.last_column],
                    text_color,
                );
                let note_left = NAME_LEFT + text_width(ui, &row.name) + TEXT_SIZE;
                show_text(
                    ui,
                    row_rect.left_center() + vec2(note_left, 0.0),
                    Align2::LEFT_CENTER,
                    row.note,
                    note_color,
                );
                if response.clicked() {
                    clicked_index = Some(index);
                }
            }
        });
    clicked_index
}

fn show_columns(ui: &Ui, row: Rect, texts: [&str; 3], color: egui::Color32) {
    for (x, anchor, text) in [
        (NAME_LEFT, Align2::LEFT_CENTER, texts[0]),
        (LENGTH_RIGHT, Align2::RIGHT_CENTER, texts[1]),
        (LAST_COLUMN_LEFT, Align2::LEFT_CENTER, texts[2]),
    ] {
        show_text(ui, row.left_center() + vec2(x, 0.0), anchor, text, color);
    }
}

/// The piece of a line diagram beside a station: a ring for a stop, a bar for a station passed by.
fn show_station_line(ui: &Ui, row: Rect, is_first: bool, is_last: bool, is_stop: bool) {
    let painter = ui.painter();
    let centre = row.left_center() + vec2(STATION_LINE_CENTRE, 0.0);
    let top = if is_first { centre.y } else { row.top() };
    let bottom = if is_last { centre.y } else { row.bottom() };
    painter.vline(centre.x, top..=bottom, Stroke::new(4.0, LIGHT.accent));
    if is_stop {
        painter.circle(centre, 4.5, LIGHT.field, Stroke::new(3.0, LIGHT.accent));
    } else {
        let bar = Rect::from_center_size(centre, vec2(10.0, 4.0));
        painter.rect_filled(bar, CornerRadius::ZERO, LIGHT.accent);
    }
}

fn show_track_choice(ui: &mut Ui, rect: Rect, station: &PlannedStation) -> Option<PlatformId> {
    let title = |track: &str| format!("Track {track}");
    let titles: Vec<String> = station
        .choices
        .iter()
        .map(|(_, track)| title(track))
        .collect();
    let options: Vec<&str> = titles.iter().map(String::as_str).collect();
    let selected = station
        .choices
        .iter()
        .position(|(platform, _)| *platform == station.platform)?;
    let name = format!("track of {}", station.name);
    show_choice(ui, rect, &name, options[selected], &options, |_| true)
        .map(|index| station.choices[index].0)
}

/// Errors start in lower case, to be put after others. Here they stand alone.
fn sentence(error: &str) -> String {
    let mut characters = error.chars();
    let first = characters.next().map(|first| first.to_uppercase());
    let mut sentence: String = first.into_iter().flatten().collect();
    sentence.push_str(characters.as_str());
    sentence.push('.');
    sentence
}
