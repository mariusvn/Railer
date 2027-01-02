//! The state of the game, and everything that can be asked of it: by the interface, by a key or by
//! the control API, always through the same functions.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context, ensure};
use glam::{DVec2, DVec3, Vec3};
use railer_sim::contracts::{ContractId, ContractOffer};
use railer_sim::format::route::RouteFile;
use railer_sim::format::shop::ShopItem;
use railer_sim::format::track::TrackFile;
use railer_sim::format::track::{NodeId, PlatformId};
use railer_sim::level_crossing::LevelCrossing;
use railer_sim::mission::{FinishedMission, MissionId, MissionOffer};
use railer_sim::next_trip::PlannedTrip;
use railer_sim::track::Track;
use railer_sim::train::{Train, TrainId};
use serde::{Deserialize, Serialize};

use winit::keyboard::KeyCode;

use crate::area::LoadedArea;
use crate::cab::Cab;
use crate::cars::{CarModels, EditedGround, RouteGround};
use crate::company::Jump;
pub use crate::company::{LauncherPage, OwnedTrain, ShopOffer, Transition};
use crate::debug::DebugCommand;
use crate::driving::{CabFade, LeverMemory, PendingCabChange};
use crate::loading::{LateModels, Loading, LoadingError, report_slow_step};
use crate::on_foot::FootAction;
use crate::people::{ModelState, People};
use crate::photo::{PhotoMode, PhotoValues};
use railer_editor::Editor;
use railer_editor::view::{EditorAction, TOP_FIELD_OF_VIEW};
use railer_play::actions::{Action, FREE_CAMERA_KEY, PHOTO_MODE_KEY};
use railer_play::cameras::{CameraTargets, Cameras, View, windscreen_area};
use railer_play::company::{self, Company, CompanySummary};
use railer_play::fast_run::{FastRun, FastRunRequest};
use railer_play::input::InputState;
use railer_play::passengers::PlatformGround;
use railer_play::platform_furniture::PlatformFurniture;
use railer_play::road_traffic::{CarParks, CarView3d, RoadNetwork};
use railer_play::saves::{
    self, Fingerprints, Header, SaveSummary, SaveWriter, SavedTrip, list_saves,
};
use railer_play::scenery_objects::ObjectShapes;
use railer_play::settings::UserSettings;
use railer_play::signal_scenery::{SignalScenery, SignalledTrack, show_light};
use railer_play::simulation::{PlacedVehicle, Simulation, TrainRequest};
use railer_play::sound_state::{Bell, Listener, RainAround, SOUNDING_TRAIN_DISTANCE, SoundState};
use railer_play::streaming::{Streaming, Viewer, Way};
use railer_play::trip_request::{
    DEFAULT_START_TIME, HandlingChoice, TripRequest, format_clock_time, parse_clock_time,
};
use railer_play::yard_signs::WagonNumbers;
use railer_renderer::level_crossings::{crossing_id, flash_level, place_level_crossings};
use railer_renderer::night::{Darkness, lit_object};
use railer_renderer::photo_file::PhotoWriter;
use railer_renderer::rain::{RailSurface, RainMemory, WetCab};
use railer_renderer::scene::{Camera, DetailFocus, Meadow, ModelInstance, Scene};
use railer_renderer::weather::WeatherConditions;
use railer_renderer::{CpuStep, DepthOfField, MeteringArea, Renderer, direction_to_sun};
use railer_scenery::terrain::Terrain;
use railer_scenery::vegetation::{Air, MovingVehicle};

/// A long pause (window dragged, computer asleep) must not throw the camera or a lever far away.
const MAXIMUM_FRAME_TIME: Duration = Duration::from_millis(100);
/// Height of the sun, as the vertical part of its direction, below which the desk needs lighting.
const DUSK_SUN_HEIGHT: f32 = 0.0;
/// Metres the camera may move in one frame before the trains around it are placed again.
const VIEWER_JUMP_DISTANCE: f64 = 500.0;
/// Metres in front of the camera, where the darkness of the place is looked for.
const DARKNESS_DISTANCES: [f64; 3] = [0.0, 12.0, 24.0];
/// Wide open: with a usual lens, nothing else would show at the size of a train.
const EXTERNAL_VIEW_APERTURE: f32 = 1.4;
const FAST_RUN_SPEEDS: std::ops::RangeInclusive<f64> = 1.0..=1000.0;
/// Metres above the track, about where the eyes of the driver are.
const FOCUS_HEIGHT: f64 = 2.5;
/// Metres of track ahead that give the bend of the detail focus, and the least that tells one.
const FOCUS_BEND_LENGTH: f64 = 300.0;
const SHORTEST_BEND_LENGTH: f64 = 50.0;
/// To come or go when the view does not jump.
const FOCUS_FADE_SECONDS: f32 = 1.0;
/// Of standing at a stop before the trip is saved by itself.
const AUTOMATIC_SAVE_SECONDS: f64 = 2.0;
/// Between the end of a mission and its report, so that the doors are seen opening.
const REPORT_DELAY_SECONDS: f64 = 3.0;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Screen {
    Launcher,
    Loading,
    Driving,
    PauseMenu,
    /// Why the safety systems stopped the train.
    SafetyStop,
    /// How the last mission went.
    Report,
    Photo,
    Options,
    Editor,
    Saves,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OptionsPage {
    #[default]
    Graphics,
    Sound,
    Controls,
}

/// What the player asks for with the mouse.
pub enum PlayerCommand {
    Press(Action),
    Hold(Action, bool),
    /// A control of one vehicle of the player's train, as the systems panel moves it.
    MoveControl {
        vehicle: usize,
        control: usize,
        position: f64,
    },
    ShowScreen(Screen),
    ShowOptionsPage(OptionsPage),
    CloseOptions,
    CloseSaves,
    ChangeSettings(UserSettings),
    StartTrip(TripRequest),
    RestartTrip,
    StartNextTrip(Box<PlannedTrip>),
    CancelTrip,
    TakeMission(MissionOffer),
    GiveUpMission(MissionId),
    /// A click on a switch of the map.
    ThrowSwitch(NodeId),
    TakeContract(ContractOffer),
    HandInContract(ContractId),
    GiveUpContract(ContractId),
    CloseReport,
    /// Closes the reports and opens the map on the contracts.
    NextMission,
    /// Cuts the player's train after this vehicle, counted from the front.
    Uncouple(usize),
    SaveTrip,
    ResumeTrip(PathBuf),
    DeleteSave(PathBuf),
    ChangePhoto(PhotoValues),
    ResetPhoto,
    SavePhoto,
    HidePhotoInterface,
    Editor(EditorAction),
    ShowLauncherPage(LauncherPage),
    NewCompany {
        name: String,
        handling: HandlingChoice,
    },
    ContinueCompany(PathBuf),
    DeleteCompany(PathBuf),
    /// The id of an item of the shop.
    Buy(String),
    BoardTrain(TrainId),
    LeaveCab,
    EnterCab,
    CoupleByHand,
    UncoupleByHand,
    Unstuck,
    Debug(DebugCommand),
}

pub struct CurrentTrip {
    pub request: TripRequest,
    pub train_name: String,
    pub route: RouteFile,
    /// Of the files the trip was loaded from, for its saves.
    pub fingerprints: Fingerprints,
}

/// The route whose track is on the graphics card.
pub struct LoadedRoute {
    pub folder: String,
    /// Along every track, a few metres apart.
    pub track_points: Vec<DVec3>,
    pub terrain: Terrain,
    pub objects: Vec<ModelInstance>,
    /// The models read for the objects and the furniture.
    pub shapes: ObjectShapes,
    pub furniture: PlatformFurniture,
    /// Where passengers stand and walk.
    pub platform_grounds: Arc<[PlatformGround]>,
    /// Those that are drawn.
    pub(crate) platforms: BTreeSet<PlatformId>,
    /// Missing during a test drive: the editor then shows the surroundings, and has their grass.
    pub streaming: Option<Streaming>,
    /// Arrives during the first seconds of the trip.
    pub late_models: Option<LateModels>,
}

/// Those opened with F1, F2, F3 and F5.
#[derive(Clone, Copy, Serialize)]
pub struct Panels {
    pub driving_display: bool,
    /// Apart from the other views: there it would hide the real desk.
    pub driving_display_in_cab: bool,
    pub train_forces: bool,
    pub rendering_time: bool,
    pub train_systems: bool,
    /// Opened with G.
    pub shunting: bool,
    /// Opened with M.
    pub traffic_map: bool,
}

/// The roads of the route in the editor, for a test drive.
pub(crate) enum TestRoads {
    /// No test drive, or already on the roads.
    None,
    Wanted,
    Coming(Receiver<(RoadNetwork, CarParks)>),
}

/// Everything the control API and the interface can read or change.
pub struct GameState {
    pub screen: Screen,
    /// Where the options and the saves go back to.
    screen_behind_menu: Screen,
    pub options_page: OptionsPage,
    pub panels: Panels,
    pub settings: UserSettings,
    pub input: InputState,
    pub levers: LeverMemory,
    /// While the screen goes to black and back.
    pub(crate) cab_fade: Option<CabFade>,
    /// While the screen stays black, for a move to another place.
    pub(crate) jump: Option<Jump>,
    /// Missing in free driving.
    pub company: Option<Company>,
    pub(crate) company_file: Option<PathBuf>,
    /// The most recent first. Read when the launcher shows.
    pub companies: Vec<CompanySummary>,
    pub launcher_page: LauncherPage,
    /// What the company can buy.
    pub(crate) shop: Vec<ShopItem>,
    /// In `contracts.done`: the one whose report shows.
    pub shown_contract: Option<usize>,
    pub simulation: Simulation,
    pub loaded_route: Option<LoadedRoute>,
    /// Of a company on a route that is cut: only a part of it is loaded.
    pub(crate) area: Option<LoadedArea>,
    pub loading: Option<Loading>,
    /// Missing on the launcher, and for a train placed through the control API.
    pub current_trip: Option<CurrentTrip>,
    pub editor: Option<Editor>,
    /// Read when their screen opens and after a deletion.
    pub saves: Vec<SaveSummary>,
    /// When the player last saved.
    pub saved_at: Option<Instant>,
    pub(crate) save_writer: SaveWriter,
    /// The trip and the stop of the last automatic save: one per stop.
    last_automatic_save: Option<(u32, PlatformId)>,
    /// Simulated seconds at which the train came to stand at a stop.
    standing_at_stop_since: Option<f64>,
    pub cameras: Cameras,
    /// Only on its screen. Another screen gives the trip its view back, see `update_view`.
    pub photo: Option<PhotoMode>,
    pub photo_writer: PhotoWriter,
    pub signal_scenery: SignalScenery,
    wagon_numbers: WagonNumbers,
    pub(crate) test_roads: TestRoads,
    pub people: People,
    pub car_models: CarModels,
    /// The trip whose track has its level crossings.
    crossings_trip: Option<u32>,
    /// Kept when it is over, for its results.
    pub fast_run: Option<FastRun>,
    /// Around which everything was loaded.
    streamed_cut_count: u32,
    /// Of the leading vehicle, or why there is none to show.
    pub cab: Result<Cab, String>,
    pub scene: Scene,
    pub(crate) rain: RainMemory,
    pub sound: SoundState,
    pub frame_time: Duration,
    pub quit_requested: bool,
}

impl GameState {
    pub fn new(settings: UserSettings, input: InputState) -> anyhow::Result<Self> {
        let no_track = Track::new(&TrackFile::empty())?;
        let mut state = Self {
            screen: Screen::Launcher,
            screen_behind_menu: Screen::Launcher,
            options_page: OptionsPage::default(),
            panels: Panels {
                driving_display: true,
                driving_display_in_cab: false,
                train_forces: false,
                rendering_time: false,
                train_systems: false,
                shunting: false,
                traffic_map: false,
            },
            settings,
            input,
            levers: LeverMemory::default(),
            cab_fade: None,
            jump: None,
            company: None,
            company_file: None,
            companies: Vec::new(),
            launcher_page: LauncherPage::Home,
            shop: Vec::new(),
            shown_contract: None,
            simulation: Simulation::new(no_track),
            loaded_route: None,
            area: None,
            loading: None,
            current_trip: None,
            editor: None,
            saves: Vec::new(),
            saved_at: None,
            save_writer: SaveWriter::default(),
            last_automatic_save: None,
            standing_at_stop_since: None,
            cameras: Cameras::default(),
            photo: None,
            photo_writer: PhotoWriter::new(),
            signal_scenery: SignalScenery::default(),
            wagon_numbers: WagonNumbers::default(),
            test_roads: TestRoads::None,
            people: People::default(),
            car_models: CarModels::default(),
            crossings_trip: None,
            fast_run: None,
            streamed_cut_count: 0,
            cab: Err("no train is placed yet".to_owned()),
            scene: Scene {
                camera: Camera {
                    position: DVec3::new(0.0, 2.0, 0.0),
                    yaw: 0.0,
                    pitch: 0.0,
                    vertical_field_of_view: 60_f32.to_radians(),
                },
                camera_cut_count: 0,
                direction_to_sun: Vec3::new(0.5, 0.7, 0.4).normalize(),
                weather: WeatherConditions::default(),
                meadow: Meadow::default(),
                camera_velocity: DVec3::ZERO,
                wet_cab: None,
                instances: Vec::new(),
                people: Vec::new(),
                lamps: Vec::new(),
                signal_lights: Vec::new(),
                night_share: 0.0,
                detail_focus: DetailFocus::default(),
                has_haze: true,
                place_darkness: 0.0,
                metering_area: MeteringArea::default(),
                exposure_compensation: 0.0,
                depth_of_field: None,
            },
            rain: RainMemory::default(),
            sound: SoundState::default(),
            frame_time: Duration::ZERO,
            quit_requested: false,
        };
        state.read_companies();
        Ok(state)
    }

    pub fn set_weather(&mut self, weather: WeatherConditions) {
        if weather.wetness != self.scene.weather.wetness {
            self.simulation.rails = RailSurface::new(&weather);
        }
        self.simulation.rails.change_rain(weather.rain);
        self.scene.weather = weather;
    }

    pub fn is_paused(&self) -> bool {
        self.simulation.is_paused || self.screen != Screen::Driving || self.jump.is_some()
    }

    /// What is shown now does not change any more by itself, whatever the screen.
    pub fn is_everything_loaded(&self) -> bool {
        if self.screen == Screen::Loading || self.jump.is_some() {
            return false;
        }
        if self.people.state() == ModelState::Loading
            || self.car_models.state() == ModelState::Loading
        {
            return false;
        }
        if let Some(editor) = &self.editor {
            return !editor.is_loading_terrain() && !editor.is_busy();
        }
        let streaming = self
            .loaded_route
            .as_ref()
            .and_then(|route| route.streaming.as_ref());
        streaming.is_none_or(|streaming| streaming.is_settled(self.scene.camera.position))
    }

    /// Runs once per frame.
    pub fn update(&mut self, frame_time: Duration, renderer: &mut Renderer) {
        self.frame_time = frame_time;
        let elapsed = frame_time.min(MAXIMUM_FRAME_TIME);
        self.input.read_gamepads(elapsed);
        for action in self.input.triggered_actions(&self.settings) {
            // Behind a menu, the keys of the train do nothing.
            let is_driving = self.screen == Screen::Driving && self.cab_fade.is_none();
            if (is_driving && self.jump.is_none() || action == Action::PauseMenu)
                && let Err(error) = self.press(action)
            {
                log::info!("{error:#}");
            }
        }
        if self.screen == Screen::Driving
            && self.input.is_key_just_pressed(KeyCode::F9)
            && self.editor.as_ref().is_some_and(Editor::is_testing)
        {
            self.act_in_editor(EditorAction::StopTest, renderer);
        }
        if self.screen == Screen::Driving && self.input.is_key_just_pressed(FREE_CAMERA_KEY) {
            self.cameras.select(View::Free);
        }
        if self.screen == Screen::Driving
            && self.input.is_key_just_pressed(PHOTO_MODE_KEY)
            && let Err(error) = self.show_screen(Screen::Photo)
        {
            log::info!("{error:#}");
        }

        if self.screen == Screen::Loading {
            self.advance_loading(renderer);
        }
        self.advance_cab_fade(elapsed, renderer);
        self.advance_jump(renderer);
        if self.screen == Screen::Driving && self.jump.is_none() {
            let is_away = self.cab_fade.is_some() || self.is_on_foot();
            self.move_held_controls(elapsed, is_away);
            self.use_cab_pointer(renderer.window_size());
        }
        self.simulation.world.traffic.viewer = Some(self.scene.camera.position);
        if !self.is_paused() {
            self.simulation.advance(frame_time);
        } else {
            self.simulation.interrupt_fast_forward("Game paused");
        }
        if self.simulation.take_cab_change() {
            self.follow_mission_cab_change(renderer);
        }
        self.save_at_stops();
        if self.screen == Screen::Driving && self.jump.is_none() {
            self.follow_driving_screen();
        }
        renderer.cpu_timings.record(CpuStep::Simulation);
        self.follow_area(renderer);
        self.update_editor(renderer);
        self.place_signals(renderer);
        self.place_level_crossings();
        self.advance_fast_run(frame_time, renderer);
        if self.has_train_or_world() {
            self.people.load(renderer, &mut self.simulation);
            self.car_models
                .load(renderer, &mut self.simulation.road_cars);
            self.simulation.road_cars.most_cars = renderer.quality().level().people.most_cars;
            self.simulation.settle_surroundings();
        }
        let placed_vehicles = self.update_view(elapsed);
        self.wagon_numbers.load_missing(renderer);
        renderer.choose_profile(
            self.screen != Screen::Editor && self.is_cab_shown(),
            self.scene.direction_to_sun.y < DUSK_SUN_HEIGHT,
            self.scene.weather.rain > 0.0,
        );
        renderer.cpu_timings.record(CpuStep::ViewUpdate);
        self.update_streaming(renderer);
        self.update_photo(renderer);
        renderer.cpu_timings.record(CpuStep::Streaming);
        self.update_sound(&placed_vehicles);
        self.input.end_frame();
    }

    fn follow_driving_screen(&mut self) {
        if self.simulation.safety_watch.take_finished_stop() {
            self.screen = Screen::SafetyStop;
        }
        if self.simulation.is_report_due(REPORT_DELAY_SECONDS) {
            self.screen = Screen::Report;
        }
        if self.screen != Screen::Driving {
            return;
        }
        if self.cab_fade.is_none() && self.simulation.has_finished_lent_train() {
            self.cab_fade = Some(CabFade {
                elapsed: Duration::ZERO,
                pending: Some(PendingCabChange::LeaveLentTrain),
            });
        }
        if self.current_trip.is_some() && self.simulation.player_train().is_none() {
            self.panels.traffic_map = true;
        }
    }

    /// Everything drawn follows the simulation. Also run by the control API, so that a screenshot
    /// shows the result of a command without waiting for a new frame.
    pub fn update_view(&mut self, elapsed: Duration) -> Vec<PlacedVehicle> {
        if self.screen != Screen::Photo && self.restore_after_photo() {
            self.cameras.restart_image();
        }
        // The camera of the previous frame: that of this one follows the placed vehicles.
        let viewer = self.scene.camera.position;
        let mut placed_vehicles = self.simulation.place_vehicles(viewer);
        let targets = CameraTargets {
            simulation: &self.simulation,
            placed_vehicles: &placed_vehicles,
            eye_point: self
                .cab
                .as_ref()
                .ok()
                .zip(self.simulation.player_train())
                .map(|(cab, train)| cab.driver_eye_point(train.leading_end())),
            is_wheel_on_lever: self.cab.as_ref().is_ok_and(Cab::takes_wheel),
            track_points: self
                .loaded_route
                .as_ref()
                .map_or(&[], |route| route.track_points.as_slice()),
            terrain: self.loaded_route.as_ref().map(|route| &route.terrain),
            streaming: self
                .loaded_route
                .as_ref()
                .and_then(|route| route.streaming.as_ref()),
            objects: self
                .loaded_route
                .as_ref()
                .map_or(&[], |route| route.objects.as_slice()),
            furniture: self.loaded_route.as_ref().map(|route| &route.furniture),
        };
        let camera = &mut self.scene.camera;
        let is_cut = if let Some(photo) = &mut self.photo {
            photo.move_camera(camera, &self.input, elapsed);
            false
        } else {
            self.screen != Screen::Editor
                && self.cameras.update(camera, &self.input, &targets, elapsed)
        };
        if is_cut {
            self.scene.camera_cut_count = self.scene.camera_cut_count.wrapping_add(1);
        }
        if let (Some(run), Some(trip)) = (&self.fast_run, self.simulation.trip())
            && !run.is_over
        {
            let track = &self.simulation.world.track;
            run.place_camera(&mut self.scene.camera, &trip.path, track);
        }
        if self.scene.camera.position.distance(viewer) > VIEWER_JUMP_DISTANCE {
            placed_vehicles = self.simulation.place_vehicles(self.scene.camera.position);
        }
        self.choose_lens();
        self.follow_detail_focus(is_cut, elapsed);
        self.update_rain(&placed_vehicles);
        if let Some(trip) = &self.current_trip {
            let local_time = match &self.photo {
                Some(photo) => photo.values.time,
                None => self.trip_seconds(),
            };
            self.scene.direction_to_sun = direction_to_sun(
                trip.route.projection.central_latitude_degrees,
                trip.route.projection.central_longitude_degrees,
                &trip.request.season.universal_time(local_time, &trip.route),
            );
        }
        self.scene.meadow = match &self.current_trip {
            Some(trip) => trip.request.season.meadow(),
            None => Meadow::default(),
        };
        if let Some(LoadedRoute {
            terrain,
            objects,
            streaming: Some(streaming),
            ..
        }) = &self.loaded_route
        {
            let ground = RouteGround {
                streaming,
                terrain,
                objects,
            };
            let camera = self.scene.camera.position;
            self.simulation.road_cars.find_heights(camera, &ground);
        } else if let Some(editor) = &self.editor
            && let Some((terrain, _)) = editor.grass()
        {
            let ground = EditedGround { editor, terrain };
            let camera = self.scene.camera.position;
            self.simulation.road_cars.find_heights(camera, &ground);
        }
        let is_cab_view = self.is_cab_shown();
        let darkness = Darkness::under(self.scene.direction_to_sun);
        self.scene.night_share = darkness.lamps;
        let camera_position = self.scene.camera.position;
        let rain = self.scene.weather.rain;
        let Scene {
            instances,
            people,
            lamps,
            signal_lights,
            ..
        } = &mut self.scene;
        people.clear();
        let seconds = self.simulation.displayed_seconds();
        self.people.add_line_up(seconds, people);
        instances.clear();
        lamps.clear();
        signal_lights.clear();
        let streaming = self
            .loaded_route
            .as_ref()
            .and_then(|route| route.streaming.as_ref());
        self.simulation.add_instances(
            &placed_vehicles,
            is_cab_view,
            darkness,
            |place| streaming.map_or(1.0, |streaming| streaming.sky_openness(place)),
            instances,
            lamps,
        );
        self.simulation.add_people(
            &placed_vehicles,
            darkness,
            rain,
            |place| streaming.map_or(1.0, |streaming| streaming.sky_openness(place)),
            people,
        );
        self.wagon_numbers.add_instances(
            &placed_vehicles,
            &self.simulation,
            camera_position,
            instances,
        );
        let crossings = &self.simulation.world.level_crossings;
        let step_progress = self.simulation.step_progress();
        let crossing_light = flash_level(self.simulation.displayed_seconds());
        let mut show_object = |object: &ModelInstance| {
            let Some(rig) = &object.light.level_crossing else {
                instances.push(lit_object(object, darkness, lamps));
                return;
            };
            // Without a train, as in the editor, it stays open.
            let crossing = crossings
                .iter()
                .find(|crossing| crossing.id == crossing_id(object));
            let lowered_share =
                crossing.map_or(0.0, |crossing| crossing.lowered_share(step_progress));
            instances.extend(rig.instances(object, lowered_share));
            if crossing.is_some_and(LevelCrossing::are_lights_on) {
                for light in rig.lights(object, crossing_light) {
                    show_light(&light, camera_position, darkness, signal_lights, lamps);
                }
            }
        };
        if let Some(route) = &self.loaded_route {
            let objects = route.objects.iter().chain(&route.furniture.instances);
            objects.for_each(&mut show_object);
        }
        if let Some(editor) = &self.editor {
            editor
                .object_instances()
                .for_each(|object| show_object(&object));
        }
        if self.loaded_route.is_some() || self.editor.is_some() {
            self.signal_scenery.update_lamps(
                &self.simulation.world.signalling,
                self.simulation.displayed_seconds(),
                elapsed,
            );
            self.signal_scenery.add_to_scene(
                camera_position,
                darkness,
                instances,
                signal_lights,
                lamps,
            );
        }
        // After the signals, whose lights matter more.
        self.simulation.road_cars.add_to_scene(&mut CarView3d {
            camera: camera_position,
            night_share: darkness.lamps,
            progress: step_progress,
            seconds: self.simulation.displayed_seconds(),
            instances,
            lamps,
            signal_lights,
        });
        self.scene.place_darkness = self.place_darkness();
        self.scene.metering_area = MeteringArea::default();
        if is_cab_view {
            self.show_cab(&placed_vehicles, elapsed);
        }
        if self.photo.is_some() {
            // The pointer may have been on a part of the cab.
            for instance in &mut self.scene.instances {
                instance.light.is_highlighted = false;
            }
        }
        placed_vehicles
    }

    /// Again after each change of the track.
    pub(crate) fn place_signals(&mut self, renderer: &mut Renderer) {
        let signalled = if let Some(editor) = &self.editor {
            SignalledTrack::Edited(&editor.content().track)
        } else if self.loaded_route.is_some() && self.has_train_or_world() {
            SignalledTrack::Trip(self.simulation.trip_count, &self.simulation.world.track)
        } else {
            return;
        };
        self.signal_scenery.follow(&signalled, renderer);
    }

    /// A company may be on its map, without any train.
    fn has_train_or_world(&self) -> bool {
        self.simulation.player_train().is_some() || self.current_trip.is_some()
    }

    /// Those of the scenery, once for each trip.
    fn place_level_crossings(&mut self) {
        let has_train_or_world = self.has_train_or_world();
        let simulation = &mut self.simulation;
        if !has_train_or_world || self.crossings_trip == Some(simulation.trip_count) {
            return;
        }
        let objects: Vec<ModelInstance> = match (&self.editor, &self.loaded_route) {
            (Some(editor), _) => editor.object_instances().collect(),
            (None, Some(route)) => route.objects.clone(),
            (None, None) => return,
        };
        self.crossings_trip = Some(simulation.trip_count);
        let world = &mut simulation.world;
        world.level_crossings = place_level_crossings(&objects, &world.track);
    }

    /// Also ahead, so that the exposure changes before the end of a tunnel and not after.
    fn place_darkness(&self) -> f64 {
        let streaming = self
            .loaded_route
            .as_ref()
            .and_then(|route| route.streaming.as_ref());
        let Some(streaming) = streaming else {
            return 0.0;
        };
        let camera = &self.scene.camera;
        let forward = camera.forward().as_dvec3();
        let ahead = DVec3::new(forward.x, 0.0, forward.z).normalize_or_zero();
        let sum: f64 = DARKNESS_DISTANCES
            .iter()
            .map(|metres| streaming.darkness(camera.position + ahead * *metres))
            .sum();
        sum / DARKNESS_DISTANCES.len() as f64
    }

    /// Photo mode starts with the picture of the view it was opened from.
    fn is_cab_shown(&self) -> bool {
        self.cameras.view() == View::Cab
            && self
                .photo
                .as_ref()
                .is_none_or(|photo| photo.is_near_the_first_view(&self.scene.camera))
    }

    fn choose_lens(&mut self) {
        let watched_distance = self
            .cameras
            .watched_distance()
            .filter(|_| self.settings.external_depth_of_field && self.screen != Screen::Editor);
        (self.scene.exposure_compensation, self.scene.depth_of_field) = match &self.photo {
            Some(photo) => (photo.values.exposure as f32, photo.lens()),
            None => (
                0.0,
                watched_distance.map(|distance| DepthOfField {
                    focus_distance: distance as f32,
                    aperture: EXTERNAL_VIEW_APERTURE,
                }),
            ),
        };
    }

    /// Only for the views from the front of the train.
    fn follow_detail_focus(&mut self, is_cut: bool, elapsed: Duration) {
        let is_running = self.fast_run.as_ref().is_some_and(|run| !run.is_over);
        let is_front_view = self.screen != Screen::Editor && (is_running || self.is_cab_shown());
        let progress = self.simulation.step_progress();
        let wanted = way_ahead(&self.simulation, self.fast_run.as_ref())
            .filter(|_| is_front_view)
            .map(|way| {
                // Between two steps of the simulation, like the camera.
                let train = self.simulation.player_train().filter(|_| !is_running);
                let distance = train.map_or(way.distance, |train| {
                    let previous = train.previous_front_distance();
                    previous + (train.front_distance() - previous) * progress
                });
                focus_ahead(&way, distance)
            });
        let focus = &mut self.scene.detail_focus;
        let previous_strength = focus.strength;
        let wanted_strength = if wanted.is_some() { 1.0 } else { 0.0 };
        if let Some(wanted) = wanted {
            *focus = wanted;
        }
        focus.strength = if is_cut || self.screen == Screen::Editor {
            wanted_strength
        } else {
            let step = elapsed.as_secs_f32() / FOCUS_FADE_SECONDS;
            previous_strength + (wanted_strength - previous_strength).clamp(-step, step)
        };
    }

    fn update_rain(&mut self, placed_vehicles: &[PlacedVehicle]) {
        let train_speed = self.simulation.player_train().map_or(0.0, Train::speed);
        self.rain.follow(
            &mut self.scene.weather,
            self.simulation.displayed_seconds(),
            train_speed,
        );
        self.scene.wet_cab = None;
        let cab_body = self.simulation.active_cab_body(placed_vehicles);
        self.scene.camera_velocity = match (&self.fast_run, cab_body) {
            (Some(run), _) if !run.is_over => self.scene.camera.forward().as_dvec3() * run.speed,
            (_, Some(body)) if matches!(self.cameras.view(), View::Cab | View::External) => {
                body.forward() * train_speed
            }
            _ => DVec3::ZERO,
        };
    }

    /// Before each image, once the camera and the trains are in place.
    pub fn prepare_image(&mut self, renderer: &mut Renderer) {
        self.scene.has_haze = self.screen != Screen::Editor
            || self.scene.camera.vertical_field_of_view > TOP_FIELD_OF_VIEW;
        renderer.move_switch_blades(|node| self.simulation.switch_position(node));
        self.update_vegetation(renderer);
    }

    fn update_vegetation(&self, renderer: &mut Renderer) {
        let editor = self.editor.as_ref();
        let grown = match &self.loaded_route {
            Some(LoadedRoute {
                terrain,
                streaming: Some(streaming),
                ..
            }) => Some((terrain, streaming.grass_field())),
            _ => editor.and_then(Editor::grass),
        };
        let seconds = match editor {
            Some(editor) if self.screen == Screen::Editor => editor.seconds_open(),
            _ => self.simulation.displayed_seconds(),
        };
        let still_air = Air {
            seconds,
            wind: self.scene.weather.wind,
            vehicles: Vec::new(),
        };
        let Some((terrain, field)) = grown else {
            renderer.set_air(still_air);
            return;
        };
        let vehicles = self
            .simulation
            .place_vehicles(self.scene.camera.position)
            .iter()
            .filter_map(|placed| {
                let wheelsets = &placed.placement.wheelsets;
                Some(MovingVehicle {
                    rear: wheelsets.last()?.position,
                    front: wheelsets.first()?.position,
                    speed: self.simulation.world.trains[&placed.train].vehicles
                        [placed.vehicle_index]
                        .speed,
                })
            })
            .collect();
        let air = Air {
            vehicles,
            ..still_air
        };
        let Scene {
            camera,
            detail_focus,
            ..
        } = &self.scene;
        renderer.update_vegetation(air, camera.position, detail_focus, field, terrain);
    }

    /// Before a screenshot or a photo, which must not show a place that is still loading.
    pub fn load_whole_view(&mut self, renderer: &mut Renderer) {
        if self.screen != Screen::Loading
            && let Some(route) = &mut self.loaded_route
            && let Some(models) = route.late_models.take()
        {
            while models.receive(renderer) {
                thread::sleep(Duration::from_millis(1));
            }
        }
        self.stream(true, renderer);
    }

    /// Loads what the train or the camera will need. Runs once per frame.
    pub fn update_streaming(&mut self, renderer: &mut Renderer) {
        self.stream(false, renderer);
    }

    fn stream(&mut self, is_whole_view_needed: bool, renderer: &mut Renderer) {
        // The loading screen does it for the place where the trip starts.
        if self.screen == Screen::Loading {
            return;
        }
        let is_waiting_for_ground = self.is_waiting_for_ground();
        let Some(route) = &mut self.loaded_route else {
            return;
        };
        let Some(streaming) = &mut route.streaming else {
            return;
        };
        if is_waiting_for_ground {
            // The black screen waits, rather than a single long frame.
            streaming.hurry_for_start(&[self.scene.camera.position]);
            self.streamed_cut_count = self.scene.camera_cut_count;
        } else {
            // A loading screen may have been left before its end.
            streaming.stop_hurrying();
        }
        if let Some(models) = &route.late_models
            && !models.receive(renderer)
        {
            route.late_models = None;
        }
        let viewer = Viewer {
            camera: self.scene.camera.position,
            way: way_ahead(&self.simulation, self.fast_run.as_ref()),
        };
        let mut has_ground_changed = false;
        let is_cut = self.streamed_cut_count != self.scene.camera_cut_count;
        if is_cut || is_whole_view_needed {
            self.streamed_cut_count = self.scene.camera_cut_count;
            let terrain = &mut route.terrain;
            has_ground_changed =
                streaming.load_around(is_whole_view_needed, &viewer, terrain, renderer);
        }
        has_ground_changed |= streaming.update(&viewer, &mut route.terrain, renderer);
        if has_ground_changed {
            route.objects = streaming.place_objects(&route.terrain);
        }
    }

    /// Drives the camera along the path of the trip, whatever the train does.
    pub fn start_fast_run(
        &mut self,
        request: &FastRunRequest,
        renderer: &Renderer,
    ) -> anyhow::Result<()> {
        ensure!(
            FAST_RUN_SPEEDS.contains(&request.speed_kilometres_per_hour),
            "speed_kilometres_per_hour: expected a number from {} to {}, got {}",
            FAST_RUN_SPEEDS.start(),
            FAST_RUN_SPEEDS.end(),
            request.speed_kilometres_per_hour
        );
        ensure!(
            request.target_frames_per_second.is_finite() && request.target_frames_per_second > 0.0,
            "target_frames_per_second: expected a number above 0, got {}",
            request.target_frames_per_second
        );
        let trip = self
            .simulation
            .trip()
            .filter(|_| self.screen == Screen::Driving)
            .context("there is no path to follow: start a trip first")?;
        self.fast_run = Some(FastRun::new(
            request,
            trip.path.length(),
            renderer.graphics_memory(),
        ));
        self.cameras.select(View::Free);
        self.cameras.cut();
        Ok(())
    }

    fn advance_fast_run(&mut self, frame_time: Duration, renderer: &Renderer) {
        let (Some(run), Some(trip)) = (&mut self.fast_run, self.simulation.trip()) else {
            return;
        };
        if run.is_over {
            return;
        }
        let streaming = self
            .loaded_route
            .as_ref()
            .and_then(|route| route.streaming.as_ref());
        let late_tile_count = streaming.map_or(0, Streaming::late_tile_count);
        let detail_bytes = streaming.map_or(0, Streaming::detail_bytes);
        let length = trip.path.length();
        let longest_step = renderer.cpu_timings.longest_step();
        if run.advance(
            frame_time,
            length,
            late_tile_count,
            detail_bytes,
            longest_step,
        ) {
            run.graphics_memory[1] = renderer.graphics_memory();
        }
    }

    fn show_cab(&mut self, placed_vehicles: &[PlacedVehicle], elapsed: Duration) {
        let day_seconds = self.trip_seconds();
        let (Ok(cab), Some(train), Some(body)) = (
            &mut self.cab,
            self.simulation.player_train(),
            self.simulation.active_cab_body(placed_vehicles),
        ) else {
            return;
        };
        let is_night = self.scene.direction_to_sun.y < DUSK_SUN_HEIGHT;
        cab.follow(train, body, elapsed, day_seconds);
        self.scene.wet_cab = self.simulation.cab_glass().map(|glass| WetCab {
            body,
            glass,
            desk_edge: cab.driver_desk_edge(train.leading_end()),
            running_water: self.rain.running_water,
            seconds_since_wiped: train.leading_vehicle().moving_parts.seconds_since_wiped(),
        });
        let openness = self
            .loaded_route
            .as_ref()
            .and_then(|route| route.streaming.as_ref())
            .map_or(1.0, |streaming| streaming.sky_openness(body.position));
        cab.add_instances(
            &self.simulation,
            train,
            Darkness::under(self.scene.direction_to_sun).around(openness as f32),
            &mut self.scene.instances,
            &mut self.scene.lamps,
        );
        // With the cab lit at night, the eyes get used to it instead.
        if !(is_night && train.controls().cab_light_on) {
            self.scene.metering_area = windscreen_area(&self.scene.camera, body.forward());
        }
    }

    /// The leading vehicle of a train that was just placed or changed cab. Read once per vehicle.
    pub(crate) fn load_cab(&mut self, renderer: &mut Renderer) {
        let Some(train) = self.simulation.player_train() else {
            return;
        };
        let Some(files) = self.simulation.leading_files() else {
            return;
        };
        let declaration = train.leading_vehicle().systems.declaration();
        match &mut self.cab {
            Ok(cab) if cab.folder() == files.cab_name && cab.fits(declaration) => cab.reset(),
            cab => {
                let loaded = Cab::load(&files.cab_name, &files.cab_folder, declaration, renderer);
                *cab = loaded.map_err(|error| {
                    log::warn!("simple cab view, without a cab model: {error:#}");
                    format!("{error:#}")
                });
            }
        }
        if let Ok(cab) = &self.cab {
            self.simulation
                .hide_in_cab_view(&cab.hidden_exterior_nodes, cab.has_rear_post());
        }
    }

    fn update_sound(&mut self, placed_vehicles: &[PlacedVehicle]) {
        let is_paused = self.is_paused();
        let listener = Listener {
            position: self.scene.camera.position,
            orientation: self.scene.camera.orientation(),
            is_in_cab: self.cameras.view() == View::Cab,
            camera_cut_count: self.scene.camera_cut_count,
        };
        let sky_openness = |position| {
            self.loaded_route
                .as_ref()
                .and_then(|route| route.streaming.as_ref())
                .map_or(1.0, |streaming| streaming.sky_openness(position))
        };
        let weather = &self.scene.weather;
        let rain = RainAround {
            rain: weather.rain.into(),
            track_wetness: weather.wetness.into(),
            sky_above_listener: sky_openness(listener.position),
            sky_above_train: self
                .simulation
                .active_cab_body(placed_vehicles)
                .map_or(1.0, |body| sky_openness(body.position)),
        };
        let news = self.simulation.take_news();
        self.sound.bells = list_bells(&self.simulation, listener.position);
        self.sound.update(
            &mut self.simulation,
            placed_vehicles,
            news,
            listener,
            &rain,
            is_paused,
        );
    }

    /// Such as `08:32:47`.
    pub fn clock_text(&self) -> String {
        format_clock_time(self.trip_seconds())
    }

    /// Local time, since the midnight before the trip.
    pub fn trip_seconds(&self) -> f64 {
        if self.current_trip.is_some() {
            return self.simulation.world.clock_seconds();
        }
        // A test drive of the editor has no start time of its own.
        parse_clock_time(DEFAULT_START_TIME).unwrap_or(0.0) + self.simulation.elapsed_seconds()
    }

    pub fn execute(
        &mut self,
        command: PlayerCommand,
        renderer: &mut Renderer,
    ) -> anyhow::Result<()> {
        match command {
            PlayerCommand::Editor(action) => {
                self.act_in_editor(action, renderer);
                Ok(())
            }
            PlayerCommand::Press(action) => self.press(action),
            PlayerCommand::Hold(action, is_held) => {
                self.input.hold_by_script(action, is_held);
                Ok(())
            }
            PlayerCommand::MoveControl {
                vehicle,
                control,
                position,
            } => {
                self.simulation.move_control(vehicle, control, position);
                Ok(())
            }
            PlayerCommand::ShowScreen(screen) => self.show_screen(screen),
            PlayerCommand::ShowOptionsPage(page) => {
                self.options_page = page;
                Ok(())
            }
            PlayerCommand::CloseOptions | PlayerCommand::CloseSaves => {
                self.close_menu();
                Ok(())
            }
            PlayerCommand::ChangeSettings(settings) => {
                self.settings = settings;
                self.close_menu();
                self.settings.save()
            }
            PlayerCommand::StartTrip(request) => {
                self.begin_trip(request, renderer);
                Ok(())
            }
            PlayerCommand::RestartTrip => {
                ensure!(self.company.is_none(), "Only in free driving");
                let trip = self
                    .current_trip
                    .as_ref()
                    .context("no trip to restart: this train was placed by hand")?;
                let request = trip.request.clone();
                self.begin_trip(request, renderer);
                Ok(())
            }
            PlayerCommand::StartNextTrip(plan) => {
                self.start_next_trip(*plan)?;
                self.panels.shunting = false;
                Ok(())
            }
            PlayerCommand::CancelTrip => {
                self.cancel_trip();
                Ok(())
            }
            PlayerCommand::TakeMission(offer) => self.take_mission(&offer),
            PlayerCommand::GiveUpMission(id) => {
                self.give_up_mission(id);
                Ok(())
            }
            PlayerCommand::ThrowSwitch(node) => self
                .throw_switch(node)
                .inspect_err(|error| self.show_refusal(error)),
            PlayerCommand::TakeContract(offer) => self
                .take_contract(&offer, renderer)
                .inspect_err(|error| self.show_refusal(error)),
            PlayerCommand::HandInContract(id) => self
                .hand_in_contract(id)
                .inspect_err(|error| self.show_refusal(error)),
            PlayerCommand::GiveUpContract(id) => self
                .give_up_contract(id)
                .inspect_err(|error| self.show_refusal(error)),
            PlayerCommand::CloseReport => self.show_screen(Screen::Driving),
            PlayerCommand::NextMission => {
                self.simulation.close_all_reports();
                self.show_screen(Screen::Driving)?;
                self.panels.traffic_map = true;
                self.panels.shunting = false;
                Ok(())
            }
            PlayerCommand::Uncouple(after_vehicle) => self.uncouple(after_vehicle),
            PlayerCommand::SaveTrip => self
                .save_trip(false)
                .map(|_| ())
                .inspect_err(|error| self.show_refusal(error)),
            PlayerCommand::ResumeTrip(file) => self.resume_trip(&file, renderer),
            PlayerCommand::DeleteSave(file) => self.delete_save(&file),
            PlayerCommand::ChangePhoto(values) => self.change_photo(values),
            PlayerCommand::ResetPhoto => self.reset_photo(),
            PlayerCommand::SavePhoto => self.save_photo(None, renderer),
            PlayerCommand::ShowLauncherPage(page) => {
                self.launcher_page = page;
                if matches!(page, LauncherPage::Home | LauncherPage::Companies) {
                    self.read_companies();
                }
                Ok(())
            }
            PlayerCommand::NewCompany { name, handling } => {
                self.new_company(&name, handling, renderer)
            }
            PlayerCommand::ContinueCompany(file) => self.continue_company(&file, renderer),
            PlayerCommand::DeleteCompany(file) => self.delete_company(&file),
            PlayerCommand::Buy(item) => self
                .buy(&item)
                .inspect_err(|error| self.show_refusal(error)),
            PlayerCommand::BoardTrain(train) => self
                .board_train(train, renderer)
                .inspect_err(|error| self.show_refusal(error)),
            PlayerCommand::LeaveCab => self.leave_cab(),
            PlayerCommand::EnterCab => {
                self.act_on_foot(|action| matches!(action, FootAction::EnterCab { .. }))
            }
            PlayerCommand::CoupleByHand => {
                self.act_on_foot(|action| matches!(action, FootAction::Couple { .. }))
            }
            PlayerCommand::UncoupleByHand => {
                self.act_on_foot(|action| matches!(action, FootAction::Uncouple { .. }))
            }
            PlayerCommand::Unstuck => self
                .unstuck(renderer)
                .inspect_err(|error| self.show_refusal(error)),
            PlayerCommand::Debug(command) => self
                .debug(command)
                .inspect_err(|error| self.show_refusal(error)),
            PlayerCommand::HidePhotoInterface => {
                self.open_photo()?.is_interface_hidden = true;
                Ok(())
            }
        }
    }

    /// Only in a company: in free driving, the dispatcher sets them.
    pub fn throw_switch(&mut self, node: NodeId) -> anyhow::Result<()> {
        ensure!(self.company.is_some(), "Only with a company");
        self.simulation.throw_switch(node)?;
        Ok(())
    }

    /// The one of the current view. Without a cab model, the cab view shows no gauge of its own.
    pub fn is_driving_display_open(&self) -> bool {
        if self.is_desk_visible() {
            self.panels.driving_display_in_cab
        } else {
            self.panels.driving_display
        }
    }

    pub fn toggle_driving_display(&mut self) {
        let is_open = if self.is_desk_visible() {
            &mut self.panels.driving_display_in_cab
        } else {
            &mut self.panels.driving_display
        };
        *is_open = !*is_open;
    }

    fn is_desk_visible(&self) -> bool {
        self.cameras.view() == View::Cab && self.cab.is_ok()
    }

    /// Of the report screen.
    pub fn shown_report(&self) -> Option<&FinishedMission> {
        self.simulation.shown_report()
    }

    pub fn show_screen(&mut self, screen: Screen) -> anyhow::Result<()> {
        ensure!(
            self.jump.is_none() || screen == Screen::Launcher,
            "you are on your way elsewhere"
        );
        match screen {
            Screen::Editor => ensure!(
                self.editor.is_some(),
                "no route is being edited: open one first"
            ),
            Screen::Launcher => {
                if self.editor.is_some() {
                    return self.stop_test_drive();
                }
                self.leave_trip();
                if let Some(loading) = self.loading.take() {
                    self.loaded_route = loading.into_complete_route();
                }
                self.launcher_page = LauncherPage::Home;
                self.read_companies();
            }
            Screen::Loading => anyhow::bail!("the loading screen only opens when a trip starts"),
            Screen::Driving | Screen::PauseMenu => {
                ensure!(
                    self.screen != Screen::Loading && self.has_train_or_world(),
                    "there is no train to drive: start a trip first"
                );
                if screen == Screen::Driving && self.simulation.player_train().is_none() {
                    self.panels.traffic_map = true;
                }
            }
            Screen::SafetyStop => ensure!(
                self.simulation.player_train().is_some()
                    && self
                        .simulation
                        .safety_watch
                        .last_stop()
                        .is_some_and(|stop| stop.stopped_distance.is_some()),
                "the safety systems have not stopped the train"
            ),
            Screen::Report => ensure!(
                self.has_train_or_world()
                    && (self.shown_contract.is_some() || !self.simulation.missions.done.is_empty()),
                "no mission has ended yet"
            ),
            Screen::Photo => {
                ensure!(
                    self.screen != Screen::Loading && self.simulation.player_train().is_some(),
                    "there is no train to take a picture of: start a trip first"
                );
                ensure!(
                    self.fast_run.as_ref().is_none_or(|run| run.is_over),
                    "a fast run moves the camera: wait for its end"
                );
                if self.photo.is_none() {
                    self.open_photo_mode();
                }
            }
            Screen::Options | Screen::Saves => {
                ensure!(
                    self.screen != Screen::Loading,
                    "this menu does not open while a trip is loading"
                );
                if !matches!(self.screen, Screen::Options | Screen::Saves) {
                    self.screen_behind_menu = match self.screen {
                        Screen::Photo => Screen::Driving,
                        screen => screen,
                    };
                }
                if screen == Screen::Saves {
                    self.read_saves();
                }
            }
        }
        if screen != Screen::Report {
            self.shown_contract = None;
        }
        // Leaving a report for the trip goes through those that wait behind it first.
        if screen == Screen::Driving
            && self.screen == Screen::Report
            && self.simulation.close_report()
        {
            return Ok(());
        }
        self.screen = screen;
        Ok(())
    }

    fn close_menu(&mut self) {
        if matches!(self.screen, Screen::Options | Screen::Saves) {
            self.screen = self.screen_behind_menu;
        }
    }

    /// Of the pause menu, which is also the way out of the other screens.
    pub fn toggle_pause_menu(&mut self) -> anyhow::Result<()> {
        match self.screen {
            Screen::Driving => self.show_screen(Screen::PauseMenu),
            Screen::PauseMenu | Screen::SafetyStop | Screen::Report => {
                self.show_screen(Screen::Driving)
            }
            Screen::Loading => self.show_screen(Screen::Launcher),
            Screen::Options | Screen::Saves => {
                self.close_menu();
                Ok(())
            }
            Screen::Photo => match &mut self.photo {
                Some(photo) if photo.is_interface_hidden => {
                    photo.is_interface_hidden = false;
                    Ok(())
                }
                _ => self.show_screen(Screen::Driving),
            },
            Screen::Launcher | Screen::Editor => Ok(()),
        }
    }

    pub fn begin_trip(&mut self, request: TripRequest, renderer: &mut Renderer) {
        let weather = request.weather_conditions();
        self.begin_loading(request, weather, None, None, renderer);
    }

    /// Refused, before anything is lost, when the save cannot be read or no longer fits.
    pub fn resume_trip(&mut self, file: &Path, renderer: &mut Renderer) -> anyhow::Result<()> {
        ensure!(
            self.editor.is_none(),
            "a route is being edited: close it first"
        );
        self.save_writer.wait();
        let (header, saved) = saves::read_save(file)?;
        let request = saved.request.clone();
        let weather = saved.weather;
        self.begin_loading(request, weather, Some((header, saved)), None, renderer);
        Ok(())
    }

    pub(crate) fn begin_loading(
        &mut self,
        request: TripRequest,
        weather: WeatherConditions,
        resumed: Option<(Header, SavedTrip)>,
        company: Option<(PathBuf, Company)>,
        renderer: &mut Renderer,
    ) {
        self.panels.shunting = false;
        self.panels.traffic_map = false;
        self.leave_trip();
        if let Some(loading) = self.loading.take() {
            self.loaded_route = loading.into_complete_route();
        }
        if let Some((file, company)) = company {
            self.company_file = Some(file);
            self.company = Some(company);
            self.simulation.is_company = true;
        }
        self.cameras.select(View::Cab);
        self.set_weather(weather);
        self.loading = Some(Loading::new(request, resumed, self, renderer));
        self.screen = Screen::Loading;
    }

    /// One more piece. Returns false when nothing is left to do, or when an error stopped it.
    pub fn advance_loading(&mut self, renderer: &mut Renderer) -> bool {
        let Some(mut loading) = self.loading.take() else {
            return false;
        };
        let start = Instant::now();
        let is_ready = loading.advance(self, renderer);
        let first_services = loading.first_services.take();
        if is_ready {
            let step = Instant::now();
            self.load_cab(renderer);
            report_slow_step("the cab", step);
            let step = Instant::now();
            self.place_signals(renderer);
            self.place_level_crossings();
            self.simulation.world.restore_level_crossings();
            report_slow_step("the signals", step);
            self.screen = Screen::Driving;
            if let Some(view) = loading.resumed_view {
                // Neither the free camera nor a walker is saved: on foot, the trip starts in the cab.
                if !matches!(view, View::Free | View::OnFoot) {
                    self.cameras.select(view);
                }
                // So that the player is not caught moving.
                self.screen = Screen::PauseMenu;
            }
            if self.simulation.player_train().is_none() {
                self.cameras.select(View::Free);
                self.screen = Screen::Driving;
                self.panels.traffic_map = true;
            }
            if let Some(services) = first_services {
                self.start_first_contract(&services, renderer);
            }
            // Nothing has happened yet at the stop where it stands.
            self.last_automatic_save = self.current_stop();
            self.cameras.cut();
            self.save_company_or_log();
        } else if loading.error.is_some() && loading.is_resumed_company {
            match self.restart_company_world(renderer) {
                Ok(()) => return true,
                Err(error) => {
                    loading.is_resumed_company = false;
                    loading.error =
                        Some(LoadingError::new("The company could not be loaded", &error));
                }
            }
        }
        loading.longest_step = loading.longest_step.max(start.elapsed());
        if is_ready {
            loading.log_times();
            if let Some(route) = &mut self.loaded_route
                && route.late_models.is_none()
            {
                route.late_models = Some(loading.into_late_models());
            }
            return false;
        }
        let is_working = loading.error.is_none();
        self.loading = Some(loading);
        is_working
    }

    /// For tests: a train anywhere on the loaded route, without a trip.
    pub fn place_train(
        &mut self,
        request: &TrainRequest,
        renderer: &mut Renderer,
    ) -> anyhow::Result<()> {
        ensure!(
            self.loaded_route.is_some() && self.screen != Screen::Loading,
            "no route is loaded: start a trip first"
        );
        ensure!(self.company.is_none(), "Only in free driving");
        self.simulation.place_train(request, renderer)?;
        self.load_cab(renderer);
        self.current_trip = None;
        self.fast_run = None;
        self.cab_fade = None;
        self.levers = LeverMemory::default();
        self.sound = SoundState::default();
        self.cameras.cut();
        self.screen = Screen::Driving;
        Ok(())
    }

    fn leave_trip(&mut self) {
        self.restore_after_photo();
        self.panels.shunting = false;
        self.panels.traffic_map = false;
        // Before its world is emptied.
        self.leave_company();
        self.simulation.remove_all_trains();
        self.current_trip = None;
        self.shown_contract = None;
        self.fast_run = None;
        self.cab_fade = None;
        self.levers = LeverMemory::default();
        self.input.release_scripts();
        self.sound = SoundState::default();
        self.saved_at = None;
        self.standing_at_stop_since = None;
    }

    /// The trip and the platform where the player's train stands.
    fn current_stop(&self) -> Option<(u32, PlatformId)> {
        let stop_index = self.simulation.assess_stop()?.stop_index;
        let stop = self.simulation.trip()?.stops.get(stop_index)?;
        Some((self.simulation.trip_count, stop.platform))
    }

    fn save_at_stops(&mut self) {
        let can_save = self.current_trip.is_some() && self.screen != Screen::Loading;
        let Some(stop) = self.current_stop().filter(|_| can_save) else {
            self.standing_at_stop_since = None;
            return;
        };
        let now = self.simulation.elapsed_seconds();
        let since = *self.standing_at_stop_since.get_or_insert(now);
        if now - since >= AUTOMATIC_SAVE_SECONDS && self.last_automatic_save != Some(stop) {
            self.last_automatic_save = Some(stop);
            if let Err(error) = self.save_trip(true) {
                log::error!("the trip was not saved: {error:#}");
            }
        }
    }

    /// At any time of a trip. The file is written from another thread. A company has its own.
    pub fn save_trip(&mut self, is_automatic: bool) -> anyhow::Result<PathBuf> {
        if let Some(file) = self.company_file.clone() {
            ensure!(
                self.jump.is_none() && self.screen != Screen::Loading,
                "there is no trip to save"
            );
            self.save_company()?;
            if !is_automatic {
                self.saved_at = Some(Instant::now());
            }
            return Ok(company::world_file(&file));
        }
        let bytes = self.encode_trip(is_automatic)?;
        // The previous one may still be the oldest automatic file.
        self.save_writer.wait();
        let file = saves::new_save_path(is_automatic)?;
        self.save_writer.write(file.clone(), bytes);
        if !is_automatic {
            self.saved_at = Some(Instant::now());
        }
        Ok(file)
    }

    pub(crate) fn encode_trip(&self, is_automatic: bool) -> anyhow::Result<Vec<u8>> {
        let trip = self
            .current_trip
            .as_ref()
            .filter(|_| self.editor.is_none() && self.screen != Screen::Loading)
            .context("there is no trip to save")?;
        let simulation = self.simulation.save_state()?;
        let track = &self.simulation.world.network;
        // Missing for a company on its map.
        let train_position = self.simulation.player_train().map(|train| {
            train
                .travel_path()
                .pose_at(track, train.front_distance())
                .position
        });
        let mut fingerprints = trip.fingerprints.clone();
        fingerprints.follow(&self.simulation.world);
        let header = Header {
            saved_at: SystemTime::now(),
            line: trip.route.name.clone(),
            route: trip.request.route.clone(),
            train: trip.train_name.clone(),
            place: train_position
                .map_or_else(String::new, |position| nearest_station(track, position)),
            clock_seconds: self.simulation.world.clock_seconds(),
            is_automatic,
            fingerprints,
        };
        let saved = SavedTrip {
            request: trip.request.clone(),
            simulation,
            weather: self.trip_weather(),
            rain: self.rain,
            view: self.cameras.view(),
            position: train_position.unwrap_or(self.scene.camera.position),
            company_save_count: self
                .company
                .as_ref()
                .map_or(0, |company| company.save_count),
        };
        saves::encode(&header, &saved)
    }

    /// Once the last save is written.
    pub fn read_saves(&mut self) {
        self.save_writer.wait();
        self.saves = list_saves();
    }

    fn delete_save(&mut self, file: &Path) -> anyhow::Result<()> {
        let result = saves::delete_save(file);
        self.read_saves();
        result
    }
}

pub fn nearest_station(track: &Track, place: DVec3) -> String {
    track
        .platforms()
        .iter()
        .filter_map(|platform| {
            let middle = f64::midpoint(platform.start_distance, platform.end_distance);
            let position = track.segment(platform.segment)?.pose_at(middle).position;
            Some((position.distance(place), &platform.station))
        })
        .min_by(|first, second| first.0.total_cmp(&second.0))
        .map_or_else(String::new, |(_, station)| station.clone())
}

fn list_bells(simulation: &Simulation, listener: DVec3) -> Vec<Bell> {
    let crossings = simulation.world.level_crossings.iter();
    crossings
        .filter(|crossing| crossing.is_bell_ringing())
        .filter(|crossing| crossing.position.distance(listener) <= SOUNDING_TRAIN_DISTANCE)
        .map(|crossing| Bell {
            crossing: crossing.id,
            position: crossing.position,
        })
        .collect()
}

/// At full strength, from a place of the path. The bend is that of the curve that goes from there through
/// the path a little farther.
fn focus_ahead(way: &Way<'_>, distance: f64) -> DetailFocus {
    let pose = way.path.pose_at(way.track, distance);
    let farther = (distance + FOCUS_BEND_LENGTH).min(way.path.length());
    let to_farther = way.path.pose_at(way.track, farther).position - pose.position;
    let forward = pose.forward();
    let axis = DVec2::new(forward.x, forward.z).normalize_or(DVec2::NEG_Y);
    let place = DVec2::new(to_farther.x, to_farther.z);
    let (along, across) = (place.dot(axis), place.dot(axis.perp()));
    let bend = if along > SHORTEST_BEND_LENGTH {
        2.0 * across / (along * along)
    } else {
        0.0
    };
    DetailFocus {
        origin: pose.position + DVec3::Y * FOCUS_HEIGHT,
        axis: axis.as_vec2(),
        bend: bend as f32,
        strength: 1.0,
    }
}

fn way_ahead<'a>(simulation: &'a Simulation, fast_run: Option<&FastRun>) -> Option<Way<'a>> {
    let track = &simulation.world.track;
    if let Some(run) = fast_run.filter(|run| !run.is_over) {
        return Some(Way {
            path: &simulation.trip()?.path,
            track,
            distance: run.distance,
            speed: run.speed,
        });
    }
    let train = simulation.player_train()?;
    Some(Way {
        path: train.travel_path(),
        track,
        distance: train.front_distance(),
        speed: train.speed(),
    })
}
