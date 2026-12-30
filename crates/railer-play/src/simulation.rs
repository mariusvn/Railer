//! Runs the simulation at its fixed step, and turns its trains into model instances.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, ensure};
use glam::{DVec3, Vec3};
use railer_sim::day_traffic::{DayTraffic, TrainMaker};
use railer_sim::format::read_file;
use railer_sim::format::signalling::SignallingFile;
use railer_sim::format::track::{
    NodeId, NodeKind, PlatformId, SegmentEnd, SegmentId, SignKind, TrackFile,
};
use railer_sim::format::train::TrainFile;
use railer_sim::format::vehicle::{VehicleEnd, VehicleFile};
use railer_sim::next_trip::PlannedTrip;
use railer_sim::signals::Signalling;
use railer_sim::track::{Direction, Path as TrackPath, Track, TrackPose, TrackPosition};
use railer_sim::train::{
    DrivenBy, Reverser, Start, StartState, Train, TrainId, TrainStart, VehiclePlacement,
};
use railer_sim::trip::{StopAssessment, Trip};
use railer_sim::world::{Event, STEP_SECONDS, World, adhesion_at};
use railer_train::names::{controls as control_names, values};
use railer_train::{ControlDeclaration, ControlKind, Handling};
use serde::{Deserialize, Serialize};

use crate::catalogue::TRAINS_FOLDER;
use crate::safety_watch::SafetyWatch;
use crate::train_modules;
use railer_renderer::night::{
    Darkness, SaloonLight, add_headlights, add_tail_lights, add_window_lights,
};
use railer_renderer::rain::{CabGlass, RailSurface};
use railer_renderer::scene::{InstanceLight, Lamp, ModelId, ModelInstance};
use railer_renderer::vehicle_animation::{EndLight, VehicleMotion, VehicleRig};
use railer_renderer::weather::WeatherConditions;
use railer_renderer::{ModelSink, ModelSummary, Renderer, read_model_file};

/// After a long pause the simulation slows down rather than trying to catch up at once.
const MAXIMUM_STEPS_PER_FRAME: u32 = 20;
/// In place of the number of a vehicle, in the identifiers of the instances of the cab.
const CAB_VEHICLE_INDEX: usize = 0xFFFF;
/// Metres from the viewer to the nearest end of a train, beyond which it is not placed.
const DRAWN_TRAIN_DISTANCE: f64 = 4_000.0;
const GRAVITY: f64 = 9.81;
/// Kilometres per hour, for the times of a train that does not say its own. Estimated.
pub const UNKNOWN_MAXIMUM_SPEED: f64 = 100.0;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrainRequest {
    /// Folders of `content/vehicles`, from the front of the train.
    pub vehicles: Vec<String>,
    /// Goes through these segments in this order, with the shortest way between them.
    pub segments: Vec<u32>,
    /// From the entrance of the first segment, in metres.
    pub front_distance: f64,
    pub speed_kilometres_per_hour: f64,
}

/// A vehicle file, with its name in the consist and the places of its other files.
#[derive(Clone)]
pub struct LoadedVehicle {
    pub folder: String,
    pub file: VehicleFile,
    pub files: VehicleFiles,
}

#[derive(Clone)]
pub struct VehicleFiles {
    /// Names the model in the renderer: `shape.model`, after `trains/<train>/` for a train folder.
    pub model_name: String,
    pub model: PathBuf,
    /// Names the cab: `shape.model`, or `trains/<train>`.
    pub cab_name: String,
    /// Holds `cab.ron` and `cab.glb`.
    pub cab_folder: PathBuf,
    pub sound_set: String,
    /// The WASM module of the train folder.
    pub simulation: Option<PathBuf>,
}

struct VehicleLabel {
    name: String,
    files: VehicleFiles,
    /// Shared by the vehicles of the same folder. Missing when the model is.
    rig: Option<Arc<VehicleRig>>,
    cab_glass: Option<CabGlass>,
}

/// A vehicle as shown in this frame, between the last two steps.
pub struct PlacedVehicle {
    pub train: TrainId,
    /// Counted from the front of the train.
    pub vehicle_index: usize,
    pub front_distance: f64,
    pub placement: VehiclePlacement,
}

#[derive(Clone, Debug, Serialize)]
pub struct AxleCrossing {
    pub train: TrainId,
    pub vehicle_index: usize,
    pub node: NodeId,
    /// Of the node itself: the axle has already gone a little further.
    pub position: DVec3,
    pub is_switch: bool,
    /// Metres per second, never negative.
    pub speed: f64,
}

/// What happened since the last frame, for the sounds.
#[derive(Default)]
pub struct SimulationNews {
    pub axle_crossings: Vec<AxleCrossing>,
    /// The player's train passed something that its driver has to acknowledge.
    pub is_signal_repeated: bool,
}

/// Of a full service braking, once applied.
struct ServiceBraking {
    /// Metres per second squared, on level track.
    deceleration: f64,
    /// During which the train would run on at full speed to cover the same distance.
    delay_seconds: f64,
}

/// A breaker switch of the player's train, to tell those that the train opened by itself.
struct Breaker {
    vehicle: usize,
    control: usize,
    is_tripped: bool,
    was_closed: bool,
}

pub struct Simulation {
    pub world: World,
    pub rails: RailSurface,
    /// Through the control API. Menus pause the game on their own.
    pub is_paused: bool,
    /// The train that the player drives, if any.
    player_train_id: Option<TrainId>,
    /// Of the player's train.
    pub maximum_speed_kilometres_per_hour: Option<f64>,
    /// That the signal repetition of the player's train gives.
    pub acknowledge_seconds: Option<f64>,
    /// The latest control that the player's train refused.
    pub last_refusal: Option<String>,
    /// When it did, in real time: the same control may be refused again.
    pub refused_at: Option<Instant>,
    /// Of the player's train.
    pub handling: Handling,
    pub safety_watch: SafetyWatch,
    service_braking: ServiceBraking,
    /// One per vehicle of each train.
    vehicle_labels: BTreeMap<TrainId, Vec<VehicleLabel>>,
    /// The other trains, when the trip has some.
    day_traffic: Option<DayTraffic>,
    /// Those that the services name.
    traffic_consists: BTreeMap<String, Vec<LoadedVehicle>>,
    logged_removal_count: usize,
    loaded_models: HashMap<String, LoadedModel>,
    /// One per node of the leading vehicle: true for those that would be in front of the driver.
    hidden_in_cab_view: Vec<bool>,
    /// Given by the cab model, for the front end. Missing until it is loaded.
    cab_hidden_node_names: Option<Vec<String>>,
    news: SimulationNews,
    placed_train_count: u16,
    breakers: Vec<Breaker>,
    /// Logged once, however often the same move is asked.
    last_control_error: Option<String>,
    is_failure_logged: bool,
    /// Changes when a trip starts, maybe on another track.
    pub trip_count: u32,
    /// The switches that the path of the player's train takes to their diverging track. Only used
    /// without signalling.
    diverging_switches: HashSet<NodeId>,
    /// Time not simulated yet, always shorter than a step after `advance`.
    remaining_seconds: f64,
}

impl Simulation {
    pub fn new(track: Track) -> Self {
        Self {
            world: World::new(track),
            rails: RailSurface::new(&WeatherConditions::default()),
            is_paused: false,
            player_train_id: None,
            maximum_speed_kilometres_per_hour: None,
            acknowledge_seconds: None,
            last_refusal: None,
            refused_at: None,
            handling: Handling::Easy,
            safety_watch: SafetyWatch::default(),
            service_braking: ServiceBraking {
                deceleration: 1.0,
                delay_seconds: 0.0,
            },
            vehicle_labels: BTreeMap::new(),
            day_traffic: None,
            traffic_consists: BTreeMap::new(),
            logged_removal_count: 0,
            loaded_models: HashMap::new(),
            hidden_in_cab_view: Vec::new(),
            cab_hidden_node_names: None,
            news: SimulationNews::default(),
            placed_train_count: 0,
            breakers: Vec::new(),
            last_control_error: None,
            is_failure_logged: false,
            trip_count: 0,
            diverging_switches: HashSet::new(),
            remaining_seconds: 0.0,
        }
    }

    pub fn player_train_id(&self) -> Option<TrainId> {
        self.player_train_id
    }

    pub fn player_train(&self) -> Option<&Train> {
        self.world.trains.get(&self.player_train_id?)
    }

    /// What the player's train follows.
    pub fn trip(&self) -> Option<&Trip> {
        self.world.trips.get(&self.player_train_id?)
    }

    pub fn player_train_mut(&mut self) -> Option<&mut Train> {
        self.world.trains.get_mut(&self.player_train_id?)
    }

    pub fn remove_player_train(&mut self) {
        if let Some(id) = self.player_train_id.take() {
            self.world.remove_train(id);
            self.vehicle_labels.remove(&id);
        }
    }

    /// Once the trip of the player has started. Every model of the consists must be there already.
    pub fn start_traffic(
        &mut self,
        day: DayTraffic,
        consists: BTreeMap<String, Vec<LoadedVehicle>>,
    ) {
        self.world.start_dispatching();
        if let Some(id) = self.player_train_id {
            self.world.traffic.kept_trains.insert(id);
            let maximum_speed = self
                .maximum_speed_kilometres_per_hour
                .unwrap_or(UNKNOWN_MAXIMUM_SPEED);
            if let Err(error) = self.world.plan_current_trip(id, maximum_speed) {
                log::warn!("the dispatcher refused the trip of the player: {error:#}");
            }
        }
        self.day_traffic = Some(day);
        self.traffic_consists = consists;
        self.logged_removal_count = 0;
        self.with_day_traffic(DayTraffic::start);
    }

    /// The other trains leave the line.
    pub fn stop_traffic(&mut self) {
        if let Some(day) = self.day_traffic.take() {
            for &id in day.trains.keys() {
                self.world.remove_train(id);
            }
        }
        self.traffic_consists.clear();
        let player = self.player_train_id;
        self.vehicle_labels.retain(|&id, _| Some(id) == player);
    }

    pub fn day_traffic(&self) -> Option<&DayTraffic> {
        self.day_traffic.as_ref()
    }

    fn with_day_traffic(&mut self, act: impl FnOnce(&mut DayTraffic, &mut World, &mut TrainMaker)) {
        let Some(mut day) = self.day_traffic.take() else {
            return;
        };
        let Self {
            world,
            traffic_consists,
            loaded_models,
            vehicle_labels,
            ..
        } = self;
        let mut make_train = |id: TrainId,
                              consist: &str,
                              path: TrackPath,
                              front_distance: f64,
                              start: &TrainStart|
         -> anyhow::Result<Train> {
            let vehicles = traffic_consists
                .get(consist)
                .with_context(|| format!("no consist {consist:?}"))?;
            let files: Vec<&VehicleFile> = vehicles.iter().map(|vehicle| &vehicle.file).collect();
            let train = Train::with_simulations(
                path,
                front_distance,
                &files,
                start,
                &|index, start: &Start| train_modules::create(&vehicles[index], start),
            )?;
            vehicle_labels.insert(id, label_vehicles(loaded_models, vehicles));
            Ok(train)
        };
        act(&mut day, world, &mut make_train);
        self.day_traffic = Some(day);
    }

    /// After each step of the world.
    fn follow_traffic(&mut self) {
        if self.day_traffic.is_none() {
            return;
        }
        self.with_day_traffic(DayTraffic::step);
        if let Some(day) = &mut self.day_traffic {
            for problem in day.problems.drain(..) {
                log::warn!("traffic: {problem}");
            }
        }
        let removed_trains = &self.world.traffic.removed_trains;
        for removed in removed_trains.iter().skip(self.logged_removal_count) {
            log::warn!("traffic: a train was removed: {}", removed.report);
        }
        self.logged_removal_count = removed_trains.len();
        let trains = &self.world.trains;
        self.vehicle_labels.retain(|id, _| trains.contains_key(id));
    }

    fn unused_train_id(&self) -> TrainId {
        let mut number = 1;
        while self.world.trains.contains_key(&TrainId(number)) {
            number += 1;
        }
        TrainId(number)
    }

    fn player_labels(&self) -> Option<&Vec<VehicleLabel>> {
        self.vehicle_labels.get(&self.player_train_id?)
    }

    /// The driver of the player's train goes to the cab at the other end. The trip ends.
    pub fn change_cab(&mut self) -> anyhow::Result<()> {
        let id = self.player_train_id.context("there is no train to drive")?;
        self.world.change_cab(id, self.handling)?;
        self.follow_active_cab();
        Ok(())
    }

    /// From where the player's train stands.
    pub fn plan_next_trip(
        &self,
        destinations: &[PlatformId],
        stations_between: &[&str],
    ) -> anyhow::Result<PlannedTrip> {
        let id = self.player_train_id.context("there is no train to drive")?;
        self.world.plan_next_trip(
            id,
            destinations,
            stations_between,
            self.maximum_speed_kilometres_per_hour
                .unwrap_or(UNKNOWN_MAXIMUM_SPEED),
        )
    }

    /// The world goes on: same train, same clock.
    pub fn start_next_trip(&mut self, plan: PlannedTrip) -> anyhow::Result<()> {
        let id = self.player_train_id.context("there is no train to drive")?;
        self.world.start_next_trip(id, plan, self.handling)?;
        if let Some(trip) = self.world.trips.get(&id) {
            self.diverging_switches = diverging_switches(&self.world.track, &trip.path);
        }
        self.follow_active_cab();
        Ok(())
    }

    /// Why `change_cab` would refuse.
    pub fn check_cab_change(&self) -> anyhow::Result<()> {
        let train = self.player_train().context("there is no train to drive")?;
        train.check_cab_change(self.handling)
    }

    /// Also true without a trip.
    pub fn may_depart(&self) -> bool {
        self.player_train_id.is_none_or(|id| {
            !self.world.trips.contains_key(&id) || self.world.signalling.may_depart(id)
        })
    }

    /// Of the body that holds the active cab of the player's train, facing the direction of travel.
    pub fn active_cab_body(&self, placed_vehicles: &[PlacedVehicle]) -> Option<TrackPose> {
        let train = self.player_train()?;
        let placed = placed_vehicles.iter().find(|placed| {
            Some(placed.train) == self.player_train_id
                && placed.vehicle_index == train.leading_vehicle_index()
        })?;
        match train.leading_end() {
            VehicleEnd::Front => placed.placement.bodies.first().copied(),
            VehicleEnd::Rear => placed.placement.bodies.last().map(|body| body.reversed()),
        }
    }

    /// After a cab change or a new path: what was read from the other cab, or measured along the old
    /// path, no longer holds.
    fn follow_active_cab(&mut self) {
        let Some(train) = self
            .player_train_id
            .and_then(|id| self.world.trains.get(&id))
        else {
            return;
        };
        self.acknowledge_seconds = train
            .leading_vehicle()
            .number(values::ACKNOWLEDGE_LIMIT_SECONDS);
        self.breakers = list_breakers(train);
        self.safety_watch = SafetyWatch::default();
        self.last_refusal = None;
        self.refused_at = None;
        self.last_control_error = None;
        self.hide_leading_nodes();
    }

    /// Replaces the player's train by one standing at the origin of the trip.
    pub fn start_trip(
        &mut self,
        trip: Trip,
        vehicles: &[LoadedVehicle],
        state: StartState,
        handling: Handling,
    ) -> anyhow::Result<()> {
        let start_distance = trip
            .start_distance()
            .context("this trip has no origin platform")?;
        let start = standing_start(state, handling);
        self.begin_trip(trip, start_distance, vehicles, &start)
    }

    /// With a train ready to leave, that does its sequences by itself.
    pub fn start_trip_at(
        &mut self,
        trip: Trip,
        front_distance: f64,
        vehicles: &[LoadedVehicle],
    ) -> anyhow::Result<()> {
        let start = standing_start(StartState::Ready, Handling::Easy);
        self.begin_trip(trip, front_distance, vehicles, &start)
    }

    fn begin_trip(
        &mut self,
        trip: Trip,
        front_distance: f64,
        vehicles: &[LoadedVehicle],
        start: &TrainStart,
    ) -> anyhow::Result<()> {
        self.stop_traffic();
        let track = &self.world.track;
        self.world.signalling = Signalling::new(track, signalling_rules(track));
        self.trip_count = self.trip_count.wrapping_add(1);
        self.place_player_train(trip, front_distance, vehicles, start)?;
        self.world.restart_clock();
        self.remaining_seconds = 0.0;
        Ok(())
    }

    /// Replaces the player's train by one placed anywhere, without any stop.
    pub fn place_train(
        &mut self,
        request: &TrainRequest,
        renderer: &mut Renderer,
    ) -> anyhow::Result<()> {
        ensure!(
            !request.vehicles.is_empty(),
            "vehicles: expected at least one"
        );
        ensure!(
            request.front_distance.is_finite() && request.speed_kilometres_per_hour.is_finite(),
            "front_distance and speed_kilometres_per_hour: expected finite numbers"
        );
        let vehicles = load_vehicles(request.vehicles.iter().map(String::as_str), None)?;
        let path = find_path(&self.world.track, &request.segments)?;
        for vehicle in &vehicles {
            self.load_model(&vehicle.files, renderer);
        }
        let trip = Trip::along(&self.world.track, path);
        if self.day_traffic.is_some() {
            self.stop_traffic();
            // Without the dispatcher, which would hold a train that it has not planned.
            let track = &self.world.track;
            self.world.signalling = Signalling::new(track, signalling_rules(track));
        }
        let start = TrainStart {
            driven_by: DrivenBy::Player,
            state: StartState::Ready,
            handling: Handling::Easy,
            speed: request.speed_kilometres_per_hour / 3.6,
            is_service_brake_applied: false,
        };
        self.place_player_train(trip, request.front_distance, &vehicles, &start)
    }

    fn place_player_train(
        &mut self,
        trip: Trip,
        front_distance: f64,
        vehicles: &[LoadedVehicle],
        start: &TrainStart,
    ) -> anyhow::Result<()> {
        let train = Train::with_simulations(
            trip.path.clone(),
            front_distance,
            &vehicles
                .iter()
                .map(|vehicle| &vehicle.file)
                .collect::<Vec<_>>(),
            start,
            &|index, start: &Start| train_modules::create(&vehicles[index], start),
        )?;
        self.maximum_speed_kilometres_per_hour = maximum_speed(vehicles);
        self.is_failure_logged = false;
        self.handling = start.handling;
        self.service_braking = ServiceBraking::of(&train);
        let labels = label_vehicles(&self.loaded_models, vehicles);
        self.cab_hidden_node_names = None;
        self.remove_player_train();
        let id = self.unused_train_id();
        self.player_train_id = Some(id);
        self.vehicle_labels.insert(id, labels);
        self.world.trains.insert(id, train);
        self.diverging_switches = diverging_switches(&self.world.track, &trip.path);
        self.world.trips.insert(id, trip);
        self.follow_active_cab();
        self.news = SimulationNews::default();
        self.placed_train_count = self.placed_train_count.wrapping_add(1);
        Ok(())
    }

    fn leading_label(&self) -> Option<&VehicleLabel> {
        self.player_labels()?
            .get(self.player_train()?.leading_vehicle_index())
    }

    /// Of the leading vehicle of the player's train.
    pub fn cab_glass(&self) -> Option<CabGlass> {
        self.leading_label()?.cab_glass
    }

    /// Once the cab of the leading vehicle is there to be seen. Until then, its whole leading body is
    /// hidden: it would hide the line.
    pub fn hide_in_cab_view(&mut self, node_names: &[String]) {
        self.cab_hidden_node_names = Some(node_names.to_vec());
        self.hide_leading_nodes();
    }

    fn hide_leading_nodes(&mut self) {
        let Some(end) = self.player_train().map(Train::leading_end) else {
            return;
        };
        let rig = self.leading_label().and_then(|label| label.rig.as_ref());
        self.hidden_in_cab_view =
            rig.map_or_else(Vec::new, |rig| match &self.cab_hidden_node_names {
                Some(names) => rig.named(names, end),
                None => rig.on_leading_body(end),
            });
    }

    /// Read once per model. A missing one is reported in the log and in the list of trains.
    pub fn load_model(&mut self, files: &VehicleFiles, models: &mut impl ModelSink) {
        if !self.has_model(files)
            && let Some(model) = read_vehicle_model(files, models)
        {
            self.add_model(files, model);
        }
    }

    pub fn has_model(&self, files: &VehicleFiles) -> bool {
        self.loaded_models.contains_key(&files.model_name)
    }

    pub fn model_names(&self) -> Vec<String> {
        self.loaded_models.keys().cloned().collect()
    }

    pub fn add_model(&mut self, files: &VehicleFiles, model: LoadedModel) {
        self.loaded_models.insert(files.model_name.clone(), model);
    }

    /// Only what moves during a step is moved by the train: the player moves controls in between.
    fn follow_breakers(&mut self, is_after_step: bool) {
        let Some(train) = self
            .player_train_id
            .and_then(|id| self.world.trains.get(&id))
        else {
            return;
        };
        for breaker in &mut self.breakers {
            let systems = &train.vehicles[breaker.vehicle].systems;
            let is_closed = systems.position(breaker.control) == 1.0;
            if !is_after_step {
                breaker.was_closed = is_closed;
            } else if is_closed {
                breaker.is_tripped = false;
            } else if breaker.was_closed {
                breaker.is_tripped = true;
            }
        }
    }

    /// The train opened it, and nobody closed it since.
    pub fn is_tripped(&self, vehicle: usize, control: usize) -> bool {
        self.breakers.iter().any(|breaker| {
            breaker.is_tripped && breaker.vehicle == vehicle && breaker.control == control
        }) && self.player_train().is_some_and(|train| {
            train
                .vehicles
                .get(vehicle)
                .is_some_and(|vehicle| vehicle.systems.position(control) == 0.0)
        })
    }

    /// Changes with every train placed, also at the same place with the same vehicles.
    pub fn placed_train_count(&self) -> u16 {
        self.placed_train_count
    }

    pub fn move_control(&mut self, vehicle: usize, control: usize, position: f64) {
        let result = self
            .player_train_mut()
            .and_then(|train| train.vehicles.get_mut(vehicle))
            .map(|vehicle| vehicle.systems.move_control(control, position));
        if let Some(Err(error)) = result {
            let message = format!("{error:#}");
            if self.last_control_error.as_ref() != Some(&message) {
                log::warn!("{message}");
                self.last_control_error = Some(message);
            }
        }
    }

    /// Advances by an exact number of steps, even when paused.
    pub fn run_steps(&mut self, step_count: u32) {
        for _ in 0..step_count {
            self.rails.step();
            self.world.rail_adhesion = self.rails.adhesion();
            self.follow_breakers(false);
            self.world.step();
            self.follow_traffic();
            self.follow_breakers(true);
            if let Some(id) = self.player_train_id {
                self.safety_watch.follow(&self.world, id);
            }
        }
        if !self.is_failure_logged
            && let Some(failure) = self.failure_message()
        {
            log::error!("{failure}");
            self.is_failure_logged = true;
        }
        if let Some(refusal) = self.player_train_mut().and_then(Train::take_refusal) {
            log::info!("{refusal}");
            self.last_refusal = Some(refusal);
            self.refused_at = Some(Instant::now());
        }
    }

    pub fn advance(&mut self, elapsed: Duration) {
        self.remaining_seconds = (self.remaining_seconds + elapsed.as_secs_f64())
            .min(f64::from(MAXIMUM_STEPS_PER_FRAME) * STEP_SECONDS);
        while self.remaining_seconds >= STEP_SECONDS {
            self.run_steps(1);
            self.record_news();
            self.remaining_seconds -= STEP_SECONDS;
        }
    }

    fn record_news(&mut self) {
        for &event in &self.world.events {
            let (train, axle, node) = match event {
                Event::AxleCrossedNode { train, axle, node } => (train, axle, node),
                Event::SignalPassed { train, aspect, .. } => {
                    self.news.is_signal_repeated |= Some(train) == self.player_train_id
                        && self.world.signalling.aspect_at(aspect).is_repeated;
                    continue;
                }
                Event::SignPassed { train, sign } => {
                    let mut signs = self.world.track.signs().iter();
                    self.news.is_signal_repeated |= Some(train) == self.player_train_id
                        && signs.any(|known| {
                            known.id == sign && matches!(known.kind, SignKind::SpeedAnnounced(_))
                        });
                    continue;
                }
                _ => continue,
            };
            // One that was removed during the step.
            let Some(crossing_train) = self.world.trains.get(&train) else {
                continue;
            };
            let vehicle_of_axle = crossing_train
                .vehicles
                .iter()
                .enumerate()
                .flat_map(|(vehicle_index, vehicle)| {
                    vehicle.shape.axle_distances().map(move |_| vehicle_index)
                })
                .nth(axle);
            if let Some((vehicle_index, place)) = vehicle_of_axle.zip(self.world.track.node(node)) {
                self.news.axle_crossings.push(AxleCrossing {
                    train,
                    vehicle_index,
                    node,
                    position: place.position,
                    is_switch: place.is_switch,
                    speed: crossing_train.vehicles[vehicle_index].speed.abs(),
                });
            }
        }
    }

    /// From 0, set for the main track, to 1, for the diverging one.
    pub fn switch_position(&self, node: NodeId) -> f64 {
        match self.world.signalling.switch_position(node) {
            Some(state) => state.diverging_share(),
            None => f64::from(self.diverging_switches.contains(&node)),
        }
    }

    /// Empty, so silent, for a train whose vehicles were not labelled.
    pub fn sound_set(&self, placed: &PlacedVehicle) -> &str {
        self.label(placed)
            .map_or("", |label| label.files.sound_set.as_str())
    }

    fn label(&self, placed: &PlacedVehicle) -> Option<&VehicleLabel> {
        self.vehicle_labels
            .get(&placed.train)?
            .get(placed.vehicle_index)
    }

    /// Of the leading vehicle of the player's train.
    pub fn leading_files(&self) -> Option<&VehicleFiles> {
        Some(&self.leading_label()?.files)
    }

    /// Why a simulation of the player's train was stopped: that of the leading vehicle, or else the
    /// first one, with the name of its vehicle.
    pub fn failure_message(&self) -> Option<String> {
        let train = self.player_train()?;
        let leading_index = train.leading_vehicle_index();
        let (index, failure) = std::iter::once(leading_index)
            .chain(0..train.vehicles.len())
            .find_map(|index| {
                let failure = train.vehicles[index].systems.failure()?;
                Some((index, failure))
            })?;
        let mut message = format!("Simulation stopped: {failure}");
        if index != leading_index
            && let Some(name) = self.vehicle_names().nth(index)
        {
            message = format!("{message} ({name})");
        }
        Some(message)
    }

    /// Of the vehicles of the player's train, from the front.
    pub fn vehicle_names(&self) -> impl Iterator<Item = &str> {
        self.player_labels()
            .into_iter()
            .flatten()
            .map(|label| label.name.as_str())
    }

    pub fn take_news(&mut self) -> SimulationNews {
        std::mem::take(&mut self.news)
    }

    /// Since the start of the trip.
    pub fn elapsed_seconds(&self) -> f64 {
        self.world.elapsed_seconds()
    }

    /// Smoother than `elapsed_seconds`, which moves one step at a time.
    pub fn displayed_seconds(&self) -> f64 {
        self.elapsed_seconds() + self.remaining_seconds
    }

    /// Of the image between the last two steps, from 0 to 1.
    pub fn step_progress(&self) -> f64 {
        self.remaining_seconds / STEP_SECONDS
    }

    /// The limit of the line under the train, or that of the train itself.
    pub fn speed_limit(&self) -> Option<f64> {
        let (train, trip) = (self.player_train()?, self.trip()?);
        let line_limit = trip.speed_limit(train.rear_distance(), train.front_distance());
        [line_limit, self.maximum_speed_kilometres_per_hour]
            .into_iter()
            .flatten()
            .min_by(f64::total_cmp)
    }

    /// Only for a train that stands still at one of its stops.
    pub fn assess_stop(&self) -> Option<StopAssessment> {
        let (train, trip) = (self.player_train()?, self.trip()?);
        if train.speed() != 0.0 {
            return None;
        }
        trip.assess_stop(train.rear_distance(), train.front_distance())
    }

    /// Of a full service braking started now, on the gradient under the front of the train.
    pub fn stopping_distance(&self) -> f64 {
        let Some(train) = self.player_train() else {
            return 0.0;
        };
        let speed = train.speed().abs();
        let gradient = train
            .travel_path()
            .gradient_at(&self.world.track, train.front_distance());
        let ServiceBraking {
            deceleration,
            delay_seconds,
        } = self.service_braking;
        let slowest_deceleration = 0.1 * deceleration;
        // At half the speed, for the average grip of the whole stop.
        let grip = adhesion_at(self.world.rail_adhesion, speed / 2.0);
        let deceleration = deceleration.min(GRAVITY * grip);
        let deceleration = (deceleration + GRAVITY * gradient).max(slowest_deceleration);
        speed * delay_seconds + speed.powi(2) / (2.0 * deceleration)
    }

    /// From a place to the nearest end of a train, in metres.
    pub fn distance_to_train(&self, train: &Train, place: DVec3) -> f64 {
        let (Some(first), Some(last)) = (train.vehicles.first(), train.vehicles.last()) else {
            return f64::INFINITY;
        };
        let progress = self.step_progress();
        let [front, rear] = [
            first.interpolated_front_distance(progress),
            last.interpolated_front_distance(progress) - last.shape.length,
        ]
        .map(|distance| {
            let pose = train.body_path().pose_at(&self.world.track, distance);
            pose.position.distance(place)
        });
        front.min(rear)
    }

    /// Between the last two steps, so that movement stays smooth at any frame rate. The player's
    /// train comes first, wherever it is. The others only when near the viewer.
    pub fn place_vehicles(&self, viewer: DVec3) -> Vec<PlacedVehicle> {
        let progress = self.step_progress();
        let mut placed_vehicles = Vec::new();
        let player_train = self
            .player_train_id
            .and_then(|id| self.world.trains.get_key_value(&id));
        let other_trains = self.world.trains.iter().filter(|&(&id, train)| {
            Some(id) != self.player_train_id
                && self.distance_to_train(train, viewer) <= DRAWN_TRAIN_DISTANCE
        });
        for (&train_id, train) in player_train.into_iter().chain(other_trains) {
            for (vehicle_index, vehicle) in train.vehicles.iter().enumerate() {
                let front_distance = vehicle.interpolated_front_distance(progress);
                placed_vehicles.push(PlacedVehicle {
                    train: train_id,
                    vehicle_index,
                    front_distance,
                    placement: vehicle.shape.place(
                        &self.world.track,
                        train.body_path(),
                        front_distance,
                    ),
                });
            }
        }
        placed_vehicles
    }

    /// `sky_openness` goes from 0, deep in a tunnel, to 1, under the open sky.
    pub fn add_instances(
        &self,
        placed_vehicles: &[PlacedVehicle],
        is_cab_view: bool,
        darkness: Darkness,
        sky_openness: impl Fn(DVec3) -> f64,
        instances: &mut Vec<ModelInstance>,
        lamps: &mut Vec<Lamp>,
    ) {
        let progress = self.step_progress();
        let mut poses = Vec::new();
        for placed in placed_vehicles {
            let vehicle_index = placed.vehicle_index;
            let Some(rig) = self.label(placed).and_then(|label| label.rig.as_ref()) else {
                continue;
            };
            let train = &self.world.trains[&placed.train];
            let is_leading_vehicle = Some(placed.train) == self.player_train_id
                && vehicle_index == train.leading_vehicle_index();
            let hidden_nodes = if is_cab_view && is_leading_vehicle {
                self.hidden_in_cab_view.as_slice()
            } else {
                &[]
            };
            let motion = VehicleMotion {
                placement: &placed.placement,
                front_distance: placed.front_distance,
                parts: train.vehicles[vehicle_index]
                    .moving_parts
                    .interpolated(progress),
                vehicle: Some(&train.vehicles[vehicle_index]),
            };
            let vehicle = &train.vehicles[vehicle_index];
            let reverser = train.controls().reverser;
            let are_headlights_lit = vehicle.flag(values::HEADLIGHTS_LIT);
            let end_light = |end| {
                let is_end_of_train = match end {
                    VehicleEnd::Front => vehicle_index == 0,
                    VehicleEnd::Rear => vehicle_index == train.vehicles.len() - 1,
                };
                if is_end_of_train {
                    light_at_end(are_headlights_lit, reverser, train.leading_end(), end)
                } else {
                    EndLight::Off
                }
            };
            let is_saloon_lit = vehicle.flag(values::SALOON_LIT);
            for mut node in rig.place(&motion, end_light, &mut poses) {
                // Also when the cab view hides the node.
                if let Some(end) = &node.end {
                    match end.light {
                        EndLight::Off => {}
                        EndLight::Headlights => {
                            let openness = sky_openness(end.pose.position) as f32;
                            add_headlights(&end.pose, darkness.around(openness), lamps);
                        }
                        EndLight::TailLights => add_tail_lights(&end.pose, darkness, lamps),
                    }
                }
                if hidden_nodes.get(node.index) == Some(&true) {
                    continue;
                }
                let saloon_light = SaloonLight::new(
                    is_saloon_lit,
                    darkness,
                    sky_openness(node.pose.position) as f32,
                );
                if let Some(saloon) = &node.saloon {
                    if is_saloon_lit {
                        add_window_lights(saloon, darkness, lamps);
                    }
                    let light = rig.saloon_light;
                    node.lamps
                        .extend(light.map(|material| (material, saloon_light.luminance)));
                }
                let interior = (saloon_light.illuminance > 0.0).then(|| {
                    (
                        Arc::clone(&rig.interior_materials),
                        saloon_light.illuminance,
                    )
                });
                instances.push(ModelInstance {
                    instance_id: self.instance_id(placed.train, vehicle_index, node.index),
                    model: rig.model,
                    node: Some(node.drawn_node),
                    position: node.pose.position,
                    orientation: node.pose.orientation.as_quat(),
                    scale: Vec3::ONE,
                    light: InstanceLight {
                        lamps: node.lamps,
                        interior,
                        ..Default::default()
                    },
                });
            }
        }
    }

    pub fn cab_instance_id(&self, node_index: usize) -> u64 {
        let train = self.player_train_id.unwrap_or(TrainId(0));
        self.instance_id(train, CAB_VEHICLE_INDEX, node_index)
    }

    /// The same for a given part from one frame to the next, and never that of an earlier train.
    fn instance_id(&self, train: TrainId, vehicle_index: usize, part_index: usize) -> u64 {
        (u64::from(self.placed_train_count) << 48)
            | (u64::from(train.0) << 32)
            | ((vehicle_index as u64) << 16)
            | part_index as u64
    }
}

impl ServiceBraking {
    fn of(train: &Train) -> Self {
        let mut force = 0.0;
        let mut moving_mass = 0.0;
        let mut delay_seconds: f64 = 0.0;
        for vehicle in &train.vehicles {
            let brake = vehicle.systems.declaration().service_brake;
            moving_mass += vehicle.moving_mass();
            force += brake.force_newtons;
            delay_seconds = delay_seconds.max(brake.delay_seconds);
        }
        Self {
            deceleration: (force / moving_mass).max(0.01),
            delay_seconds,
        }
    }
}

fn label_vehicles(
    loaded_models: &HashMap<String, LoadedModel>,
    vehicles: &[LoadedVehicle],
) -> Vec<VehicleLabel> {
    let mut rigs: BTreeMap<&str, Option<Arc<VehicleRig>>> = BTreeMap::new();
    vehicles
        .iter()
        .map(
            |LoadedVehicle {
                 folder,
                 file,
                 files,
             }| {
                let rig = rigs.entry(folder).or_insert_with(|| {
                    let (id, model) = loaded_models.get(&files.model_name)?;
                    Some(Arc::new(VehicleRig::new(folder, file, *id, model)))
                });
                VehicleLabel {
                    name: file.name.clone(),
                    files: files.clone(),
                    rig: rig.clone(),
                    cab_glass: CabGlass::of(file),
                }
            },
        )
        .collect()
}

fn standing_start(state: StartState, handling: Handling) -> TrainStart {
    TrainStart {
        driven_by: DrivenBy::Player,
        state,
        handling,
        speed: 0.0,
        is_service_brake_applied: true,
    }
}

/// White towards the way the train is set to go, red on the other side.
fn light_at_end(
    are_headlights_lit: bool,
    reverser: Reverser,
    leading_end: VehicleEnd,
    end: VehicleEnd,
) -> EndLight {
    if !are_headlights_lit {
        EndLight::Off
    } else if (end == leading_end) != (reverser == Reverser::Reverse) {
        EndLight::Headlights
    } else {
        EndLight::TailLights
    }
}

/// Nothing when the track has no signals. Without its rules, a train runs as if there were none.
// shortcut: every route is French, until the file of a route names its country.
fn signalling_rules(track: &Track) -> Option<SignallingFile> {
    if track.signals().is_empty() {
        return None;
    }
    read_file(Path::new("content/signalling/france.ron"))
        .inspect_err(|error| log::error!("the signals stay dark: {error:#}"))
        .ok()
}

fn diverging_switches(track: &Track, path: &TrackPath) -> HashSet<NodeId> {
    let segments: Vec<SegmentId> = path.segments().map(|step| step.segment).collect();
    let is_taken = |stem: SegmentEnd, diverging: SegmentEnd| {
        let [stem, diverging] = [stem, diverging]
            .map(|(SegmentEnd::Start(segment) | SegmentEnd::End(segment))| segment);
        segments
            .windows(2)
            .any(|pair| pair == [stem, diverging] || pair == [diverging, stem])
    };
    let switches = track.switches().iter();
    switches
        .filter(|node| {
            matches!(node.kind, NodeKind::Switch { stem, diverging, .. } if is_taken(stem, diverging))
        })
        .map(|node| node.id)
        .collect()
}

pub fn model_path(model: &str) -> PathBuf {
    Path::new("content-packs").join(model).join("model.glb")
}

/// The slowest vehicle sets the speed of its train.
pub fn maximum_speed(vehicles: &[LoadedVehicle]) -> Option<f64> {
    vehicles
        .iter()
        .filter_map(|vehicle| vehicle.file.maximum_speed_kilometres_per_hour)
        .min_by(f64::total_cmp)
}

/// Of a vehicle, with what its animations need.
pub type LoadedModel = (ModelId, Arc<ModelSummary>);

/// Any thread can do it.
pub fn read_vehicle_model(
    files: &VehicleFiles,
    models: &mut impl ModelSink,
) -> Option<LoadedModel> {
    let name = &files.model_name;
    read_model_file(name, &files.model)
        .and_then(|data| {
            let summary = Arc::clone(&data.summary);
            Ok((models.add(data)?, summary))
        })
        .inspect_err(|error| {
            log::warn!("vehicles stay invisible without their model {name}: {error:#}");
        })
        .ok()
}

pub fn load_track(route_directory: &Path) -> anyhow::Result<(TrackFile, Track)> {
    let path = route_directory.join("track.ron");
    let file: TrackFile = read_file(&path)?;
    let track = Track::new(&file).with_context(|| format!("invalid file {}", path.display()))?;
    Ok((file, track))
}

/// Folders and files of `content` are named by content files and by the control API.
pub fn ensure_content_name(name: &str) -> anyhow::Result<()> {
    ensure!(
        !name.is_empty()
            && name
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_'),
        "{name:?}: expected lowercase letters, digits and underscores"
    );
    Ok(())
}

/// One file per vehicle, in order. Each file is read once. A train folder, given with its name, has
/// its own vehicles, before those of `content`.
pub fn load_vehicles<'a>(
    names: impl IntoIterator<Item = &'a str>,
    train_folder: Option<(&str, &TrainFile)>,
) -> anyhow::Result<Vec<LoadedVehicle>> {
    let mut read_vehicles: BTreeMap<&str, LoadedVehicle> = BTreeMap::new();
    let mut vehicles = Vec::new();
    for name in names {
        if let Some(vehicle) = read_vehicles.get(name) {
            vehicles.push(vehicle.clone());
            continue;
        }
        ensure_content_name(name).context("vehicle")?;
        let own_vehicle =
            train_folder.and_then(|(folder, train)| Some((folder, train.vehicles.get(name)?)));
        let vehicle = match own_vehicle {
            Some((folder, file)) => LoadedVehicle {
                folder: name.to_owned(),
                file: file.clone(),
                files: VehicleFiles::of_train_folder(folder, &file.shape.model),
            },
            None => {
                let path = Path::new("content/vehicles").join(name).join("vehicle.ron");
                let file: VehicleFile =
                    read_file(&path).with_context(|| format!("vehicle {name}"))?;
                LoadedVehicle {
                    folder: name.to_owned(),
                    files: VehicleFiles::of_content(name, &file.shape.model),
                    file,
                }
            }
        };
        vehicles.push(vehicle.clone());
        read_vehicles.insert(name, vehicle);
    }
    Ok(vehicles)
}

impl VehicleFiles {
    fn of_content(vehicle: &str, model: &str) -> Self {
        Self {
            model_name: model.to_owned(),
            model: model_path(model),
            cab_name: model.to_owned(),
            cab_folder: Path::new("content-packs").join(model),
            sound_set: vehicle.to_owned(),
            simulation: None,
        }
    }

    /// `folder` and `model` are plain names, so that no path leaves the folder.
    fn of_train_folder(folder: &str, model: &str) -> Self {
        let train = format!("{TRAINS_FOLDER}/{folder}");
        let directory = Path::new(TRAINS_FOLDER).join(folder);
        let simulation = directory.join("simulation.wasm");
        Self {
            model_name: format!("{train}/{model}"),
            model: directory.join(format!("{model}.glb")),
            cab_name: train.clone(),
            simulation: simulation.is_file().then_some(simulation),
            cab_folder: directory,
            sound_set: train,
        }
    }
}

/// Through the middle of each segment, starting in whichever direction leads to the others.
fn find_path(track: &Track, segments: &[u32]) -> anyhow::Result<TrackPath> {
    let positions = segments
        .iter()
        .map(|&number| {
            let segment = SegmentId(number);
            let length = track
                .segment(segment)
                .with_context(|| format!("segment {number} does not exist"))?
                .length();
            Ok(TrackPosition {
                segment,
                distance: length / 2.0,
            })
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    let (&origin, destinations) = positions
        .split_first()
        .context("segments: expected at least one")?;
    TrackPath::find(track, origin, Direction::Forward, destinations)
        .or_else(|_| TrackPath::find(track, origin, Direction::Backward, destinations))
}

/// The driving orders are left out: the train moves them to follow another cab or the easy handling.
fn list_breakers(train: &Train) -> Vec<Breaker> {
    let is_breaker = |control: &ControlDeclaration| {
        matches!(&control.kind, ControlKind::Switch { positions }
            if positions.iter().map(String::as_str).eq(["open", "closed"]))
            && !is_common_cab_control(&control.name)
    };
    let mut breakers = Vec::new();
    for (vehicle, systems) in train
        .vehicles
        .iter()
        .map(|vehicle| &vehicle.systems)
        .enumerate()
    {
        for (control, declared) in systems.declaration().controls.iter().enumerate() {
            if is_breaker(declared) {
                breakers.push(Breaker {
                    vehicle,
                    control,
                    is_tripped: false,
                    was_closed: false,
                });
            }
        }
    }
    breakers
}

/// The driving controls that every cab has.
pub fn is_common_cab_control(name: &str) -> bool {
    [
        control_names::POWER,
        control_names::AIR_BRAKE,
        control_names::DIRECTION,
        control_names::PANTOGRAPH,
        control_names::LINE_BREAKER,
        control_names::HORN,
        control_names::HEADLIGHTS,
        control_names::WIPERS,
        control_names::CAB_LIGHT,
        control_names::ACKNOWLEDGE,
        control_names::PASS_CLOSED_SIGNAL,
        control_names::DOORS_LEFT,
        control_names::DOORS_RIGHT,
        control_names::VIGILANCE,
        control_names::SANDING,
    ]
    .contains(&name)
}
