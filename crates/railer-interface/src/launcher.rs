//! Choice of a line, then of a train and a trip. Mockups: docs/ui-mockups/lines.html and menu.html.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{self, TryRecvError};
use std::thread;

use anyhow::Context;
use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Layout, Rect, ScrollArea, Sense, Stroke,
    StrokeKind, TextEdit, Ui, Vec2, pos2, vec2,
};
use railer_sim::format::services::TrafficLevel;
use railer_sim::format::track::{PlatformId, Side};
use railer_sim::track::Track;
use railer_sim::trip::Trip;

use super::line_map::{LineMap, MapOverlay, MapView, show_line_map};
use railer_game::game::{LauncherPage, PlayerCommand, Screen};
use railer_play::catalogue::{Catalogue, LineTrack, find_trip, load_route_track};
use railer_play::settings::UserSettings;
use railer_play::trip_request::{
    DEFAULT_START_TIME, HandlingChoice, IntermediateCall, Season, TrainState, TripRequest,
    parse_clock_time,
};
use railer_renderer::weather::Weather;
use railer_widgets::style::{STUDIO, heading_font, text_font};
use railer_widgets::widgets::{
    ButtonKind, PRIMARY_BUTTON_WIDTH, allocate_row, child_ui, show_button, show_checkbox,
    show_choice, show_focus, show_text, show_text_in, show_text_within, text_width,
};

const GAP_COLOR: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);
const VIEWPORT_COLOR: Color32 = Color32::from_rgb(0x1d, 0x1d, 0x1d);
const SELECTED_COLOR: Color32 = Color32::from_rgb(0x3a, 0x4a, 0x5c);
const STRIPE_COLOR: Color32 = Color32::from_rgb(0x2f, 0x2f, 0x2f);

const TOP_BAR_HEIGHT: f32 = 32.0;
const BOTTOM_BAR_HEIGHT: f32 = 32.0;
const GAP: f32 = 2.0;
const LEFT_PANEL_WIDTH: f32 = 280.0;
const RIGHT_PANEL_WIDTH: f32 = 300.0;
const HEAD_HEIGHT: f32 = 24.0;
const PADDING: f32 = 8.0;
const FIELD_HEIGHT: f32 = 24.0;
const PROPERTY_STEP: f32 = 27.0;
const PROPERTY_LABEL_WIDTH: f32 = 92.0;

const LINE_ROW_HEIGHT: f32 = 40.0;
const FACT_HEIGHT: f32 = 21.0;
const STATION_LINE_HEIGHT: f32 = 22.0;
const CREDIT_STEP: f32 = 16.0;
const CREDIT_TEXT_SIZE: f32 = 11.0;

const TABLE_PANEL_HEIGHT: f32 = 228.0;
const TABLE_HEADER_HEIGHT: f32 = 22.0;
const TABLE_ROW_HEIGHT: f32 = 25.0;
// Left edge and width of the columns of the table of stations.
const STOP_COLUMN: (f32, f32) = (0.0, 40.0);
const STATION_COLUMN: (f32, f32) = (40.0, 240.0);
const DISTANCE_COLUMN: (f32, f32) = (280.0, 60.0);
const TRACK_COLUMN: (f32, f32) = (340.0, 70.0);
const DOORS_COLUMN: (f32, f32) = (410.0, 70.0);
const PLATFORM_COLUMN: (f32, f32) = (480.0, 80.0);

const CARD_WIDTH: f32 = 210.0;
const CARD_TITLE_HEIGHT: f32 = 26.0;
const CARD_LABEL_WIDTH: f32 = 78.0;
const CARD_ROW_HEIGHT: f32 = 20.0;

pub struct Launcher {
    catalogue: Catalogue,
    /// False while the line is chosen.
    is_planning: bool,
    route_index: usize,
    /// Of the chosen route only. `None` without any route, or until it is read.
    line: Option<Result<LoadedLine, String>>,
    /// The chosen route, while another thread reads it.
    arriving_line: Option<mpsc::Receiver<Result<LoadedLine, String>>>,
    /// Length and number of stations of the lines loaded so far, by route.
    line_facts: BTreeMap<usize, (f64, usize)>,
    view: MapView,
    train_index: usize,
    origin: String,
    destination: String,
    /// Chosen by the player, by station. The shortest way decides for the others.
    chosen_platforms: BTreeMap<String, PlatformId>,
    skipped_stations: BTreeSet<String>,
    selected_station: String,
    start_time: String,
    season: Season,
    weather: Weather,
    /// Found again after each change.
    stations: Vec<PlannedStation>,
    /// Through the chosen platforms, one stop per station. `None` when there is no such way.
    trip: Option<Trip>,
    problem: Option<String>,
}

struct LoadedLine {
    track: Track,
    length: f64,
    stations: Vec<String>,
    map: LineMap,
}

impl LoadedLine {
    /// Any thread can do it.
    fn read(folder: &str) -> Result<Self, String> {
        let LineTrack {
            track,
            length,
            stations,
        } = load_route_track(folder).map_err(|error| format!("{error:#}"))?;
        Ok(Self {
            map: LineMap::new(&track),
            track,
            length,
            stations,
        })
    }
}

struct PlannedStation {
    name: String,
    platform: PlatformId,
    /// Every platform of the station, with the name of its track.
    choices: Vec<(PlatformId, String)>,
}

impl Default for Launcher {
    fn default() -> Self {
        Self::new()
    }
}

impl Launcher {
    /// Reads the routes and the trains. Any thread can do it.
    pub fn new() -> Self {
        let catalogue = Catalogue::load();
        // Something that can be driven at once: the shortest train with an engine.
        let train_index = catalogue
            .trains
            .iter()
            .enumerate()
            .filter_map(|(index, train)| Some((index, train.content.as_ref().ok()?)))
            .filter(|(_, content)| content.is_powered)
            .min_by(|(_, first), (_, second)| {
                (first.is_model_missing, first.length)
                    .partial_cmp(&(second.is_model_missing, second.length))
                    .unwrap_or(Ordering::Equal)
            })
            .map_or(0, |(index, _)| index);
        let mut launcher = Self {
            catalogue,
            is_planning: false,
            route_index: 0,
            line: None,
            arriving_line: None,
            line_facts: BTreeMap::new(),
            view: MapView::default(),
            train_index,
            origin: String::new(),
            destination: String::new(),
            chosen_platforms: BTreeMap::new(),
            skipped_stations: BTreeSet::new(),
            selected_station: String::new(),
            start_time: DEFAULT_START_TIME.to_owned(),
            season: Season::default(),
            weather: Weather::default(),
            stations: Vec::new(),
            trip: None,
            problem: None,
        };
        let first_folder = launcher.folder_of(0).cloned();
        launcher.show_route(first_folder.map(|folder| LoadedLine::read(&folder)));
        launcher
    }

    /// Nothing for a route that cannot be read: its entry says why.
    fn folder_of(&self, route_index: usize) -> Option<&String> {
        let route = self.catalogue.routes.get(route_index)?;
        route.problem.is_none().then_some(&route.folder)
    }

    fn choose_route(&mut self, route_index: usize) {
        self.route_index = route_index;
        self.arriving_line = self.folder_of(route_index).cloned().map(|folder| {
            let (sender, receiver) = mpsc::channel();
            thread::spawn(move || {
                // Another one may have been chosen meanwhile.
                let _ = sender.send(LoadedLine::read(&folder));
            });
            receiver
        });
        self.show_route(None);
    }

    /// Runs once per frame.
    fn receive_line(&mut self) {
        let Some(arriving) = &self.arriving_line else {
            return;
        };
        let line = match arriving.try_recv() {
            Ok(line) => line,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("this line could not be read".to_owned()),
        };
        self.arriving_line = None;
        self.show_route(Some(line));
    }

    fn show_route(&mut self, line: Option<Result<LoadedLine, String>>) {
        let route_index = self.route_index;
        let problem = self
            .catalogue
            .routes
            .get(route_index)
            .and_then(|route| route.problem.clone());
        self.line = problem.map(Err).or(line);
        self.chosen_platforms.clear();
        self.skipped_stations.clear();
        let station_names = self.station_names();
        if let Some(Ok(line)) = &self.line {
            self.line_facts
                .insert(route_index, (line.length, station_names.len()));
        }
        self.origin = station_names.first().cloned().unwrap_or_default();
        self.destination = station_names.last().cloned().unwrap_or_default();
        if self.arriving_line.is_some() {
            self.stations.clear();
            self.trip = None;
            self.problem = None;
        } else {
            self.plan();
        }
        self.view.request_fit();
    }

    fn track(&self) -> Option<&Track> {
        Some(&self.line.as_ref()?.as_ref().ok()?.track)
    }

    /// From one end of the line to the other.
    fn station_names(&self) -> Vec<String> {
        match &self.line {
            Some(Ok(line)) => line.stations.clone(),
            _ => Vec::new(),
        }
    }

    fn plan(&mut self) {
        self.stations.clear();
        self.trip = None;
        self.problem = self
            .find_stations()
            .and_then(|stations| {
                self.stations = stations;
                let chosen = self.chosen_of_stations();
                // A choice that leads nowhere is reported by `check_trip`: the table has to stay,
                // to change it.
                self.trip = self
                    .track()
                    .and_then(|track| find_trip(track, &chosen, 0.0).ok());
                self.check_trip()
            })
            .err()
            .map(|error| sentence(&format!("{error:#}")));
        let is_selected_listed = self
            .stations
            .iter()
            .any(|station| station.name == self.selected_station);
        if !is_selected_listed {
            self.selected_station = self
                .stations
                .first()
                .map(|station| station.name.clone())
                .unwrap_or_default();
        }
    }

    fn chosen_of_stations(&self) -> Vec<PlatformId> {
        self.stations
            .iter()
            .map(|station| station.platform)
            .collect()
    }

    /// Those along the way, with the platforms chosen by the player.
    fn find_stations(&self) -> anyhow::Result<Vec<PlannedStation>> {
        let track = &self
            .line
            .as_ref()
            .context("no route found in content/routes")?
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
            });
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
            // French trains run on the left: among ways of about the same length, the one
            // whose platforms are on the left at both ends.
            .min_by_key(|trip| {
                let right_sides = trip.stops.iter().filter(|stop| stop.side == Side::Right);
                (
                    (trip_length(trip) / 50.0).round() as i64,
                    right_sides.count(),
                )
            })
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
        find_trip(track, &self.chosen_of_stations(), train.length)?;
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
            traffic: settings.traffic,
        })
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        settings: &UserSettings,
        commands: &mut Vec<PlayerCommand>,
    ) {
        self.receive_line();
        let screen = ui.ctx().content_rect();
        ui.painter()
            .rect_filled(screen, CornerRadius::ZERO, GAP_COLOR);
        let top = screen.with_max_y(screen.top() + TOP_BAR_HEIGHT);
        let bottom = screen.with_min_y(screen.bottom() - BOTTOM_BAR_HEIGHT);
        let middle = Rect::from_min_max(
            pos2(screen.left(), top.bottom() + GAP),
            pos2(screen.right(), bottom.top() - GAP),
        );
        self.show_top_bar(ui, top, commands);
        ui.painter()
            .rect_filled(bottom, CornerRadius::ZERO, STUDIO.caption);
        if self.is_planning {
            self.show_planning(ui, middle, settings, commands);
            self.show_start(ui, bottom, settings, commands);
        } else {
            self.show_line_selection(ui, middle);
            self.show_open_line(ui, bottom);
        }
    }

    fn show_top_bar(&mut self, ui: &Ui, rect: Rect, commands: &mut Vec<PlayerCommand>) {
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, STUDIO.caption);
        let button_top = rect.center().y - FIELD_HEIGHT / 2.0;
        let back = Rect::from_min_size(
            pos2(rect.left() + PADDING, button_top),
            vec2(text_width(ui, "Back") + 3.0 * PADDING, FIELD_HEIGHT),
        );
        if show_button(ui, back, "back", "Back", ButtonKind::Normal, &STUDIO) {
            commands.push(PlayerCommand::ShowLauncherPage(LauncherPage::Home));
        }
        let left = pos2(back.right() + PADDING, rect.center().y);
        let title = show_text_in(
            ui,
            left,
            Align2::LEFT_CENTER,
            "Railer",
            heading_font(),
            STUDIO.text,
        );
        if self.is_planning {
            let width = text_width(ui, "Change line") + 2.0 * PADDING;
            let button = Rect::from_min_size(
                pos2(title.right() + PADDING, button_top),
                vec2(width, FIELD_HEIGHT),
            );
            if show_button(
                ui,
                button,
                "change line",
                "Change line",
                ButtonKind::Normal,
                &STUDIO,
            ) {
                self.is_planning = false;
                self.view.request_fit();
            }
            if let Some(route) = self.catalogue.routes.get(self.route_index) {
                let position = pos2(button.right() + PADDING, rect.center().y);
                show_text(ui, position, Align2::LEFT_CENTER, &route.name, STUDIO.text);
            }
        }
        let width = text_width(ui, "Options") + 3.0 * PADDING;
        let options = Rect::from_min_size(
            pos2(rect.right() - PADDING - width, button_top),
            vec2(width, FIELD_HEIGHT),
        );
        if show_button(
            ui,
            options,
            "options",
            "Options",
            ButtonKind::Normal,
            &STUDIO,
        ) {
            commands.push(PlayerCommand::ShowScreen(Screen::Options));
        }
        let width = text_width(ui, "Saved trips") + 3.0 * PADDING;
        let saved_trips = Rect::from_min_size(
            pos2(options.left() - PADDING - width, button_top),
            vec2(width, FIELD_HEIGHT),
        );
        if show_button(
            ui,
            saved_trips,
            "saved trips",
            "Saved trips",
            ButtonKind::Normal,
            &STUDIO,
        ) {
            commands.push(PlayerCommand::ShowScreen(Screen::Saves));
        }
    }

    fn show_open_line(&mut self, ui: &Ui, bar: Rect) {
        let button = primary_button_rect(bar);
        let problem = match &self.line {
            Some(Ok(_)) => None,
            Some(Err(error)) => Some(sentence(error)),
            None if self.arriving_line.is_some() => None,
            None => Some("No route found in content/routes.".to_owned()),
        };
        let kind = if let Some(problem) = problem {
            show_problem(ui, bar, button, &problem);
            ButtonKind::Disabled
        } else if self.arriving_line.is_some() {
            ButtonKind::Disabled
        } else {
            ButtonKind::Primary
        };
        if show_button(ui, button, "open line", "Open line", kind, &STUDIO) {
            self.is_planning = true;
            self.view.request_fit();
        }
    }

    fn show_start(
        &self,
        ui: &Ui,
        bar: Rect,
        settings: &UserSettings,
        commands: &mut Vec<PlayerCommand>,
    ) {
        let button = primary_button_rect(bar);
        if let Some(problem) = &self.problem {
            show_problem(ui, bar, button, problem);
            show_button(ui, button, "start", "Start", ButtonKind::Disabled, &STUDIO);
        } else if show_button(ui, button, "start", "Start", ButtonKind::Primary, &STUDIO)
            && let Some(request) = self.request(settings)
        {
            commands.push(PlayerCommand::StartTrip(request));
        }
    }

    fn show_line_selection(&mut self, ui: &mut Ui, middle: Rect) {
        let lines = middle.with_max_x(middle.left() + LEFT_PANEL_WIDTH);
        let details = middle.with_min_x(middle.right() - RIGHT_PANEL_WIDTH);
        let preview = Rect::from_min_max(
            pos2(lines.right() + GAP, middle.top()),
            pos2(details.left() - GAP, middle.bottom()),
        );
        if let Some(index) = self.show_lines(ui, lines)
            && index != self.route_index
        {
            self.choose_route(index);
        }
        if let Some(Ok(line)) = &self.line {
            let overlay = MapOverlay {
                trip: None,
                used_platforms: &[],
                selected_station: None,
                train_length: 0.0,
                doors: None,
                is_network: false,
                marks: &[],
                highlight: None,
            };
            show_line_map(ui, preview, &line.map, &mut self.view, &overlay);
        } else {
            ui.painter()
                .rect_filled(preview, CornerRadius::ZERO, VIEWPORT_COLOR);
        }
        self.show_credits(ui, preview);
        self.show_line_details(ui, details);
    }

    /// Returns the line just clicked.
    fn show_lines(&self, ui: &mut Ui, rect: Rect) -> Option<usize> {
        let body = show_panel(ui, rect, "Lines");
        let mut lines_ui = list_ui(ui, body);
        let mut clicked_index = None;
        ScrollArea::vertical()
            .id_salt("lines")
            .auto_shrink(false)
            .show(&mut lines_ui, |ui| {
                for (index, route) in self.catalogue.routes.iter().enumerate() {
                    let size = vec2(ui.available_width(), LINE_ROW_HEIGHT);
                    let (row, response) = ui.allocate_exact_size(size, Sense::click());
                    if index == self.route_index {
                        ui.painter()
                            .rect_filled(row, CornerRadius::ZERO, SELECTED_COLOR);
                    } else if response.hovered() {
                        ui.painter()
                            .rect_filled(row, CornerRadius::ZERO, STUDIO.hover);
                    }
                    show_focus(ui, row.shrink(3.0), &response, STUDIO.accent);
                    let text_rect = row.shrink2(vec2(PADDING, 3.0));
                    let name_rect = text_rect.with_max_y(text_rect.center().y);
                    show_text_within(ui, name_rect, &route.name, STUDIO.text);
                    let path = format!("content/routes/{}", route.folder);
                    let facts = self.line_facts.get(&index);
                    let note = facts.map_or_else(
                        || path.clone(),
                        |&(length, station_count)| {
                            format!("{:.1} km, {station_count} stations", length / 1000.0)
                        },
                    );
                    let note_rect = text_rect.with_min_y(text_rect.center().y);
                    show_text_within(ui, note_rect, &note, STUDIO.muted);
                    let response = if facts.is_some() {
                        response.on_hover_text(path)
                    } else {
                        response
                    };
                    if response.clicked() {
                        clicked_index = Some(index);
                    }
                }
            });
        clicked_index
    }

    fn show_line_details(&self, ui: &mut Ui, rect: Rect) {
        let name = self
            .catalogue
            .routes
            .get(self.route_index)
            .map_or("", |route| route.name.as_str());
        let body = show_panel(ui, rect, name);
        let Some(Ok(line)) = &self.line else {
            return;
        };
        let station_names = self.station_names();
        let facts = [
            ("Length", format!("{:.1} km", line.length / 1000.0)),
            ("Stations", station_names.len().to_string()),
        ];
        let mut top = body.top() + PADDING;
        for (label, value) in facts {
            let left = body.left() + PADDING;
            let y = top + FACT_HEIGHT / 2.0;
            show_text(ui, pos2(left, y), Align2::LEFT_CENTER, label, STUDIO.muted);
            show_text_in(
                ui,
                pos2(left + 80.0 + PADDING, y),
                Align2::LEFT_CENTER,
                &value,
                heading_font(),
                STUDIO.text,
            );
            top += FACT_HEIGHT;
        }
        let list_top = show_head(ui, rect, top + PADDING, "Stations");
        let list = body.with_min_y(list_top).shrink2(vec2(PADDING, 4.0));
        let mut stations_ui = list_ui(ui, list);
        ScrollArea::vertical()
            .id_salt("line stations")
            .auto_shrink(false)
            .show(&mut stations_ui, |ui| {
                for station in &station_names {
                    let row = allocate_row(ui, STATION_LINE_HEIGHT);
                    let count = line
                        .track
                        .platforms()
                        .iter()
                        .filter(|platform| platform.station == *station)
                        .count();
                    let tracks = if count == 1 { "track" } else { "tracks" };
                    show_text(
                        ui,
                        row.right_center(),
                        Align2::RIGHT_CENTER,
                        &format!("{count} {tracks}"),
                        STUDIO.text,
                    );
                    let name_rect = row.with_max_x(row.right() - 70.0);
                    show_text_within(ui, name_rect, station, STUDIO.text);
                }
            });
    }

    /// The attributions of the data of the line, at the bottom right of its preview.
    fn show_credits(&self, ui: &Ui, preview: Rect) {
        let Some(route) = self.catalogue.routes.get(self.route_index) else {
            return;
        };
        // Left of the north arrow.
        let mut position = preview.right_bottom() - vec2(56.0, PADDING);
        for attribution in route.attributions.iter().rev() {
            ui.painter_at(preview).text(
                position,
                Align2::RIGHT_BOTTOM,
                attribution,
                FontId::proportional(CREDIT_TEXT_SIZE),
                STUDIO.muted,
            );
            position.y -= CREDIT_STEP;
        }
    }

    fn show_planning(
        &mut self,
        ui: &mut Ui,
        middle: Rect,
        settings: &UserSettings,
        commands: &mut Vec<PlayerCommand>,
    ) {
        let properties = middle.with_max_x(middle.left() + LEFT_PANEL_WIDTH);
        let centre = middle.with_min_x(properties.right() + GAP);
        let table = centre.with_min_y((centre.bottom() - TABLE_PANEL_HEIGHT).max(centre.top()));
        let viewer = centre.with_max_y(table.top() - GAP);
        self.show_properties(ui, properties, settings, commands);
        self.show_viewer(ui, viewer);
        self.show_stations(ui, table);
    }

    fn show_properties(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        settings: &UserSettings,
        commands: &mut Vec<PlayerCommand>,
    ) {
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, STUDIO.window);
        let station_names = self.station_names();
        let names: Vec<&str> = station_names.iter().map(String::as_str).collect();

        let mut top = show_section(ui, rect, rect.top(), "Trip");
        let train_field = show_property(ui, rect, &mut top, "Train");
        let train_titles: Vec<String> = self
            .catalogue
            .trains
            .iter()
            .map(|train| match &train.content {
                Ok(content) if content.is_model_missing => format!("{} (no 3D model)", train.name),
                _ => train.name.clone(),
            })
            .collect();
        let options: Vec<&str> = train_titles.iter().map(String::as_str).collect();
        let selected = options.get(self.train_index).copied().unwrap_or_default();
        let train = show_choice(ui, train_field, "train", selected, &options, |_| true);
        if let Some(Ok(content)) = self
            .catalogue
            .trains
            .get(self.train_index)
            .map(|train| &train.content)
        {
            let speed = content
                .maximum_speed_kilometres_per_hour
                .map_or_else(String::new, |speed| format!(", max. {speed:.0} km/h"));
            let details = format!("{selected}\n{:.0} m{speed}", content.length);
            show_hover_text(ui, train_field, "train details", &details);
        }
        let origin_field = show_property(ui, rect, &mut top, "From");
        let origin = show_choice(ui, origin_field, "origin", &self.origin, &names, |_| true);
        let destination_field = show_property(ui, rect, &mut top, "To");
        let destination = show_choice(
            ui,
            destination_field,
            "destination",
            &self.destination,
            &names,
            |_| true,
        );
        if let Some(index) = train {
            self.train_index = index;
        }
        if let Some(index) = origin {
            self.origin.clone_from(&station_names[index]);
        }
        if let Some(index) = destination {
            self.destination.clone_from(&station_names[index]);
        }
        let is_way_changed = origin.is_some() || destination.is_some();
        let mut is_changed = train.is_some() || is_way_changed;

        let mut changed_settings = settings.clone();
        let mut is_settings_changed = false;
        let mut top = show_section(ui, rect, top + PADDING - 3.0, "Conditions");
        let time_field = show_property(ui, rect, &mut top, "Start time");
        let text_edit = TextEdit::singleline(&mut self.start_time)
            .char_limit(5)
            .margin(egui::Margin::symmetric(8, 2))
            .align(Align2::LEFT_CENTER)
            .min_size(time_field.size());
        is_changed |= ui.place(time_field, text_edit).changed();
        let season_field = show_property(ui, rect, &mut top, "Season");
        let titles = Season::ALL.map(Season::title);
        let selected = self.season.title();
        if let Some(index) = show_choice(ui, season_field, "season", selected, &titles, |_| true) {
            self.season = Season::ALL[index];
        }
        let weather_field = show_property(ui, rect, &mut top, "Weather");
        let titles = Weather::ALL.map(Weather::title);
        let selected = self.weather.title();
        if let Some(index) = show_choice(ui, weather_field, "weather", selected, &titles, |_| true)
        {
            self.weather = Weather::ALL[index];
        }
        let traffic_field = show_property(ui, rect, &mut top, "Traffic");
        let titles = TrafficLevel::ALL.map(TrafficLevel::title);
        let selected = settings.traffic.title();
        if let Some(index) = show_choice(ui, traffic_field, "traffic", selected, &titles, |_| true)
        {
            changed_settings.traffic = TrafficLevel::ALL[index];
            is_settings_changed = true;
        }
        let explanation = settings.traffic.explanation();
        show_hover_text(ui, traffic_field, "traffic details", explanation);

        let mut top = show_section(ui, rect, top + PADDING - 3.0, "Driving");
        let state_field = show_property(ui, rect, &mut top, "Train state");
        let titles = TrainState::ALL.map(TrainState::title);
        let selected = settings.train_state.title();
        if let Some(index) =
            show_choice(ui, state_field, "train state", selected, &titles, |_| true)
        {
            changed_settings.train_state = TrainState::ALL[index];
            is_settings_changed = true;
        }
        let explanation = settings.train_state.explanation();
        show_hover_text(ui, state_field, "train state details", explanation);
        let handling_field = show_property(ui, rect, &mut top, "Handling");
        let titles = HandlingChoice::ALL.map(HandlingChoice::title);
        let selected = settings.handling.title();
        if let Some(index) =
            show_choice(ui, handling_field, "handling", selected, &titles, |_| true)
        {
            changed_settings.handling = HandlingChoice::ALL[index];
            is_settings_changed = true;
        }
        let explanation = settings.handling.explanation();
        show_hover_text(ui, handling_field, "handling details", explanation);
        let safety_field = show_property(ui, rect, &mut top, "Speed control");
        let titles = ["On", "Off"];
        let selected = titles[usize::from(settings.are_safety_systems_isolated)];
        if let Some(index) = show_choice(ui, safety_field, "safety", selected, &titles, |_| true) {
            changed_settings.are_safety_systems_isolated = index == 1;
            is_settings_changed = true;
        }
        let explanation = "Speed control and signal repetition";
        show_hover_text(ui, safety_field, "safety details", explanation);
        if is_settings_changed {
            commands.push(PlayerCommand::ChangeSettings(changed_settings));
        }

        if is_changed {
            self.plan();
        }
        if is_way_changed {
            self.view.request_fit();
        }
    }

    /// Of the chosen train. 0 when it cannot be read.
    fn train_length(&self) -> f64 {
        self.catalogue
            .trains
            .get(self.train_index)
            .and_then(|train| train.content.as_ref().ok())
            .map_or(0.0, |content| content.length)
    }

    fn is_passed_by(&self, station_index: usize) -> bool {
        station_index != 0
            && station_index + 1 != self.stations.len()
            && self
                .skipped_stations
                .contains(&self.stations[station_index].name)
    }

    /// Of the driver. `None` when the station is passed by or there is no way.
    fn door_side(&self, station_index: usize) -> Option<Side> {
        if self.is_passed_by(station_index) {
            return None;
        }
        Some(self.trip.as_ref()?.stops.get(station_index)?.side)
    }

    fn selected_index(&self) -> Option<usize> {
        self.stations
            .iter()
            .position(|station| station.name == self.selected_station)
    }

    fn show_viewer(&mut self, ui: &mut Ui, rect: Rect) {
        let train_length = self.train_length();
        let doors = self
            .selected_index()
            .and_then(|index| self.door_side(index));
        let used_platforms: Vec<PlatformId> = self
            .stations
            .iter()
            .enumerate()
            .filter(|&(index, _)| !self.is_passed_by(index))
            .map(|(_, station)| station.platform)
            .collect();
        let Some(Ok(line)) = &self.line else {
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, VIEWPORT_COLOR);
            return;
        };
        let overlay = MapOverlay {
            trip: self.trip.as_ref(),
            used_platforms: &used_platforms,
            selected_station: Some(&self.selected_station),
            train_length,
            doors,
            is_network: false,
            marks: &[],
            highlight: None,
        };
        let clicked = show_line_map(ui, rect, &line.map, &mut self.view, &overlay);
        self.show_station_card(ui, rect);

        let clicked_station = clicked.and_then(|platform| {
            let name = &self.track()?.platform(platform)?.station;
            self.stations
                .iter()
                .any(|station| station.name == *name)
                .then(|| (name.clone(), platform))
        });
        if let Some((name, platform)) = clicked_station {
            self.selected_station.clone_from(&name);
            self.chosen_platforms.insert(name, platform);
            self.plan();
        }
    }

    fn show_station_card(&self, ui: &Ui, viewer: Rect) {
        let Some(index) = self.selected_index() else {
            return;
        };
        let station = &self.stations[index];
        let Some(platform) = self
            .track()
            .and_then(|track| track.platform(station.platform))
        else {
            return;
        };
        let platform_length = platform.end_distance - platform.start_distance;
        let train_length = self.train_length();
        let excess_length = train_length - platform_length;
        let train_color = if excess_length > 0.0 {
            STUDIO.warning
        } else {
            STUDIO.text
        };
        let doors = if self.is_passed_by(index) {
            "No stop"
        } else {
            self.door_side(index).map_or("–", side_title)
        };
        let train = if train_length > 0.0 {
            format!("{train_length:.0} m")
        } else {
            "–".to_owned()
        };
        let mut rows = vec![
            ("Track", platform.track.clone(), STUDIO.text),
            ("Doors open", doors.to_owned(), STUDIO.text),
            ("Platform", format!("{platform_length:.0} m"), STUDIO.text),
            ("Train", train, train_color),
        ];
        if excess_length > 0.0 {
            let excess = format!("{excess_length:.0} m");
            rows.push(("Too long by", excess, STUDIO.warning));
        }

        let height = CARD_TITLE_HEIGHT + CARD_ROW_HEIGHT * rows.len() as f32 + 12.0;
        let card = Rect::from_min_size(
            pos2(
                viewer.right() - PADDING - CARD_WIDTH,
                viewer.top() + PADDING,
            ),
            vec2(CARD_WIDTH, height),
        );
        // The map under the card does not move with the mouse.
        ui.interact(
            card,
            ui.make_persistent_id("station card"),
            Sense::click_and_drag(),
        );
        ui.painter().rect(
            card,
            CornerRadius::ZERO,
            STUDIO.window,
            Stroke::new(1.0, STUDIO.border),
            StrokeKind::Inside,
        );
        let title = card.shrink(1.0).with_max_y(card.top() + CARD_TITLE_HEIGHT);
        ui.painter()
            .rect_filled(title, CornerRadius::ZERO, STUDIO.caption);
        ui.painter_at(title).text(
            title.left_center() + vec2(PADDING, 0.0),
            Align2::LEFT_CENTER,
            &station.name,
            heading_font(),
            STUDIO.text,
        );
        let mut y = title.bottom() + 6.0 + CARD_ROW_HEIGHT / 2.0;
        for (label, value, color) in rows {
            let left = card.left() + PADDING;
            let label_color = if color == STUDIO.warning {
                color
            } else {
                STUDIO.muted
            };
            show_text(ui, pos2(left, y), Align2::LEFT_CENTER, label, label_color);
            let position = pos2(left + CARD_LABEL_WIDTH + PADDING, y);
            show_text(ui, position, Align2::LEFT_CENTER, &value, color);
            y += CARD_ROW_HEIGHT;
        }
    }

    fn show_stations(&mut self, ui: &mut Ui, rect: Rect) {
        let body = show_panel(ui, rect, "Stations");
        let header = body.with_max_y(body.top() + TABLE_HEADER_HEIGHT);
        for (column, anchor, title) in [
            (STOP_COLUMN, Align2::LEFT_CENTER, "Stop"),
            (STATION_COLUMN, Align2::LEFT_CENTER, "Station"),
            (DISTANCE_COLUMN, Align2::RIGHT_CENTER, "km"),
            (TRACK_COLUMN, Align2::LEFT_CENTER, "Track"),
            (DOORS_COLUMN, Align2::LEFT_CENTER, "Doors"),
            (PLATFORM_COLUMN, Align2::RIGHT_CENTER, "Platform"),
        ] {
            let position = column_position(header, column, anchor);
            show_text(ui, position, anchor, title, STUDIO.muted);
        }
        ui.painter().hline(
            header.x_range(),
            header.bottom() - 0.5,
            Stroke::new(1.0, STUDIO.border),
        );

        let train_length = self.train_length();
        let door_sides: Vec<Option<Side>> = (0..self.stations.len())
            .map(|index| self.door_side(index))
            .collect();
        let mut rows_ui = list_ui(ui, body.with_min_y(header.bottom()));
        let mut is_changed = false;
        ScrollArea::vertical()
            .id_salt("stations")
            .auto_shrink(false)
            .show(&mut rows_ui, |ui| {
                let Some(Ok(line)) = &self.line else {
                    return;
                };
                let last_index = self.stations.len().saturating_sub(1);
                for (index, station) in self.stations.iter().enumerate() {
                    let size = vec2(ui.available_width(), TABLE_ROW_HEIGHT);
                    let (row, response) = ui.allocate_exact_size(size, Sense::click());
                    let fill = if station.name == self.selected_station {
                        Some(SELECTED_COLOR)
                    } else if ui.rect_contains_pointer(row) {
                        Some(STUDIO.hover)
                    } else {
                        (index % 2 == 1).then_some(STRIPE_COLOR)
                    };
                    if let Some(fill) = fill {
                        ui.painter().rect_filled(row, CornerRadius::ZERO, fill);
                    }
                    show_focus(ui, row.shrink(3.0), &response, STUDIO.accent);

                    let cell = |column: (f32, f32)| {
                        Rect::from_min_size(
                            pos2(row.left() + column.0 + PADDING, row.top()),
                            vec2(column.1 - PADDING, row.height()),
                        )
                    };
                    if index != 0 && index != last_index {
                        let mut is_stop = !self.skipped_stations.contains(&station.name);
                        let layout = Layout::left_to_right(Align::Center);
                        let stop_cell = cell(STOP_COLUMN);
                        let mut box_ui = child_ui(ui, stop_cell.min, stop_cell.size(), layout);
                        if show_checkbox(&mut box_ui, &mut is_stop, "", &STUDIO).changed() {
                            if is_stop {
                                self.skipped_stations.remove(&station.name);
                            } else {
                                self.skipped_stations.insert(station.name.clone());
                            }
                        }
                    }
                    show_text_within(ui, cell(STATION_COLUMN), &station.name, STUDIO.text);

                    let distance = self
                        .trip
                        .as_ref()
                        .and_then(|trip| {
                            let origin = trip.stops.first()?.end_distance;
                            Some(trip.stops.get(index)?.end_distance - origin)
                        })
                        .map_or_else(
                            || "–".to_owned(),
                            |distance| format!("{:.1}", distance / 1000.0),
                        );
                    let anchor = Align2::RIGHT_CENTER;
                    let position = column_position(row, DISTANCE_COLUMN, anchor);
                    show_text(ui, position, anchor, &distance, STUDIO.text);

                    let track_cell = cell(TRACK_COLUMN);
                    let choice_rect =
                        Rect::from_center_size(track_cell.center(), vec2(track_cell.width(), 21.0));
                    if let Some(platform) = show_track_choice(ui, choice_rect, station) {
                        self.chosen_platforms.insert(station.name.clone(), platform);
                        self.selected_station.clone_from(&station.name);
                        is_changed = true;
                    }

                    let doors = door_sides[index].map_or("–", side_title);
                    let anchor = Align2::LEFT_CENTER;
                    let position = column_position(row, DOORS_COLUMN, anchor);
                    show_text(ui, position, anchor, doors, STUDIO.text);

                    if let Some(platform) = line.track.platform(station.platform) {
                        let length = platform.end_distance - platform.start_distance;
                        let color = if train_length > length {
                            STUDIO.warning
                        } else {
                            STUDIO.text
                        };
                        let anchor = Align2::RIGHT_CENTER;
                        let position = column_position(row, PLATFORM_COLUMN, anchor);
                        show_text(ui, position, anchor, &format!("{length:.0} m"), color);
                    }

                    if response.clicked() {
                        self.selected_station.clone_from(&station.name);
                        self.view.focus_platform(station.platform);
                    }
                }
            });
        if is_changed {
            self.plan();
        }
    }
}

/// A panel under its title bar. Returns what is left of it.
fn show_panel(ui: &Ui, rect: Rect, title: &str) -> Rect {
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, STUDIO.window);
    let top = show_head(ui, rect, rect.top(), title);
    rect.with_min_y(top)
}

/// A title bar across a panel. Returns its bottom.
fn show_head(ui: &Ui, panel: Rect, top: f32, title: &str) -> f32 {
    let head = Rect::from_min_size(pos2(panel.left(), top), vec2(panel.width(), HEAD_HEIGHT));
    ui.painter()
        .rect_filled(head, CornerRadius::ZERO, STUDIO.caption);
    ui.painter().hline(
        head.x_range(),
        head.bottom() - 0.5,
        Stroke::new(1.0, GAP_COLOR),
    );
    ui.painter_at(head).text(
        head.left_center() + vec2(PADDING, 0.0),
        Align2::LEFT_CENTER,
        title,
        heading_font(),
        STUDIO.text,
    );
    head.bottom()
}

/// Returns where the first property of the section starts.
fn show_section(ui: &Ui, panel: Rect, top: f32, title: &str) -> f32 {
    show_head(ui, panel, top, title) + PADDING
}

/// The label of a property. Returns the rectangle of its field, and moves `top` to the next one.
fn show_property(ui: &Ui, panel: Rect, top: &mut f32, label: &str) -> Rect {
    let label_right = panel.left() + PADDING + PROPERTY_LABEL_WIDTH;
    let field = Rect::from_min_max(
        pos2(label_right + PADDING, *top),
        pos2(panel.right() - PADDING, *top + FIELD_HEIGHT),
    );
    let position = pos2(label_right, field.center().y);
    show_text(ui, position, Align2::RIGHT_CENTER, label, STUDIO.muted);
    *top += PROPERTY_STEP;
    field
}

fn show_hover_text(ui: &Ui, rect: Rect, name: &str, text: &str) {
    ui.interact(rect, ui.make_persistent_id(name), Sense::hover())
        .on_hover_text(text);
}

/// For rows that touch each other.
fn list_ui(ui: &mut Ui, rect: Rect) -> Ui {
    let mut rows_ui = child_ui(ui, rect.min, rect.size(), Layout::top_down(Align::Min));
    rows_ui.set_clip_rect(rect.intersect(ui.clip_rect()));
    rows_ui.spacing_mut().item_spacing = Vec2::ZERO;
    rows_ui
}

/// Where the text of a cell of the table is anchored.
fn column_position(row: Rect, column: (f32, f32), anchor: Align2) -> egui::Pos2 {
    let (left, width) = column;
    let x = if anchor == Align2::RIGHT_CENTER {
        left + width - PADDING
    } else {
        left + PADDING
    };
    pos2(row.left() + x, row.center().y)
}

fn primary_button_rect(bar: Rect) -> Rect {
    Rect::from_min_max(
        pos2(bar.right() - PADDING - PRIMARY_BUTTON_WIDTH, bar.top()),
        pos2(bar.right() - PADDING, bar.bottom()),
    )
}

/// In the status bar, against its button.
fn show_problem(ui: &Ui, bar: Rect, button: Rect, problem: &str) {
    let text_rect = Rect::from_min_max(
        pos2(bar.left() + PADDING, bar.top()),
        pos2(button.left() - 2.0 * PADDING, bar.bottom()),
    );
    let galley = ui
        .painter()
        .layout_no_wrap(problem.to_owned(), text_font(), STUDIO.warning);
    let left = (text_rect.right() - galley.size().x).max(text_rect.left());
    let position = pos2(left, text_rect.center().y - galley.size().y / 2.0);
    ui.painter_at(text_rect)
        .galley(position, galley, STUDIO.warning);
}

fn side_title(side: Side) -> &'static str {
    match side {
        Side::Left => "Left",
        Side::Right => "Right",
    }
}

fn show_track_choice(ui: &mut Ui, rect: Rect, station: &PlannedStation) -> Option<PlatformId> {
    let options: Vec<&str> = station
        .choices
        .iter()
        .map(|(_, track)| track.as_str())
        .collect();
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
