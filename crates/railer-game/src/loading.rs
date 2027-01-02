//! Loads a trip behind its loading screen. The work is done by `trip_preparation`, and this only sends the
//! results to the graphics card, a little during each frame.

use std::sync::Arc;
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

use anyhow::anyhow;
use glam::DVec3;
use railer_play::cameras::View;
use railer_play::saves::{Header, SavedTrip};
use railer_play::streaming::{Streaming, Viewer};
use railer_play::trip_request::TripRequest;
use railer_renderer::{Renderer, StaticMeshGroup};
use railer_scenery::terrain::Terrain;
use railer_sim::day_traffic::DayTraffic;
use railer_sim::format::services::ServicesFile;
use railer_sim::track::Track;
use railer_sim::trip::Trip;
use railer_sim::world::World;
use railer_train::names::controls;

use crate::game::{CurrentTrip, GameState, LoadedRoute};
use crate::trip_preparation::{
    KnownContent, Preparation, PreparationError, Prepared, PreparedRoute, ResumedContent,
    TripContent,
};

/// Metres between two points of the track kept to place the trackside camera.
const TRACK_POINT_SPACING: f64 = 5.0;
/// Of a frame of the loading screen, for what the preparation gives.
const TIME_PER_FRAME: Duration = Duration::from_millis(6);
/// Of a frame of the trip, for the track that is still far away.
const LATE_TRACK_TIME_PER_FRAME: Duration = Duration::from_millis(1);
const SLOW_STEP: Duration = Duration::from_millis(12);
/// Of the progress of the track: the rest is the ground around the start.
const TRACK_SHARE: f64 = 0.3;

const ROUTE_ERROR: &str = "The route could not be loaded";
const TRAIN_ERROR: &str = "The train could not be loaded";

pub struct Loading {
    pub request: TripRequest,
    /// The saved trip to go on with, instead of a new one.
    resumed: Option<Box<SavedTrip>>,
    /// The station near a saved trip.
    resumed_place: Option<String>,
    /// The world of a company, without a train of its own.
    is_company: bool,
    /// Another world is made when this one cannot be resumed.
    pub is_resumed_company: bool,
    /// Of the new world of a company, for its first contract.
    pub first_services: Option<ServicesFile>,
    /// Set once a saved trip has started.
    pub resumed_view: Option<View>,
    pub route_name: String,
    pub train_name: String,
    /// Such as `Vic-Mireval to Sète`.
    pub trip_name: String,
    /// The sources of the route, as their licences require.
    pub credits: String,
    pub track_step: LoadingStep,
    pub train_step: LoadingStep,
    /// Why the trip cannot start. Loading then stops until the player leaves.
    pub error: Option<LoadingError>,
    start: Instant,
    /// Taken from a frame.
    pub longest_step: Duration,
    preparation: Preparation,
    content: Option<Arc<TripContent>>,
    /// Given to the game with the trip, or when the player leaves while it is complete.
    route: Option<LoadedRoute>,
    track: ArrivingTrack,
    has_signals: bool,
    has_traffic: bool,
    day_traffic: Option<Box<DayTraffic>>,
    /// All those that came with the results.
    are_models_shown: bool,
    /// Whether the cab was read, with or without success.
    has_cab: bool,
    /// To know how far the loading is.
    most_missing_tiles: usize,
    missing_tiles: usize,
}

struct ArrivingTrack {
    /// Missing until they are counted.
    near_count: Option<usize>,
    received_near_count: usize,
    has_platforms: bool,
}

pub struct LoadingStep {
    pub name: &'static str,
    pub unit: &'static str,
    pub loaded_count: usize,
    pub total_count: usize,
    pub state: LoadingStepState,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoadingStepState {
    Waiting,
    Loading,
    Loaded,
    Failed,
}

pub struct LoadingError {
    pub title: &'static str,
    /// From the file to the faulty field.
    pub causes: Vec<String>,
}

impl LoadingStep {
    fn new(name: &'static str, unit: &'static str) -> Self {
        Self {
            name,
            unit,
            loaded_count: 0,
            total_count: 0,
            state: LoadingStepState::Waiting,
        }
    }

    pub fn progress(&self) -> f32 {
        match self.state {
            LoadingStepState::Loaded => 1.0,
            _ if self.total_count == 0 => 0.0,
            _ => self.loaded_count as f32 / self.total_count as f32,
        }
    }
}

impl Loading {
    pub fn new(
        request: TripRequest,
        resumed: Option<(Header, SavedTrip)>,
        state: &mut GameState,
        renderer: &mut Renderer,
    ) -> Self {
        let mut resumed_place = None;
        let mut content = None;
        let resumed = resumed.map(|(header, mut saved)| {
            content = Some(ResumedContent {
                train_name: header.train,
                player: saved.simulation.player,
                fleet: std::mem::take(&mut saved.simulation.fleet),
                day: saved.simulation.day.take(),
                position: saved.position,
            });
            resumed_place = Some(header.place);
            Box::new(saved)
        });
        let route = state
            .loaded_route
            .take()
            .filter(|route| route.folder == request.route);
        let is_route_loaded = route.is_some();
        if !is_route_loaded {
            renderer.clear_all_static_meshes();
            renderer.clear_terrain();
        }
        let company_name = state.company.as_ref().map(|company| company.name.clone());
        let is_company = company_name.is_some();
        let is_resumed_company = is_company && resumed.is_some();
        let known = KnownContent {
            is_company,
            is_route_loaded,
            vehicle_models: state.simulation.model_names(),
            cab: state.cab.as_ref().ok().map(|cab| cab.folder().to_owned()),
            signals: std::mem::take(&mut state.signal_scenery),
        };
        let mut track_step = LoadingStep::new("Track", "segments");
        track_step.state = LoadingStepState::Loading;
        let mut train_step = LoadingStep::new("Train", "models");
        train_step.state = LoadingStepState::Loading;
        Self {
            route_name: request.route.clone(),
            train_name: company_name.unwrap_or_else(|| request.train.clone()),
            is_company,
            is_resumed_company,
            first_services: None,
            trip_name: String::new(),
            credits: String::new(),
            track_step,
            train_step,
            error: None,
            start: Instant::now(),
            longest_step: Duration::ZERO,
            preparation: Preparation::start(request.clone(), content, known, renderer),
            content: None,
            route,
            track: ArrivingTrack {
                near_count: is_route_loaded.then_some(0),
                received_near_count: 0,
                has_platforms: is_route_loaded,
            },
            has_signals: false,
            has_traffic: false,
            day_traffic: None,
            are_models_shown: false,
            has_cab: false,
            most_missing_tiles: 1,
            missing_tiles: 1,
            request,
            resumed,
            resumed_place,
            resumed_view: None,
        }
    }

    pub fn log_times(&self) {
        log::info!(
            "trip ready in {:.2} s, with at most {:.0} ms between two frames",
            self.start.elapsed().as_secs_f64(),
            self.longest_step.as_secs_f64() * 1000.0
        );
    }

    /// When the player leaves before the end: a route that was already loaded stays so.
    pub fn into_complete_route(self) -> Option<LoadedRoute> {
        let is_complete = self.is_track_ready();
        let mut route = self.route.filter(|_| is_complete)?;
        route.late_track.get_or_insert(LateTrack(self.preparation));
        Some(route)
    }

    /// Runs once per frame. Returns true once the train stands at its platform.
    pub fn advance(&mut self, state: &mut GameState, renderer: &mut Renderer) -> bool {
        if self.error.is_some() {
            return false;
        }
        if let Err(PreparationError {
            is_about_train,
            error,
        }) = self.receive(state, renderer)
        {
            let (step, title) = if is_about_train {
                (&mut self.train_step, TRAIN_ERROR)
            } else {
                (&mut self.track_step, ROUTE_ERROR)
            };
            step.state = LoadingStepState::Failed;
            self.error = Some(LoadingError::new(title, &error));
            return false;
        }
        let start = Instant::now();
        let is_ground_ready = self.load_ground(renderer);
        report_slow_step("the ground", start);
        if is_ground_ready && self.track_step.state != LoadingStepState::Loaded {
            log::debug!(
                "ground ready after {:.2} s",
                self.start.elapsed().as_secs_f64()
            );
        }
        let start = Instant::now();
        renderer.flush_uploads();
        report_slow_step("the end of the uploads", start);
        self.show_progress(is_ground_ready);
        let is_ready = is_ground_ready
            && self.train_step.state == LoadingStepState::Loaded
            && self.is_track_ready()
            && self.has_signals
            && self.has_traffic
            && self.are_models_shown;
        if !is_ready {
            return false;
        }
        let start = Instant::now();
        let result = self.start_trip(state);
        report_slow_step("the start of the trip", start);
        match result {
            Ok(()) => true,
            Err(error) => {
                self.error = Some(LoadingError::new("The trip could not start", &error));
                false
            }
        }
    }

    fn is_track_ready(&self) -> bool {
        self.track.has_platforms
            && self
                .track
                .near_count
                .is_some_and(|count| self.track.received_near_count >= count)
    }

    fn receive(
        &mut self,
        state: &mut GameState,
        renderer: &mut Renderer,
    ) -> Result<(), PreparationError> {
        let start = Instant::now();
        while start.elapsed() < TIME_PER_FRAME {
            let mut is_idle = false;
            match self.preparation.next_result() {
                Ok(Prepared::Failed(error)) => return Err(error),
                Ok(result) => {
                    let name = result.name();
                    if !matches!(result, Prepared::TrackPart { .. } | Prepared::Platform(_)) {
                        log::debug!("{name} after {:.2} s", self.start.elapsed().as_secs_f64());
                    }
                    let start = Instant::now();
                    self.receive_result(result, state, renderer);
                    report_slow_step(name, start);
                }
                Err(TryRecvError::Empty) => is_idle = true,
                Err(TryRecvError::Disconnected) => {
                    let is_complete = self.content.is_some()
                        && self.route.is_some()
                        && self.is_track_ready()
                        && self.has_signals
                        && self.has_traffic
                        && self.has_cab;
                    if is_complete {
                        is_idle = true;
                    } else {
                        return Err(PreparationError {
                            is_about_train: false,
                            error: anyhow!("its preparation stopped unexpectedly, see the log"),
                        });
                    }
                }
            }
            // Those of a result are there before it.
            self.are_models_shown = !self.show_next_model(renderer);
            if is_idle && self.are_models_shown {
                break;
            }
        }
        Ok(())
    }

    /// Returns false when there is none.
    fn show_next_model(&self, renderer: &mut Renderer) -> bool {
        let Some(model) = self.preparation.next_model() else {
            return false;
        };
        let start = Instant::now();
        renderer.show_model(model);
        report_slow_step("a model", start);
        true
    }

    fn receive_result(&mut self, result: Prepared, state: &mut GameState, renderer: &mut Renderer) {
        match result {
            Prepared::RouteFiles {
                route,
                trip_name,
                segment_count,
            } => {
                self.credits = route
                    .sources
                    .iter()
                    .map(|source| {
                        format!(
                            "{}: {}, {}.",
                            source.name, source.attribution, source.licence
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                self.route_name = route.name;
                self.trip_name = match &self.resumed_place {
                    Some(place) if !place.is_empty() => format!("Saved trip near {place}"),
                    _ => trip_name,
                };
                self.track_step.total_count = segment_count;
            }
            Prepared::Content(content) => {
                // A company may have no train: its name stays.
                if !content.train_name.is_empty() {
                    self.train_name.clone_from(&content.train_name);
                }
                self.train_step.total_count = content.models.len();
                self.train_step.loaded_count = content
                    .models
                    .iter()
                    .filter(|files| state.simulation.has_model(files))
                    .count();
                self.content = Some(content);
            }
            Prepared::TrackPlan {
                near_count,
                building_count,
            } => {
                self.track.near_count = Some(near_count);
                renderer.reserve_buildings(building_count);
            }
            Prepared::TrackPart {
                part,
                meshes,
                is_near,
            } => {
                renderer.add_track_part(part, meshes);
                self.track.received_near_count += usize::from(is_near);
            }
            Prepared::Platform(mesh) => renderer.add_static_mesh(StaticMeshGroup::Track, mesh),
            Prepared::PlatformsDone => self.track.has_platforms = true,
            Prepared::Route(route) => {
                let PreparedRoute {
                    streaming,
                    furniture,
                    platform_grounds,
                    track_points,
                } = *route;
                self.route = Some(LoadedRoute {
                    folder: self.request.route.clone(),
                    track_points,
                    terrain: Terrain::default(),
                    objects: Vec::new(),
                    furniture,
                    platform_grounds,
                    streaming: Some(streaming),
                    late_track: None,
                });
            }
            Prepared::VehicleModel(index, model) => {
                let files = self.content.as_ref().map(|content| &content.models[index]);
                if let (Some(files), Some(model)) = (files, model) {
                    state.simulation.add_model(files, model);
                }
                self.train_step.loaded_count += 1;
            }
            Prepared::Cab(cab) => {
                if let Some(cab) = cab {
                    state.cab = Ok(*cab);
                }
                self.has_cab = true;
            }
            Prepared::Signals(signals) => {
                state.signal_scenery = *signals;
                self.has_signals = true;
            }
            Prepared::Traffic(day_traffic) => {
                self.day_traffic = day_traffic;
                self.has_traffic = true;
            }
            Prepared::Failed(_) => {}
        }
    }

    /// The ground and the buildings around the place where the trip starts. The others load while the
    /// train runs. Returns true once they are there.
    fn load_ground(&mut self, renderer: &mut Renderer) -> bool {
        let (Some(content), Some(route)) = (&self.content, &mut self.route) else {
            return false;
        };
        let Some(streaming) = &mut route.streaming else {
            return true;
        };
        let places = content.start_places;
        let viewer = Viewer {
            camera: places[0],
            way: None,
        };
        streaming.hurry_for_start(&places);
        streaming.update(&viewer, &mut route.terrain, renderer);
        self.missing_tiles = streaming.hurried_tile_count();
        self.most_missing_tiles = self.most_missing_tiles.max(self.missing_tiles);
        self.missing_tiles == 0
    }

    fn show_progress(&mut self, is_ground_ready: bool) {
        let track = &self.track;
        let track_progress = match track.near_count {
            Some(0) => 1.0,
            Some(count) => track.received_near_count.min(count) as f64 / count as f64,
            None => 0.0,
        };
        let ground_progress = 1.0 - self.missing_tiles as f64 / self.most_missing_tiles as f64;
        let progress = TRACK_SHARE * track_progress + (1.0 - TRACK_SHARE) * ground_progress;
        let is_track_ready = self.is_track_ready();
        let step = &mut self.track_step;
        step.loaded_count = (step.total_count as f64 * progress) as usize;
        if is_ground_ready && is_track_ready {
            step.loaded_count = step.total_count;
            step.state = LoadingStepState::Loaded;
        }
        let step = &mut self.train_step;
        let is_train_read = self.content.is_some() && step.loaded_count >= step.total_count;
        if is_train_read && self.has_cab {
            step.state = LoadingStepState::Loaded;
        }
    }

    fn start_trip(&mut self, state: &mut GameState) -> anyhow::Result<()> {
        let (Some(content), Some(mut route)) = (self.content.take(), self.route.take()) else {
            return Ok(());
        };
        match self.resumed.take() {
            Some(saved) => self.resume_trip(*saved, &content, state)?,
            None if self.is_company => {
                state.start_company_world(&content);
                self.first_services.clone_from(&content.traffic);
                state.look_at_map(content.start_places[0]);
            }
            None => self.start_new_trip(&content, state)?,
        }
        if let Some(streaming) = &mut route.streaming {
            streaming.stop_hurrying();
            route.objects = streaming.place_objects(&route.terrain);
            if cfg!(debug_assertions) {
                report_platform_faults(&route.terrain, streaming, &content.track);
            }
        }
        state
            .simulation
            .passengers
            .change(|people| people.restart(Arc::clone(&route.platform_grounds)));
        state.simulation.restart_yard_staff();
        let roads = route.streaming.as_ref().map(Streaming::road_network);
        let car_parks = route.streaming.as_ref().map(Streaming::car_parks);
        let road_cars = &mut state.simulation.road_cars;
        road_cars.set_network(roads.cloned(), car_parks.cloned());
        state.loaded_route = Some(route);
        state.shop.clone_from(&content.shop);
        state.current_trip = Some(CurrentTrip {
            request: self.request.clone(),
            train_name: self.train_name.clone(),
            route: content.route.clone(),
            fingerprints: content.fingerprints.clone(),
        });
        Ok(())
    }

    fn start_new_trip(
        &mut self,
        content: &TripContent,
        state: &mut GameState,
    ) -> anyhow::Result<()> {
        let train_length = content
            .vehicles
            .iter()
            .map(|vehicle| vehicle.file.shape.length)
            .sum();
        let trip = Trip::find(&content.track, &self.request.calls(), train_length)?;
        // The track that is still far away may be built from the other one.
        let mut world = World::new(content.track.clone());
        world.line_voltage_volts = content.route.line_voltage_volts;
        world.start_seconds = content.start_time;
        state.simulation.world = world;
        state.simulation.start_trip(
            trip,
            &content.vehicles,
            self.request.train_state.start_state(),
            self.request.handling.handling(),
        )?;
        if self.request.safety_systems_isolated
            && let Some(train) = state.simulation.player_train_mut()
        {
            train.move_control(controls::SAFETY_ISOLATION, 1.0)?;
        }
        // Before the traffic, whose dispatcher plans around them.
        if let Some(yard) = &content.yard {
            state
                .simulation
                .place_standing_trains(yard, &content.consists);
        }
        if let Some(day) = self.day_traffic.take() {
            state
                .simulation
                .start_traffic(*day, content.consists.clone());
        }
        // After the traffic, whose times the mission takes.
        state.simulation.start_free_mission(None)?;
        Ok(())
    }

    fn resume_trip(
        &mut self,
        saved: SavedTrip,
        content: &TripContent,
        state: &mut GameState,
    ) -> anyhow::Result<()> {
        state.simulation.resume(
            saved.simulation,
            content.track.clone(),
            self.day_traffic.take().map(|day| *day),
            content.yard.clone(),
            content.traffic.clone(),
            &content.saved_trains,
            content.consists.clone(),
        )?;
        state.scene.weather = saved.weather;
        state.rain = saved.rain;
        if let Some(company) = &state.company {
            if company.save_count != saved.company_save_count {
                log::warn!(
                    "the world and the company were not saved together: the money and the purchases of the company are kept"
                );
            }
            state.restore_purchases(&content.shop);
        }
        if state.simulation.player_train().is_none() {
            state.look_at_map(saved.position - DVec3::new(0.0, 80.0, 80.0));
        }
        self.resumed_view = Some(saved.view);
        Ok(())
    }

    /// Once the trip has started, for `LoadedRoute::late_track`. Nothing when the route was already
    /// loaded: it may still have its own.
    pub fn into_late_track(self) -> LateTrack {
        LateTrack(self.preparation)
    }
}

/// The parts of the track that are far from the start, and the models that were not sent yet.
pub struct LateTrack(Preparation);

impl LateTrack {
    /// Runs once per frame. Returns false once everything is there.
    pub fn receive(&self, renderer: &mut Renderer) -> bool {
        let start = Instant::now();
        while start.elapsed() < LATE_TRACK_TIME_PER_FRAME {
            let result = self.0.next_result();
            // After the result: no model can come once the preparation is over. The first ones are there
            // when the player left before the trip started.
            let model = self.0.next_model().or_else(|| self.0.next_late_model());
            let has_model = model.is_some();
            if let Some(model) = model {
                renderer.show_model(model);
            }
            match result {
                Ok(Prepared::TrackPart { part, meshes, .. }) => {
                    renderer.add_track_part(part, meshes);
                }
                Ok(_) => {}
                Err(_) if has_model => {}
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return false,
            }
        }
        true
    }
}

impl LoadingError {
    pub(crate) fn new(title: &'static str, error: &anyhow::Error) -> Self {
        Self {
            title,
            causes: error.chain().map(ToString::to_string).collect(),
        }
    }
}

/// The window stops answering during a step that lasts. With RUST_LOG=railer_game=debug, the log says
/// which one it was.
pub fn report_slow_step(name: &str, start: Instant) {
    let elapsed = start.elapsed();
    if elapsed > SLOW_STEP {
        log::debug!(
            "slow step: {name}, {:.0} ms",
            elapsed.as_secs_f64() * 1000.0
        );
    }
}

fn report_platform_faults(terrain: &Terrain, streaming: &Streaming, track: &Track) {
    for fault in terrain.platform_faults(streaming.ground_track(), track) {
        log::error!(
            "segment {} at {:.0} m, level {}: the ground is {:.3} m above the ballast foot",
            fault.segment.0,
            fault.distance,
            fault.level,
            fault.rise
        );
    }
}

/// Along every track, a few metres apart.
pub fn track_points(track: &Track) -> Vec<DVec3> {
    track
        .segments()
        .flat_map(|(_, segment)| {
            let interval_count = (segment.length() / TRACK_POINT_SPACING).ceil() as usize;
            (0..=interval_count).map(move |index| {
                let distance = (index as f64 * TRACK_POINT_SPACING).min(segment.length());
                segment.pose_at(distance).position
            })
        })
        .collect()
}
