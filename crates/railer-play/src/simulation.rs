//! Runs the simulation at its fixed step, and turns its trains into model instances.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, bail, ensure};
use glam::{DVec3, Vec3};
use railer_sim::area::Area;
use railer_sim::contracts::{ContractBook, ContractId, ContractKind, ContractOffer};
use railer_sim::day_traffic::{DayTraffic, TrainMaker};
use railer_sim::economy::Supply;
use railer_sim::format::read_file;
use railer_sim::format::route_files::read_track;
use railer_sim::format::services::ServicesFile;
use railer_sim::format::signalling::SignallingFile;
use railer_sim::format::track::{
    NodeId, NodeKind, PlatformId, SegmentEnd, SegmentId, SignKind, SignalId, SignalKind,
    SignalMount, TrackFile,
};
use railer_sim::format::train::TrainFile;
use railer_sim::format::vehicle::{VehicleEnd, VehicleFile};
use railer_sim::format::yard::{Siding, StandingTrainEntry, YardFile};
use railer_sim::load_condition::ConditionLoss;
use railer_sim::mission::{
    FinishedMission, MissionBook, MissionId, MissionKind, MissionOffer, MissionWay, way_of,
};
use railer_sim::next_trip::PlannedTrip;
use railer_sim::route_choice::RouteAnswer;
use railer_sim::signals::{Signalling, SwitchPosition};
use railer_sim::track::{Direction, Path as TrackPath, Track, TrackPose, TrackPosition};
use railer_sim::traffic::TrainWait;
use railer_sim::train::{
    BrakeHandle, DrivenBy, Reverser, SavedTrain, Start, StartState, Train, TrainId, TrainStart,
    Vehicle, VehicleId, VehiclePlacement,
};
use railer_sim::trip::{PlatformCall, ShuntingPlace, StopAssessment, Trip};
use railer_sim::world::{Event, STEP_SECONDS, World, adhesion_at};
use railer_train::names::pipes::RELEASED_PIPE_BAR;
use railer_train::names::{controls as control_names, values};
use railer_train::{ControlDeclaration, ControlKind, Handling};
use serde::{Deserialize, Serialize};

use crate::background::Background;
use crate::catalogue::TRAINS_FOLDER;
use crate::passengers::{Passengers, Surroundings};
use crate::road_traffic::RoadCars;
use crate::safety_watch::SafetyWatch;
use crate::saves::{SavedFleet, SavedSimulation, VehicleRef};
use crate::train_modules;
use crate::yard_staff::YardStaff;
use railer_renderer::night::{
    Darkness, SaloonLight, add_headlights, add_tail_lights, add_window_lights,
};
use railer_renderer::rain::{CabGlass, RailSurface};
use railer_renderer::scene::{InstanceLight, Lamp, ModelId, ModelInstance, PersonInstance};
use railer_renderer::vehicle_animation::{EndLight, VehicleMotion, VehicleRig};
use railer_renderer::weather::WeatherConditions;
use railer_renderer::{ModelSink, ModelSummary, Renderer, read_model_file};

/// Metres that the viewer may go during a pause before other people come around, then other cars, which all
/// change at once.
const SETTLED_RANGES: [f64; 2] = [100.0, 500.0];
/// After a long pause the simulation slows down rather than trying to catch up at once.
const MAXIMUM_STEPS_PER_FRAME: u32 = 20;
/// Simulated seconds per real second.
const FAST_FORWARD_SPEED: f64 = 60.0;
/// Of computing in one frame, so that the screen stays smooth.
const FAST_FORWARD_FRAME_BUDGET: Duration = Duration::from_millis(10);
const FAST_FORWARD_STEPS_BETWEEN_CHECKS: u32 = 20;
const SECONDS_BEFORE_DEPARTURE: f64 = 120.0;
/// Simulated, during which a loss of the condition is shown.
const RECENT_LOSS_SECONDS: f64 = 8.0;
const STOP_REASON_DURATION: Duration = Duration::from_secs(3);
/// Metres per second under which a train stands.
const STANDING_SPEED: f64 = 0.05;
const HOLDING_CYLINDER_BAR: f64 = 0.3;
/// In place of the number of a vehicle, in the identifiers of the instances of the cab.
const CAB_VEHICLE_INDEX: usize = 0xFFFF;
/// Metres from the viewer to the nearest end of a train, beyond which it is not placed.
const DRAWN_TRAIN_DISTANCE: f64 = 4_000.0;
/// Below the numbers of the day traffic, and out of reach of that of the player.
const FIRST_STANDING_TRAIN_NUMBER: u32 = 500;
/// Parts cut off take the free numbers between the standing trains and this one.
const END_OF_STANDING_TRAIN_NUMBERS: u32 = 1000;
/// Metres of track kept past each end of the segment of a standing train, so that it can be pushed.
const STANDING_PATH_MARGIN: f64 = 100.0;
/// Metres before the end of a shunting trip, from which a train that stands has arrived.
const SHUNTING_ARRIVAL_DISTANCE: f64 = 20.0;
/// Name of the end of a trip outside any siding.
pub const CHOSEN_POINT: &str = "the chosen point";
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

/// What the cab model tells about its vehicle.
struct CabModelFacts {
    /// For the front end.
    hidden_node_names: Vec<String>,
    /// A cab in the middle with a post on each side: it never turns around.
    has_rear_post: bool,
}

struct VehicleLabel {
    folder: String,
    name: String,
    maximum_speed_kilometres_per_hour: Option<f64>,
    files: VehicleFiles,
    /// Shared by the vehicles of the same folder. Missing when the model is.
    rig: Option<Arc<VehicleRig>>,
    cab_glass: Option<CabGlass>,
    rear_cab_glass: Option<CabGlass>,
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
    /// Where the buffers of the player's train met those of another one.
    pub coupling_place: Option<DVec3>,
}

/// A siding of the route, as the control API lists it.
pub struct SidingState<'a> {
    pub name: &'a str,
    pub what_stands_there: String,
    /// Straight from the front of the player's train, in metres.
    pub straight_distance: f64,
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

/// What fast forward compares with, to know when to stop.
struct FastForward {
    could_depart: bool,
    /// The next signal, while it shows a stop.
    closed_signal: Option<SignalId>,
    finished_mission_count: usize,
    had_safety_stop: bool,
    /// As the last steps left them: any later change is the player's. Missing before the first ones.
    control_positions: Option<Vec<f64>>,
}

pub struct Simulation {
    pub world: World,
    pub rails: RailSurface,
    /// Through the control API. Menus pause the game on their own.
    pub is_paused: bool,
    /// Of the simulated time against the real one, from the debug panel.
    pub time_speed: f64,
    /// The train that the player drives, if any.
    player_train_id: Option<TrainId>,
    /// The world of a company, where trains are also lent.
    pub is_company: bool,
    /// The player's train goes away once its service is over.
    is_train_lent: bool,
    /// Of the route: its sidings and what stands there.
    yard: Option<YardFile>,
    /// In free driving, what the player does and has done in this world.
    pub missions: MissionBook,
    /// The same for a company.
    pub contracts: ContractBook,
    /// Of the route, for the passenger contracts of a company.
    services: Option<ServicesFile>,
    /// Around the viewer, on the platforms and in the trains.
    pub passengers: Background<Passengers>,
    pub yard_staff: YardStaff,
    /// Where the viewer was when people, then cars last came, and the seconds of the world.
    settled_at: [Option<(DVec3, f64)>; 2],
    pub road_cars: RoadCars,
    /// Those that a company bought.
    pub owned_vehicles: Vec<VehicleId>,
    /// `Mission::run_count` as last seen.
    mission_run_count: u32,
    /// In `missions.done`: the reports still to show, the oldest first.
    due_reports: VecDeque<usize>,
    is_cab_changed_by_mission: bool,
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
    /// Missing until the cab model is loaded.
    cab_model: Option<CabModelFacts>,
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
    /// The trip seen the other way, while the train is pushed back. See `running_ahead.rs`.
    pub(crate) backward_trip: Option<Trip>,
    /// Time not simulated yet, always shorter than a step after `advance`.
    remaining_seconds: f64,
    fast_forward: Option<FastForward>,
    /// Why fast forward last stopped by itself, and when in real time.
    fast_forward_stop: Option<(&'static str, Instant)>,
}

impl Simulation {
    pub fn new(track: Track) -> Self {
        Self {
            world: World::new(track),
            rails: RailSurface::new(&WeatherConditions::default()),
            is_paused: false,
            time_speed: 1.0,
            player_train_id: None,
            is_company: false,
            is_train_lent: false,
            yard: None,
            missions: MissionBook::default(),
            contracts: ContractBook::default(),
            services: None,
            passengers: Background::new(Passengers::default()),
            yard_staff: YardStaff::default(),
            settled_at: [None; 2],
            road_cars: RoadCars::default(),
            owned_vehicles: Vec::new(),
            mission_run_count: 0,
            due_reports: VecDeque::new(),
            is_cab_changed_by_mission: false,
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
            cab_model: None,
            news: SimulationNews::default(),
            placed_train_count: 0,
            breakers: Vec::new(),
            last_control_error: None,
            is_failure_logged: false,
            trip_count: 0,
            diverging_switches: HashSet::new(),
            backward_trip: None,
            remaining_seconds: 0.0,
            fast_forward: None,
            fast_forward_stop: None,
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
        self.fast_forward = None;
        self.fast_forward_stop = None;
        self.is_train_lent = false;
        if let Some(id) = self.player_train_id.take() {
            self.world.traffic.kept_trains.remove(&id);
            self.world.remove_train(id);
            self.vehicle_labels.remove(&id);
        }
    }

    /// Those that stand included: the route is left.
    pub fn remove_all_trains(&mut self) {
        self.stop_traffic();
        self.remove_player_train();
        let standing: Vec<TrainId> = self.world.every_train().map(|(id, _)| id).collect();
        for id in standing {
            self.world.remove_train(id);
        }
        self.vehicle_labels.clear();
        self.yard = None;
        self.restart_yard_staff();
        self.services = None;
        self.owned_vehicles.clear();
        self.forget_missions();
    }

    /// Once the trip of the player has started, before the traffic. Every model of the consists must
    /// be there already.
    pub fn place_standing_trains(
        &mut self,
        yard: &YardFile,
        consists: &BTreeMap<String, Vec<LoadedVehicle>>,
    ) {
        self.yard = Some(yard.clone());
        let mut taken_places = Vec::new();
        for (number, entry) in (FIRST_STANDING_TRAIN_NUMBER..).zip(&yard.standing_trains) {
            let driver = (DrivenBy::Ai, Handling::Easy);
            match self.make_standing_train(yard, entry, consists, &mut taken_places, driver) {
                Ok((train, labels)) => {
                    let id = TrainId(number);
                    self.vehicle_labels.insert(id, labels);
                    self.world.add_standing_train(id, train);
                }
                Err(error) => log::error!("no standing train {:?}: {error:#}", entry.train),
            }
        }
    }

    fn make_standing_train(
        &self,
        yard: &YardFile,
        entry: &StandingTrainEntry,
        consists: &BTreeMap<String, Vec<LoadedVehicle>>,
        taken_places: &mut Vec<(SegmentId, f64, f64)>,
        // Who will drive it, one day.
        (driven_by, handling): (DrivenBy, Handling),
    ) -> anyhow::Result<(Train, Vec<VehicleLabel>)> {
        let siding = yard
            .sidings
            .iter()
            .find(|siding| siding.id == entry.siding)
            .context("its siding does not exist")?;
        let vehicles = consists
            .get(&entry.train)
            .context("its consist was not read")?;
        let files: Vec<&VehicleFile> = vehicles.iter().map(|vehicle| &vehicle.file).collect();
        let length: f64 = files.iter().map(|file| file.shape.length).sum();
        let start_distance = siding.start_distance + entry.distance;
        let end_distance = start_distance + length;
        ensure!(
            end_distance <= siding.end_distance,
            "its {length} m do not fit in siding {:?}",
            siding.name
        );
        ensure!(
            !taken_places.iter().any(|&(segment, start, end)| {
                segment == siding.segment && start_distance < end && start < end_distance
            }),
            "another one already stands there, in siding {:?}",
            siding.name
        );

        let track = &self.world.network;
        let direction = if entry.is_forward {
            Direction::Forward
        } else {
            Direction::Backward
        };
        let origin = TrackPosition {
            segment: siding.segment,
            distance: start_distance,
        };
        let mut path = TrackPath::find(track, origin, direction, &[])?;
        // The path is the segment alone for now.
        let front_distance = if entry.is_forward {
            end_distance
        } else {
            path.length() - start_distance
        };
        let front_distance = front_distance + path.extend_behind(track, STANDING_PATH_MARGIN);
        path.extend_ahead(track, STANDING_PATH_MARGIN);
        let start = TrainStart {
            driven_by,
            state: StartState::Ready,
            handling,
            speed: 0.0,
            is_service_brake_applied: true,
        };
        let train = Train::with_simulations(
            path,
            front_distance,
            &files,
            &start,
            &|index, start: &Start| train_modules::create(&vehicles[index], start),
        )?;
        taken_places.push((siding.segment, start_distance, end_distance));
        Ok((train, label_vehicles(&self.loaded_models, vehicles)))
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
        let trains = &self.world.trains;
        self.vehicle_labels.retain(|id, _| trains.contains_key(id));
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
        while self.world.train(TrainId(number)).is_some() {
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
        self.interrupt_fast_forward("Cab changed");
        self.follow_active_cab();
        Ok(())
    }

    /// The train that `couple` would accept now.
    pub fn coupling_candidate(&self) -> Option<TrainId> {
        self.world.coupling_candidate(self.player_train_id?)
    }

    /// Whether the train that `couple` would take is at the leading end.
    pub fn is_touching_ahead(&self) -> bool {
        let candidate = self.coupling_candidate();
        let other = candidate.and_then(|id| self.world.trains.get(&id));
        let Some((train, other)) = self.player_train().zip(other) else {
            return false;
        };
        let (leading, trailing) = self.buffer_positions(train);
        self.distance_to_train(other, leading) < self.distance_to_train(other, trailing)
    }

    /// The end of the first train that is the closest to the other one.
    fn meeting_place(&self, id: TrainId, other: TrainId) -> Option<DVec3> {
        let other = self.world.trains.get(&other)?;
        let (leading, trailing) = self.buffer_positions(self.world.trains.get(&id)?);
        let is_leading =
            self.distance_to_train(other, leading) < self.distance_to_train(other, trailing);
        Some(if is_leading { leading } else { trailing })
    }

    /// Of the leading end, then of the other one.
    fn buffer_positions(&self, train: &Train) -> (DVec3, DVec3) {
        let first = &train.vehicles[0];
        let last = &train.vehicles[train.vehicles.len() - 1];
        let [front, rear] = [
            first.front_distance,
            last.front_distance - last.shape.length,
        ]
        .map(|distance| {
            train
                .body_path()
                .pose_at(&self.world.track, distance)
                .position
        });
        match train.leading_end() {
            VehicleEnd::Front => (front, rear),
            VehicleEnd::Rear => (rear, front),
        }
    }

    /// The trip ends. The error is for the player.
    pub fn couple(&mut self) -> anyhow::Result<()> {
        ensure!(!self.is_train_lent, "This train is not yours");
        let id = self.player_train_id.context("there is no train to drive")?;
        // Without a candidate, the nearest one gives the reason of the refusal.
        let other = self
            .coupling_candidate()
            .or_else(|| {
                let (leading, _) = self.buffer_positions(self.player_train()?);
                self.world
                    .trains
                    .iter()
                    .filter(|(_, train)| !train.has_driver())
                    .map(|(&other, train)| (self.distance_to_train(train, leading), other))
                    .min_by(|first, second| first.0.total_cmp(&second.0))
                    .map(|(_, other)| other)
            })
            .context("there is no train close enough to couple")?;
        let place = self.meeting_place(id, other);
        self.change_consist(&[id, other], &[id], |world| world.couple(id, other))?;
        self.news.coupling_place = place;
        self.interrupt_fast_forward("Train changed");
        Ok(())
    }

    /// Cuts after this vehicle, counted from the front. The trip ends. The error is for the player.
    pub fn uncouple(&mut self, after_vehicle: usize) -> anyhow::Result<()> {
        ensure!(!self.is_train_lent, "This train is not yours");
        let id = self.player_train_id.context("there is no train to drive")?;
        let new_id = (FIRST_STANDING_TRAIN_NUMBER..END_OF_STANDING_TRAIN_NUMBERS)
            .map(TrainId)
            .find(|new_id| self.world.train(*new_id).is_none())
            .context("there are too many trains to cut one more")?;
        self.change_consist(&[id], &[id, new_id], |world| {
            world.uncouple(id, after_vehicle, new_id)
        })
    }

    /// Couples or cuts the player's train, then makes what is known by vehicle number follow.
    fn change_consist(
        &mut self,
        ids_before: &[TrainId],
        ids_after: &[TrainId],
        change: impl FnOnce(&mut World) -> anyhow::Result<()>,
    ) -> anyhow::Result<()> {
        self.release_buttons();
        // No vehicle moves, but a train may be turned round: each is known again by where it is.
        let places: Vec<DVec3> = ids_before
            .iter()
            .flat_map(|&id| self.vehicle_middles(id))
            .collect();
        let player_middles = self
            .player_train_id
            .map_or_else(Vec::new, |id| self.vehicle_middles(id));
        let tripped: Vec<(DVec3, usize)> = self
            .breakers
            .iter()
            .filter(|breaker| breaker.is_tripped)
            .map(|breaker| (player_middles[breaker.vehicle], breaker.control))
            .collect();
        change(&mut self.world)?;

        let labels = ids_before
            .iter()
            .filter_map(|id| self.vehicle_labels.remove(id))
            .flatten();
        let mut known_places: Vec<(DVec3, VehicleLabel)> = places.into_iter().zip(labels).collect();
        for &id in ids_after {
            let labels = self
                .vehicle_middles(id)
                .into_iter()
                .filter_map(|middle| {
                    let distance = |index: &usize| known_places[*index].0.distance_squared(middle);
                    let nearest = (0..known_places.len())
                        .min_by(|first, second| distance(first).total_cmp(&distance(second)))?;
                    Some(known_places.swap_remove(nearest).1)
                })
                .collect();
            self.vehicle_labels.insert(id, labels);
        }

        self.maximum_speed_kilometres_per_hour = self.slowest_maximum_speed();
        if let Some(braking) = self.player_train().map(ServiceBraking::of) {
            self.service_braking = braking;
        }
        // Instances and panels are known by vehicle number too.
        self.placed_train_count = self.placed_train_count.wrapping_add(1);
        self.follow_active_cab();
        let player_middles = self
            .player_train_id
            .map_or_else(Vec::new, |id| self.vehicle_middles(id));
        for breaker in &mut self.breakers {
            breaker.is_tripped = tripped.iter().any(|&(middle, control)| {
                control == breaker.control && middle.distance(player_middles[breaker.vehicle]) < 1.0
            });
        }
        Ok(())
    }

    fn slowest_maximum_speed(&self) -> Option<f64> {
        self.player_labels()
            .into_iter()
            .flatten()
            .filter_map(|label| label.maximum_speed_kilometres_per_hour)
            .min_by(f64::total_cmp)
    }

    /// Everything that `resume` needs. Changes nothing.
    pub fn save_state(&self) -> anyhow::Result<SavedSimulation> {
        let trains = self
            .vehicle_labels
            .iter()
            .map(|(&id, labels)| {
                let vehicles = labels
                    .iter()
                    .map(|label| VehicleRef::new(&label.folder, &label.files));
                (id, vehicles.collect())
            })
            .collect();
        let consists = self
            .traffic_consists
            .iter()
            .map(|(name, vehicles)| {
                let vehicles = vehicles
                    .iter()
                    .map(|vehicle| VehicleRef::new(&vehicle.folder, &vehicle.files));
                (name.clone(), vehicles.collect())
            })
            .collect();
        Ok(SavedSimulation {
            world: self.world.save(),
            day: self.day_traffic.as_ref().map(DayTraffic::save),
            fleet: SavedFleet { trains, consists },
            player: self.player_train_id,
            is_train_lent: self.is_train_lent,
            handling: self.handling,
            safety_watch: self.safety_watch.clone(),
            tripped_breakers: self
                .breakers
                .iter()
                .filter(|breaker| breaker.is_tripped)
                .map(|breaker| (breaker.vehicle, breaker.control))
                .collect(),
            rails: self.rails,
            missions: postcard::to_allocvec(&self.missions)?,
            contracts: postcard::to_allocvec(&self.contracts)?,
        })
    }

    /// Goes on from a save, on its track and the network that it is a part of. `day` and the vehicles of its trains were read from it
    /// beforehand, and every model of them must be there. Level crossings are left to the caller:
    /// add them, then call `World::restore_level_crossings`.
    #[expect(clippy::too_many_arguments)]
    pub fn resume(
        &mut self,
        saved: SavedSimulation,
        [track, network]: [Arc<Track>; 2],
        day: Option<DayTraffic>,
        yard: Option<YardFile>,
        services: Option<ServicesFile>,
        trains: &BTreeMap<TrainId, Vec<LoadedVehicle>>,
        consists: BTreeMap<String, Vec<LoadedVehicle>>,
    ) -> anyhow::Result<()> {
        let mut warnings = Vec::new();
        let mut restore_train = |id: TrainId, saved: SavedTrain, warnings: &mut Vec<String>| {
            let vehicles = trains.get(&id).context("its vehicles were not read")?;
            let files: Vec<&VehicleFile> = vehicles.iter().map(|vehicle| &vehicle.file).collect();
            Train::from_saved(
                saved,
                &files,
                &|index, start: &Start| train_modules::create(&vehicles[index], start),
                warnings,
            )
        };
        let missions: MissionBook = postcard::from_bytes(&saved.missions)?;
        let contracts: ContractBook = postcard::from_bytes(&saved.contracts)?;
        let rules = signalling_rules(&track);
        let mut world =
            World::from_saved(track, rules, saved.world, &mut restore_train, &mut warnings)?;
        world.network = network;
        ensure!(
            saved
                .player
                .is_none_or(|player| world.trains.contains_key(&player)),
            "the train of the player is not in this save"
        );

        self.world = world;
        self.player_train_id = saved.player;
        self.is_train_lent = saved.is_train_lent;
        self.vehicle_labels = trains
            .iter()
            .map(|(&id, vehicles)| (id, label_vehicles(&self.loaded_models, vehicles)))
            .collect();
        self.day_traffic = day;
        self.traffic_consists = consists;
        self.logged_removal_count = self.world.traffic.removed_trains.len();
        self.yard = yard;
        self.services = services;
        self.contracts = contracts;
        self.owned_vehicles.clear();
        self.mission_run_count = missions
            .current
            .as_ref()
            .map_or(0, |current| current.run_count);
        self.missions = missions;
        self.due_reports.clear();
        self.is_cab_changed_by_mission = false;
        self.rails = saved.rails;
        self.handling = saved.handling;
        self.is_paused = false;
        self.is_failure_logged = false;
        self.remaining_seconds = 0.0;
        self.fast_forward = None;
        self.fast_forward_stop = None;
        self.trip_count = self.trip_count.wrapping_add(1);
        self.placed_train_count = self.placed_train_count.wrapping_add(1);
        self.news = SimulationNews::default();
        self.maximum_speed_kilometres_per_hour = self.slowest_maximum_speed();
        if let Some(braking) = self.player_train().map(ServiceBraking::of) {
            self.service_braking = braking;
        }
        self.diverging_switches = self.trip().map_or_else(HashSet::new, |trip| {
            diverging_switches(&self.world.track, &trip.path)
        });
        self.cab_model = None;
        self.follow_active_cab();
        // After the cab, which forgets them.
        self.safety_watch = saved.safety_watch;
        for breaker in &mut self.breakers {
            let place = (breaker.vehicle, breaker.control);
            breaker.is_tripped = saved.tripped_breakers.contains(&place);
        }
        if !warnings.is_empty() {
            for warning in &warnings {
                log::warn!("{warning}");
            }
            self.last_refusal = Some(warnings.join(", "));
            self.refused_at = Some(Instant::now());
        }
        Ok(())
    }

    /// From the front of the train.
    fn vehicle_middles(&self, id: TrainId) -> Vec<DVec3> {
        self.world.trains.get(&id).map_or_else(Vec::new, |train| {
            train
                .vehicles
                .iter()
                .map(|vehicle| {
                    let distance = vehicle.front_distance - vehicle.shape.length / 2.0;
                    train
                        .body_path()
                        .pose_at(&self.world.track, distance)
                        .position
                })
                .collect()
        })
    }

    /// Whoever holds a button down would let go of another vehicle's.
    fn release_buttons(&mut self) {
        let Some(train) = self.player_train_mut() else {
            return;
        };
        for vehicle in &mut train.vehicles {
            let buttons: Vec<usize> = vehicle
                .systems
                .declaration()
                .controls
                .iter()
                .enumerate()
                .filter(|(_, control)| matches!(control.kind, ControlKind::Button))
                .map(|(index, _)| index)
                .collect();
            for control in buttons {
                if let Err(error) = vehicle.systems.move_control(control, 0.0) {
                    log::warn!("{error:#}");
                }
            }
        }
    }

    /// From where the player's train stands.
    pub fn plan_next_trip(
        &self,
        destinations: &[PlatformId],
        stations_between: &[&str],
    ) -> anyhow::Result<PlannedTrip> {
        ensure!(!self.is_company, "Not in a company");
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
        ensure!(!self.is_company, "Not in a company");
        self.start_free_mission(Some(plan))?;
        self.follow_new_trip();
        Ok(())
    }

    /// Without a plan, the trip that the train has already is the mission: the first one of a game.
    pub fn start_free_mission(&mut self, plan: Option<PlannedTrip>) -> anyhow::Result<()> {
        let id = self.player_train_id.context("there is no train to drive")?;
        let maximum_speed = self
            .maximum_speed_kilometres_per_hour
            .unwrap_or(UNKNOWN_MAXIMUM_SPEED);
        self.missions.start_free(
            &mut self.world,
            self.day_traffic.as_mut(),
            id,
            plan,
            self.handling,
            maximum_speed,
        )?;
        self.mission_run_count = 0;
        self.interrupt_fast_forward("New trip");
        Ok(())
    }

    /// Those of the services made of the same vehicles as the player's train.
    fn consist_names(&self) -> Vec<String> {
        self.traffic_consists
            .iter()
            .filter(|(_, vehicles)| {
                let folders = vehicles.iter().map(|vehicle| vehicle.folder.as_str());
                folders.eq(self.vehicle_folders())
            })
            .map(|(name, _)| name.clone())
            .collect()
    }

    pub fn mission_offers(&self) -> Vec<MissionOffer> {
        self.missions.offers(
            &self.world,
            self.day_traffic.as_ref(),
            self.player_train_id,
            &self.consist_names(),
        )
    }

    /// When the next service leaves from the station of the player, however far that is.
    pub fn next_departure_seconds(&self) -> Option<f64> {
        self.missions.next_departure_seconds(
            &self.world,
            self.day_traffic.as_ref()?,
            self.player_train_id?,
            &self.consist_names(),
        )
    }

    pub fn take_mission(&mut self, offer: &MissionOffer) -> anyhow::Result<()> {
        ensure!(!self.is_company, "Not in a company");
        let id = self.player_train_id.context("there is no train to drive")?;
        self.missions.take(
            &mut self.world,
            self.day_traffic.as_mut(),
            id,
            offer,
            self.handling,
        )?;
        self.mission_run_count = 0;
        Ok(())
    }

    pub fn give_up_mission(&mut self, id: MissionId) {
        if self.current_mission_id() == Some(id) {
            self.mission_run_count = 0;
        }
        let done_count = self.missions.done.len();
        self.missions
            .give_up(&mut self.world, self.day_traffic.as_mut(), id);
        // Only one that was under way is kept, and reported.
        self.due_reports
            .extend(done_count..self.missions.done.len());
    }

    /// See `MissionBook::complete`. The one that the status bar shows.
    pub fn complete_mission(&mut self) -> anyhow::Result<()> {
        let mission = self.missions.current.as_ref();
        let id = mission.context("There is no service to finish")?.id;
        if self.current_mission_id() == Some(id) {
            self.mission_run_count = 0;
        }
        self.missions.complete(&mut self.world, id);
        self.due_reports.push_back(self.missions.done.len() - 1);
        Ok(())
    }

    fn current_mission_id(&self) -> Option<MissionId> {
        self.missions.current.as_ref().map(|mission| mission.id)
    }

    /// The train stays where it is, without anything to follow.
    pub fn cancel_trip(&mut self) {
        if let Some(id) = self.current_mission_id() {
            self.give_up_mission(id);
        } else if let Some(id) = self.player_train_id {
            self.world.cancel_trip(id);
        }
    }

    /// Whether a report is to be shown, `delay_seconds` after its mission has ended.
    pub fn is_report_due(&self, delay_seconds: f64) -> bool {
        self.due_reports
            .front()
            .and_then(|&index| self.missions.done.get(index))
            .is_some_and(|finished| {
                self.world.clock_seconds() >= finished.end_seconds + delay_seconds
            })
    }

    /// The oldest one not shown yet, or else the last one.
    pub fn shown_report(&self) -> Option<&FinishedMission> {
        match self.due_reports.front() {
            Some(&index) => self.missions.done.get(index),
            None => self.missions.done.last(),
        }
    }

    /// Returns whether another report waits behind the one that closes.
    pub fn close_report(&mut self) -> bool {
        self.due_reports.pop_front();
        !self.due_reports.is_empty()
    }

    pub fn close_all_reports(&mut self) {
        self.due_reports.clear();
    }

    /// Whether a mission has moved the driver to the other cab since the last call.
    pub fn take_cab_change(&mut self) -> bool {
        std::mem::take(&mut self.is_cab_changed_by_mission)
    }

    fn forget_missions(&mut self) {
        self.missions = MissionBook::default();
        self.contracts = ContractBook::default();
        self.mission_run_count = 0;
        self.due_reports.clear();
        self.is_cab_changed_by_mission = false;
    }

    /// After each step of the world.
    fn follow_missions(&mut self) {
        let leading_end = self.player_train().map(Train::leading_end);
        let finished_count = self.missions.follow(&mut self.world);
        let done_count = self.missions.done.len();
        self.due_reports
            .extend(done_count - finished_count..done_count);
        let run_count = self
            .missions
            .current
            .as_ref()
            .map_or(0, |mission| mission.run_count);
        if run_count > self.mission_run_count {
            self.follow_new_trip();
            self.is_cab_changed_by_mission |=
                leading_end != self.player_train().map(Train::leading_end);
        }
        self.mission_run_count = run_count;
    }

    fn follow_new_trip(&mut self) {
        if let Some(trip) = self.trip() {
            self.diverging_switches = diverging_switches(&self.world.track, &trip.path);
        }
        self.follow_active_cab();
    }

    fn yard_sidings(&self) -> &[Siding] {
        self.yard.as_ref().map_or(&[], |yard| &yard.sidings)
    }

    pub fn sidings(&self) -> Vec<SidingState<'_>> {
        let front = self.player_train().map(|train| {
            train
                .travel_path()
                .pose_at(&self.world.track, train.front_distance())
                .position
        });
        self.yard_sidings()
            .iter()
            .map(|siding| {
                let middle = (siding.start_distance + siding.end_distance) / 2.0;
                let position = self
                    .world
                    .track
                    .segment(siding.segment)
                    .map(|segment| segment.pose_at(middle).position);
                SidingState {
                    name: &siding.name,
                    what_stands_there: self.describe_siding(siding),
                    straight_distance: front
                        .zip(position)
                        .map_or(0.0, |(front, position)| front.distance(position)),
                }
            })
            .collect()
    }

    /// The player's train aside.
    fn describe_siding(&self, siding: &Siding) -> String {
        let trains: Vec<(TrainId, &Train)> = self
            .world
            .trains
            .iter()
            .filter(|&(&id, train)| {
                Some(id) != self.player_train_id && self.is_on_siding(train, siding)
            })
            .map(|(&id, train)| (id, train))
            .collect();
        if trains.is_empty() {
            "Free".to_owned()
        } else if trains.iter().any(|(_, train)| train.has_driver()) {
            "Another train".to_owned()
        } else {
            list_vehicles(
                trains
                    .iter()
                    .flat_map(|&(id, _)| self.train_vehicle_names(id)),
            )
        }
    }

    fn is_on_siding(&self, train: &Train, siding: &Siding) -> bool {
        self.is_on_stretch(
            train,
            siding.segment,
            siding.start_distance,
            siding.end_distance,
        )
    }

    fn is_on_stretch(&self, train: &Train, segment: SegmentId, start: f64, end: f64) -> bool {
        train.vehicles.iter().any(|vehicle| {
            [0.0, 0.5, 1.0].iter().any(|share| {
                let distance = vehicle.front_distance - share * vehicle.shape.length;
                let (position, _) = train.body_path().locate(&self.world.network, distance);
                position.segment == segment && (start..=end).contains(&position.distance)
            })
        })
    }

    pub fn way_of_mission(&self, kind: &MissionKind) -> Option<MissionWay> {
        way_of(&self.world, self.day_traffic.as_ref(), kind)
    }

    /// Such as `4 Eaos wagons`.
    pub fn describe_train(&self, id: TrainId) -> String {
        list_vehicles(self.train_vehicle_names(id))
    }

    fn train_vehicle_names(&self, id: TrainId) -> impl Iterator<Item = &str> {
        self.vehicle_labels
            .get(&id)
            .into_iter()
            .flatten()
            .map(|label| label.name.as_str())
    }

    /// From where the player's train stands. `siding_index` counts in `sidings`.
    pub fn plan_shunting(&self, siding_index: usize) -> anyhow::Result<PlannedTrip> {
        ensure!(!self.is_company, "Not in a company");
        let id = self.player_train_id.context("there is no train to drive")?;
        let siding = self
            .yard_sidings()
            .get(siding_index)
            .context("there is no such siding")?;
        let place = ShuntingPlace {
            segment: siding.segment,
            start_distance: siding.start_distance,
            end_distance: siding.end_distance,
        };
        self.world.plan_shunting(
            id,
            &place,
            self.maximum_speed_kilometres_per_hour
                .unwrap_or(UNKNOWN_MAXIMUM_SPEED),
        )
    }

    /// The way of the player's train to a point of a track, through the waypoints in order.
    pub fn route_to_point(
        &self,
        waypoints: &[TrackPosition],
        target: TrackPosition,
    ) -> Option<RouteAnswer> {
        if self.is_company {
            return None;
        }
        Some(
            self.world.route_to_point(
                self.player_train_id?,
                waypoints,
                target,
                self.maximum_speed_kilometres_per_hour
                    .unwrap_or(UNKNOWN_MAXIMUM_SPEED),
            ),
        )
    }

    /// Where the shunting trip of the player ends (a siding, or `CHOSEN_POINT`), and the metres
    /// left to its end.
    pub fn shunting_destination(&self) -> Option<(&str, f64)> {
        let (train, trip) = (self.player_train()?, self.trip()?);
        let end_distance = trip.shunting.as_ref()?.end_distance;
        // Just short of the end, which may be where the next segment begins.
        let (position, _) = trip.path.locate(&self.world.track, end_distance - 0.1);
        let name = self
            .yard_sidings()
            .iter()
            .find(|siding| {
                siding.segment == position.segment
                    && (siding.start_distance - 1.0..=siding.end_distance + 1.0)
                        .contains(&position.distance)
            })
            .map_or(CHOSEN_POINT, |siding| siding.name.as_str());
        Some((name, end_distance - train.front_distance()))
    }

    /// The end of the shunting trip, when the train stands there.
    pub fn arrived_siding(&self) -> Option<&str> {
        let (name, distance_left) = self.shunting_destination()?;
        let is_standing = self.player_train()?.speed() == 0.0;
        (is_standing && distance_left < SHUNTING_ARRIVAL_DISTANCE).then_some(name)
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

    /// Whether the player's train stays where it is without its driver.
    pub fn is_held_by_brakes(&self) -> bool {
        self.player_train().is_some_and(|train| {
            train.controls().brake != BrakeHandle::Release && is_held_by_brakes(train)
        })
    }

    fn has_rear_post(&self) -> bool {
        self.cab_model.as_ref().is_some_and(|cab| cab.has_rear_post)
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
            VehicleEnd::Rear => {
                let shift = if self.has_rear_post() {
                    0.0
                } else {
                    train.leading_vehicle().shape.rear_cab_shift()
                };
                placed.placement.bodies.last().map(|body| {
                    let turned = body.reversed();
                    TrackPose {
                        position: turned.position + turned.forward() * shift,
                        ..turned
                    }
                })
            }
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
        self.forget_missions();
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
        self.place_player_train(trip, request.front_distance, &vehicles, &start)?;
        // It was for the train that this one replaces.
        self.missions.current = None;
        Ok(())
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
        self.cab_model = None;
        self.remove_player_train();
        let id = self.unused_train_id();
        self.player_train_id = Some(id);
        self.vehicle_labels.insert(id, labels);
        self.world.trains.insert(id, train);
        self.world.name_vehicles(id);
        self.diverging_switches = diverging_switches(&self.world.track, &trip.path);
        self.world.trips.insert(id, trip);
        self.follow_active_cab();
        self.news = SimulationNews::default();
        self.placed_train_count = self.placed_train_count.wrapping_add(1);
        Ok(())
    }

    /// The world of a company, without a train of the player, once the route is loaded. Every model
    /// of the consists must be there already.
    pub fn start_company_world(
        &mut self,
        yard: Option<&YardFile>,
        services: Option<ServicesFile>,
        consists: BTreeMap<String, Vec<LoadedVehicle>>,
    ) {
        self.stop_traffic();
        self.forget_missions();
        let track = &self.world.track;
        self.world.signalling = Signalling::new(track, signalling_rules(track));
        self.trip_count = self.trip_count.wrapping_add(1);
        self.world.restart_clock();
        self.remaining_seconds = 0.0;
        self.is_paused = false;
        self.news = SimulationNews::default();
        if let Some(yard) = yard {
            self.place_standing_trains(yard, &consists);
        }
        self.traffic_consists = consists;
        self.services = services;
        self.world.set_by_hand();
    }

    pub fn is_train_lent(&self) -> bool {
        self.is_train_lent
    }

    /// Its contract is over: it goes away.
    pub fn has_finished_lent_train(&self) -> bool {
        self.is_train_lent
            && !self
                .contracts
                .accepted
                .iter()
                .any(|contract| contract.supply == Supply::LentTrain)
    }

    /// Where a lent train can be made: a free platform of the first station, facing the second one,
    /// on the usual track if possible.
    pub fn lent_start(&self, consist: &str, stations: &[String]) -> anyhow::Result<(Trip, f64)> {
        let length = self
            .consist_length(consist)
            .with_context(|| format!("no consist {consist:?}"))?;
        let [first, second, ..] = stations else {
            bail!("a passenger contract needs two stations");
        };
        let track = &self.world.track;
        let platforms_of = |station: &str| {
            let platforms = track.platforms().iter();
            platforms
                .filter(|platform| platform.station == station)
                .collect::<Vec<_>>()
        };
        let destinations = platforms_of(second);
        let mut ways = Vec::new();
        for origin in platforms_of(first) {
            let is_taken = self.world.every_train().any(|(_, train)| {
                self.is_on_stretch(
                    train,
                    origin.segment,
                    origin.start_distance,
                    origin.end_distance,
                )
            });
            if is_taken {
                continue;
            }
            for destination in &destinations {
                let calls = [origin.id, destination.id].map(|platform| PlatformCall {
                    platform,
                    is_stop: true,
                });
                if let Ok(trip) = Trip::find(track, &calls, length)
                    && let Some(front_distance) = trip.start_distance()
                {
                    ways.push((trip, front_distance));
                }
            }
        }
        ways.into_iter()
            .min_by_key(|(trip, _)| {
                (
                    signals_against(track, &trip.path),
                    trip.path.length() as u64,
                )
            })
            .with_context(|| format!("No platform is free at {first}"))
    }

    /// Makes the lent train at its platform, with the player in it. The player must have left their
    /// own train.
    pub fn start_lent_train(
        &mut self,
        consist: &str,
        (trip, front_distance): (Trip, f64),
        handling: Handling,
    ) -> anyhow::Result<()> {
        ensure!(self.player_train_id.is_none(), "Leave your train first");
        let vehicles = self
            .traffic_consists
            .get(consist)
            .with_context(|| format!("no consist {consist:?}"))?
            .clone();
        let start = standing_start(StartState::Ready, handling);
        self.place_player_train(trip, front_distance, &vehicles, &start)?;
        self.is_train_lent = true;
        Ok(())
    }

    pub fn contract_offers(&self) -> Vec<ContractOffer> {
        // A lent train is not the player's.
        let player = self.player_train_id.filter(|_| !self.is_train_lent);
        let near = self.player_train_id.and_then(|id| self.place_of_train(id));
        self.contracts.offers(
            &self.world,
            self.yard.as_ref(),
            self.services.as_ref(),
            player,
            near,
        )
    }

    pub fn take_contract(&mut self, offer: &ContractOffer) -> anyhow::Result<ContractId> {
        self.contracts.take(&self.world, self.yard.as_ref(), offer)
    }

    pub fn contract_missing(&self, id: ContractId) -> Vec<String> {
        self.contracts
            .missing(&self.world, self.yard.as_ref(), self.player_train_id, id)
    }

    pub fn contract_instruction(&self, id: ContractId) -> String {
        self.contracts
            .instruction(&self.world, self.yard.as_ref(), self.player_train_id, id)
    }

    pub fn hand_in_contract(&mut self, id: ContractId) -> anyhow::Result<()> {
        self.contracts.hand_in(
            &mut self.world,
            self.yard.as_ref(),
            self.player_train_id,
            id,
        )
    }

    /// Its wagons go back where they were.
    pub fn give_up_contract(&mut self, id: ContractId) -> anyhow::Result<()> {
        self.move_wagons(|contracts, world, yard| contracts.give_up(world, yard, id))
    }

    /// For tests of the game: the first contract, as it is.
    pub fn complete_contract(&mut self) -> anyhow::Result<()> {
        let id = self.contracts.accepted.first();
        let id = id.context("There is no contract to finish")?.id;
        self.contracts.complete(&self.world, id);
        Ok(())
    }

    pub fn throw_switch(&mut self, node: NodeId) -> anyhow::Result<SwitchPosition> {
        self.world.throw_switch(node)
    }

    pub fn yard(&self) -> Option<&YardFile> {
        self.yard.as_ref()
    }

    /// The losses of the last seconds, the newest first, with the title of their contract.
    pub fn recent_losses(&self) -> Vec<(String, ConditionLoss)> {
        let since = self.world.clock_seconds() - RECENT_LOSS_SECONDS;
        let mut losses: Vec<(String, ConditionLoss)> = self
            .contracts
            .accepted
            .iter()
            .flat_map(|contract| {
                let losses = contract.condition.losses.iter();
                losses
                    .filter(move |loss| loss.clock_seconds >= since)
                    .map(|loss| (contract.title.clone(), loss.clone()))
            })
            .collect();
        losses.sort_by(|first, second| second.1.clock_seconds.total_cmp(&first.1.clock_seconds));
        losses
    }

    /// Changes which vehicles make up the trains: their names and models follow them.
    fn move_wagons(
        &mut self,
        change: impl FnOnce(&mut ContractBook, &mut World, Option<&YardFile>) -> anyhow::Result<()>,
    ) -> anyhow::Result<()> {
        self.release_buttons();
        let mut labels = HashMap::new();
        for (id, train) in self.world.every_train() {
            if train.vehicles.iter().all(|vehicle| vehicle.id.is_some())
                && let Some(train_labels) = self.vehicle_labels.remove(&id)
            {
                let ids = train.vehicles.iter().filter_map(|vehicle| vehicle.id);
                labels.extend(ids.zip(train_labels));
            }
        }
        let result = change(&mut self.contracts, &mut self.world, self.yard.as_ref());
        for (id, train) in self.world.every_train() {
            let train_labels: Vec<VehicleLabel> = train
                .vehicles
                .iter()
                .filter_map(|vehicle| labels.remove(&vehicle.id?))
                .collect();
            if !train_labels.is_empty() {
                self.vehicle_labels.insert(id, train_labels);
            }
        }
        self.maximum_speed_kilometres_per_hour = self.slowest_maximum_speed();
        if let Some(braking) = self.player_train().map(ServiceBraking::of) {
            self.service_braking = braking;
        }
        self.placed_train_count = self.placed_train_count.wrapping_add(1);
        self.follow_active_cab();
        result
    }

    /// Uncouples from the player's train what they do not own, and puts it in a siding.
    pub fn cut_off_client_wagons(&mut self) -> anyhow::Result<()> {
        loop {
            let Some(train) = self.player_train() else {
                return Ok(());
            };
            let is_owned = |vehicle: &Vehicle| {
                vehicle
                    .id
                    .is_some_and(|id| self.owned_vehicles.contains(&id))
            };
            let Some(last_of_a_part) = train
                .vehicles
                .windows(2)
                .position(|pair| is_owned(&pair[0]) != is_owned(&pair[1]))
            else {
                return Ok(());
            };
            let known: Vec<TrainId> = self.world.every_train().map(|(id, _)| id).collect();
            self.uncouple(last_of_a_part)?;
            let cut: Vec<TrainId> = self
                .world
                .every_train()
                .map(|(id, _)| id)
                .filter(|id| !known.contains(id))
                .collect();
            for id in cut {
                if self.siding_of(id).is_some() {
                    continue;
                }
                let length = self.world.train(id).map_or(0.0, Train::length);
                // shortcut: with every siding full, they stay where they are.
                let place = self
                    .yard
                    .as_ref()
                    .and_then(|yard| self.world.free_place_ignoring(yard, length, false, &[id]));
                if let Some((siding, front_distance)) = place {
                    self.world.relocate_train(id, &siding, front_distance)?;
                }
            }
        }
    }

    /// A depot track that is free and long enough.
    pub fn depot_place(&self, length: f64) -> anyhow::Result<(Siding, f64)> {
        self.yard
            .as_ref()
            .and_then(|yard| self.world.free_place(yard, length, true))
            .context("No free track at the depot")
    }

    /// Where the player's train can be taken to, once it is this long: the depot, or else any
    /// siding.
    pub fn place_for_player_train(&self, length: f64) -> anyhow::Result<(Siding, f64)> {
        let id = self.player_train_id.context("there is no train to drive")?;
        let yard = self.yard.as_ref().context("there is no yard")?;
        [true, false]
            .into_iter()
            .find_map(|is_depot_only| {
                self.world
                    .free_place_ignoring(yard, length, is_depot_only, &[id])
            })
            .context("No free track at the depot")
    }

    /// Of the player's train, without what they do not own.
    pub fn owned_length(&self) -> f64 {
        let vehicles = self
            .player_train()
            .into_iter()
            .flat_map(|train| &train.vehicles);
        vehicles
            .filter(|vehicle| {
                vehicle
                    .id
                    .is_some_and(|id| self.owned_vehicles.contains(&id))
            })
            .map(|vehicle| vehicle.shape.length)
            .sum()
    }

    pub fn has_vehicle(&self, id: VehicleId) -> bool {
        self.world
            .every_train()
            .flat_map(|(_, train)| &train.vehicles)
            .any(|vehicle| vehicle.id == Some(id))
    }

    /// The player's train goes to the depot, and is still theirs to drive.
    pub fn relocate_to_depot(&mut self) -> anyhow::Result<()> {
        let id = self.player_train_id.context("there is no train to drive")?;
        let length = self.player_train().map_or(0.0, Train::length);
        let (siding, front_distance) = self.place_for_player_train(length)?;
        self.release_buttons();
        self.world.relocate_train(id, &siding, front_distance)?;
        self.fast_forward = None;
        self.follow_active_cab();
        Ok(())
    }

    /// The driver gets off, and the train goes to the depot, however far it is. Returns it.
    pub fn send_to_depot(&mut self) -> anyhow::Result<TrainId> {
        let id = self.player_train_id.context("there is no train to drive")?;
        let length = self.player_train().map_or(0.0, Train::length);
        let (siding, front_distance) = self.place_for_player_train(length)?;
        self.leave_train()?;
        self.world.relocate_train(id, &siding, front_distance)?;
        Ok(id)
    }

    /// The driver gets off: the train stays where it stands.
    pub fn leave_train(&mut self) -> anyhow::Result<()> {
        let id = self.player_train_id.context("there is no train to drive")?;
        self.release_buttons();
        self.world.leave_train(id)?;
        self.player_train_id = None;
        self.breakers.clear();
        self.safety_watch = SafetyWatch::default();
        self.fast_forward = None;
        self.fast_forward_stop = None;
        Ok(())
    }

    pub fn board_train(&mut self, id: TrainId, handling: Handling) -> anyhow::Result<()> {
        self.world.board_train(id, handling)?;
        self.player_train_id = Some(id);
        self.handling = handling;
        self.world.traffic.kept_trains.insert(id);
        self.maximum_speed_kilometres_per_hour = self.slowest_maximum_speed();
        if let Some(braking) = self.player_train().map(ServiceBraking::of) {
            self.service_braking = braking;
        }
        self.is_failure_logged = false;
        self.cab_model = None;
        self.news = SimulationNews::default();
        self.placed_train_count = self.placed_train_count.wrapping_add(1);
        self.follow_active_cab();
        Ok(())
    }

    pub fn consist_length(&self, consist: &str) -> Option<f64> {
        let vehicles = self.traffic_consists.get(consist)?;
        Some(
            vehicles
                .iter()
                .map(|vehicle| vehicle.file.shape.length)
                .sum(),
        )
    }

    /// Puts a new train of the player on a free depot track, without a driver, or on any siding
    /// when that is allowed and the depot is full. Returns its vehicles, which are the player's from
    /// now on.
    pub fn add_owned_train(
        &mut self,
        consist: &str,
        is_anywhere_allowed: bool,
        handling: Handling,
    ) -> anyhow::Result<Vec<VehicleId>> {
        let length = self
            .consist_length(consist)
            .with_context(|| format!("no consist {consist:?}"))?;
        let (siding, front_distance) = self.depot_place(length).or_else(|error| {
            self.yard
                .as_ref()
                .filter(|_| is_anywhere_allowed)
                .and_then(|yard| self.world.free_place(yard, length, false))
                .ok_or(error)
        })?;
        let id = (FIRST_STANDING_TRAIN_NUMBER..END_OF_STANDING_TRAIN_NUMBERS)
            .map(TrainId)
            .find(|id| self.world.train(*id).is_none())
            .context("there are too many trains to add one more")?;
        let yard = self.yard.as_ref().context("there is no yard")?;
        // Built anywhere on its siding, then moved to its place.
        let entry = StandingTrainEntry {
            train: consist.to_owned(),
            siding: siding.id,
            distance: 0.0,
            is_forward: true,
        };
        // For the player, or it would come without its safety systems nor those of a detailed train.
        let (train, labels) = self.make_standing_train(
            yard,
            &entry,
            &self.traffic_consists,
            &mut Vec::new(),
            (DrivenBy::Player, handling),
        )?;
        self.vehicle_labels.insert(id, labels);
        self.world.add_standing_train(id, train);
        if let Err(error) = self.world.relocate_train(id, &siding, front_distance) {
            self.world.remove_train(id);
            self.vehicle_labels.remove(&id);
            return Err(error);
        }
        self.world.traffic.kept_trains.insert(id);
        let vehicles: Vec<VehicleId> = self
            .world
            .train(id)
            .into_iter()
            .flat_map(|train| &train.vehicles)
            .filter_map(|vehicle| vehicle.id)
            .collect();
        self.owned_vehicles.extend(vehicles.iter().copied());
        Ok(vehicles)
    }

    /// Those with a vehicle of the player.
    pub fn owned_trains(&self) -> Vec<TrainId> {
        self.world
            .every_train()
            .filter(|(_, train)| {
                train.vehicles.iter().any(|vehicle| {
                    vehicle
                        .id
                        .is_some_and(|id| self.owned_vehicles.contains(&id))
                })
            })
            .map(|(id, _)| id)
            .collect()
    }

    /// Of its front, in the world, however far it is.
    pub fn place_of_train(&self, id: TrainId) -> Option<DVec3> {
        let train = self.world.train(id)?;
        let path = train.travel_path();
        let pose = path.pose_at(&self.world.network, train.front_distance());
        Some(pose.position)
    }

    /// The part of the network around the player, made on another thread with `new_area`, takes the
    /// place of the present one.
    pub fn change_area(&mut self, area: Area) -> anyhow::Result<()> {
        self.world.change_area(area)
    }

    /// The name of the siding where a train stands.
    pub fn siding_of(&self, id: TrainId) -> Option<&str> {
        let train = self.world.train(id)?;
        self.yard_sidings()
            .iter()
            .find(|siding| self.is_on_siding(train, siding))
            .map(|siding| siding.name.as_str())
    }

    /// The world runs as fast as it can, up to this time of the day, for at most `budget` of
    /// computing. Returns true once it is there.
    pub fn run_until(&mut self, clock_seconds: f64, budget: Duration) -> bool {
        let started = Instant::now();
        while self.world.clock_seconds() < clock_seconds {
            // Nothing of it is heard.
            self.news = SimulationNews::default();
            self.run_steps(FAST_FORWARD_STEPS_BETWEEN_CHECKS);
            if started.elapsed() >= budget {
                break;
            }
        }
        self.world.clock_seconds() >= clock_seconds
    }

    fn leading_label(&self) -> Option<&VehicleLabel> {
        self.player_labels()?
            .get(self.player_train()?.leading_vehicle_index())
    }

    /// Of the leading vehicle of the player's train.
    pub fn cab_glass(&self) -> Option<CabGlass> {
        let label = self.leading_label()?;
        match self.player_train()?.leading_end() {
            VehicleEnd::Front => label.cab_glass,
            // The front windows would be behind the driver of a rear post.
            VehicleEnd::Rear if self.has_rear_post() => label.rear_cab_glass,
            VehicleEnd::Rear => label.rear_cab_glass.or(label.cab_glass),
        }
    }

    /// Once the cab of the leading vehicle is there to be seen. Until then, its whole leading body is
    /// hidden: it would hide the line.
    pub fn hide_in_cab_view(&mut self, node_names: &[String], has_rear_post: bool) {
        self.cab_model = Some(CabModelFacts {
            hidden_node_names: node_names.to_vec(),
            has_rear_post,
        });
        self.hide_leading_nodes();
    }

    fn hide_leading_nodes(&mut self) {
        let Some(end) = self.player_train().map(Train::leading_end) else {
            return;
        };
        let rig = self.leading_label().and_then(|label| label.rig.as_ref());
        self.hidden_in_cab_view = rig.map_or_else(Vec::new, |rig| match &self.cab_model {
            // The cab of a rear post stays as it is: the names are not mirrored.
            Some(cab) if cab.has_rear_post => rig.named(&cab.hidden_node_names, VehicleEnd::Front),
            Some(cab) => rig.named(&cab.hidden_node_names, end),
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

    /// Changes with every train placed, also at the same place with the same vehicles, and with every
    /// coupling or cut.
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
            if self.is_company {
                self.contracts
                    .follow(&self.world, self.yard.as_ref(), self.player_train_id);
            } else {
                self.follow_traffic();
                self.follow_missions();
            }
            self.step_passengers();
            self.yard_staff.step(&self.world);
            self.road_cars.step(&self.world);
            self.follow_breakers(true);
            if let Some(id) = self.player_train_id {
                self.safety_watch.follow(&self.world, id);
            }
        }
        self.follow_backward_trip();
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

    fn step_passengers(&mut self) {
        if !self.passengers.has_models() {
            return;
        }
        let is_service = self.has_passenger_service();
        let world = &self.world;
        self.passengers.step(|| {
            let viewer = world.traffic.viewer.unwrap_or_default();
            Surroundings::of(world, viewer, |train| is_service && train.has_driver())
        });
    }

    /// Brings people and cars around the viewer before the first step of a trip, and when the viewer goes
    /// elsewhere during a pause. Once per image.
    pub fn settle_surroundings(&mut self) {
        let viewer = self.world.traffic.viewer.unwrap_or_default();
        let seconds = self.world.elapsed_seconds();
        let mut index = 0;
        let [people_changed, cars_changed] = SETTLED_RANGES.map(|range| {
            let settled = &mut self.settled_at[index];
            index += 1;
            let (is_still, is_near) = settled.map_or((false, true), |(place, known_seconds)| {
                (known_seconds == seconds, place.distance(viewer) <= range)
            });
            if !is_still || !is_near {
                *settled = Some((viewer, seconds));
            }
            is_still && !is_near
        });
        if self.passengers.is_unsettled(people_changed) {
            let is_service = self.has_passenger_service();
            let around = Surroundings::of(&self.world, viewer, |train| {
                is_service && train.has_driver()
            });
            self.passengers.change(|people| people.settle(&around));
        }
        self.yard_staff.settle(&self.world, people_changed);
        self.road_cars.settle(&self.world, cars_changed);
    }

    /// For the yard and the track of a new trip.
    pub fn restart_yard_staff(&mut self) {
        self.yard_staff
            .restart(&self.world.track, self.yard.as_ref());
    }

    /// In a company, nobody rides without a contract.
    fn has_passenger_service(&self) -> bool {
        !self.is_company
            || self
                .contracts
                .accepted
                .iter()
                .any(|contract| matches!(contract.kind, ContractKind::Passengers { .. }))
    }

    pub fn advance(&mut self, elapsed: Duration) {
        if let Some(fast_forward) = &self.fast_forward {
            let positions = fast_forward.control_positions.as_ref();
            if positions.is_some_and(|positions| *positions != self.control_positions()) {
                self.interrupt_fast_forward("Controls touched");
            } else {
                self.advance_fast_forward(elapsed);
                return;
            }
        }
        self.remaining_seconds = (self.remaining_seconds + elapsed.as_secs_f64() * self.time_speed)
            .min(f64::from(MAXIMUM_STEPS_PER_FRAME) * STEP_SECONDS);
        while self.remaining_seconds >= STEP_SECONDS {
            self.advance_one_step();
        }
    }

    fn advance_one_step(&mut self) {
        self.run_steps(1);
        self.record_news();
        self.remaining_seconds -= STEP_SECONDS;
    }

    /// The same steps as at normal speed, only more of them per frame. Those that do not fit in the
    /// frame are dropped.
    fn advance_fast_forward(&mut self, elapsed: Duration) {
        let started = Instant::now();
        // A long frame is not caught up.
        self.remaining_seconds += elapsed.as_secs_f64().min(0.1) * FAST_FORWARD_SPEED;
        while self.remaining_seconds >= STEP_SECONDS {
            for _ in 0..FAST_FORWARD_STEPS_BETWEEN_CHECKS {
                if self.remaining_seconds < STEP_SECONDS {
                    break;
                }
                // Only the last step is heard, or a minute of sounds would play at once.
                self.news = SimulationNews::default();
                self.advance_one_step();
            }
            if let Some(reason) = self.check_fast_forward() {
                self.interrupt_fast_forward(reason);
                break;
            }
            if started.elapsed() >= FAST_FORWARD_FRAME_BUDGET {
                break;
            }
        }
        self.remaining_seconds %= STEP_SECONDS;
        let positions = self.control_positions();
        if let Some(fast_forward) = &mut self.fast_forward {
            fast_forward.control_positions = Some(positions);
        }
    }

    /// The error is for the player.
    pub fn start_fast_forward(&mut self) -> anyhow::Result<()> {
        ensure!(!self.is_company, "Not in a company");
        if self.fast_forward.is_some() {
            return Ok(());
        }
        let train = self.player_train().context("there is no train to drive")?;
        ensure!(
            train.speed().abs() < STANDING_SPEED && is_held_by_brakes(train),
            "Stop the train and apply its brakes first"
        );
        self.fast_forward = Some(FastForward {
            could_depart: self.may_depart(),
            closed_signal: self.closed_signal_ahead(),
            finished_mission_count: self.missions.done.len(),
            had_safety_stop: train.safety_stop().is_some(),
            control_positions: None,
        });
        self.fast_forward_stop = None;
        Ok(())
    }

    /// Asked by the player: there is no reason to tell.
    pub fn stop_fast_forward(&mut self) {
        self.fast_forward = None;
    }

    /// Does nothing when fast forward is off.
    pub fn interrupt_fast_forward(&mut self, reason: &'static str) {
        if self.fast_forward.take().is_some() {
            self.fast_forward_stop = Some((reason, Instant::now()));
        }
    }

    pub fn is_fast_forwarding(&self) -> bool {
        self.fast_forward.is_some()
    }

    /// Why it last stopped by itself.
    pub fn fast_forward_stop_reason(&self) -> Option<&'static str> {
        self.fast_forward_stop.map(|(reason, _)| reason)
    }

    /// The same, only for the few seconds during which it is displayed.
    pub fn recent_fast_forward_stop_reason(&self) -> Option<&'static str> {
        self.fast_forward_stop
            .filter(|(_, instant)| instant.elapsed() < STOP_REASON_DURATION)
            .map(|(reason, _)| reason)
    }

    /// Why fast forward has to stop now, if so.
    fn check_fast_forward(&mut self) -> Option<&'static str> {
        let may_depart = self.may_depart();
        let closed_signal = self.closed_signal_ahead();
        let fast_forward = self.fast_forward.as_ref()?;
        let train = self.player_train()?;
        if train.speed().abs() >= STANDING_SPEED {
            return Some("The train moved");
        }
        if train.safety_stop().is_some() && !fast_forward.had_safety_stop {
            return Some("Safety stop");
        }
        if self.missions.done.len() > fast_forward.finished_mission_count {
            return Some("Mission ended");
        }
        let is_signal_open = fast_forward
            .closed_signal
            .is_some_and(|signal| self.world.signalling.aspect(signal).stop.is_none());
        if is_signal_open || may_depart && !fast_forward.could_depart {
            return Some("Signal open");
        }
        let departure_seconds = self
            .missions
            .current
            .as_ref()
            .and_then(|mission| mission.departure_seconds);
        let clock_seconds = self.world.clock_seconds();
        if departure_seconds.is_some_and(|departure| {
            (departure - SECONDS_BEFORE_DEPARTURE..departure).contains(&clock_seconds)
        }) {
            return Some("Departure in 2 minutes");
        }
        let fast_forward = self.fast_forward.as_mut()?;
        fast_forward.could_depart = may_depart;
        fast_forward.closed_signal = closed_signal;
        None
    }

    /// See `World::train_wait`. The player waits for nothing once the signal ahead is open, even if the
    /// next route is not free yet.
    pub fn train_wait(&self, id: TrainId) -> Option<TrainWait> {
        let is_held = self.player_train_id != Some(id)
            || !self.may_depart()
            || self.closed_signal_ahead().is_some();
        is_held.then(|| self.world.train_wait(id)).flatten()
    }

    fn closed_signal_ahead(&self) -> Option<SignalId> {
        let train = self.player_train()?;
        let (signal, _) = self
            .world
            .signalling
            .next_signal(train.travel_path(), train.front_distance())?;
        let aspect = self.world.signalling.aspect(signal);
        aspect.stop.is_some().then_some(signal)
    }

    /// Of every control of the player's train.
    fn control_positions(&self) -> Vec<f64> {
        let vehicles = self
            .player_train()
            .into_iter()
            .flat_map(|train| &train.vehicles);
        vehicles
            .flat_map(|vehicle| {
                let control_count = vehicle.systems.declaration().controls.len();
                (0..control_count).map(|control| vehicle.systems.position(control))
            })
            .collect()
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
    pub fn vehicle_folders(&self) -> impl Iterator<Item = &str> {
        self.player_labels()
            .into_iter()
            .flatten()
            .map(|label| label.folder.as_str())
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

    /// Metres per second squared, on level track.
    pub(crate) fn service_deceleration(&self) -> f64 {
        self.service_braking.deceleration
    }

    /// Of a full service braking started now, on the gradient under the front of the train.
    pub fn stopping_distance(&self) -> f64 {
        let Some(train) = self.player_train() else {
            return 0.0;
        };
        let speed = train.speed().abs();
        let gradient = self.running_ahead().map_or(0.0, |ahead| {
            let path = &ahead.trip.path;
            path.gradient_at(&self.world.track, ahead.front_distance)
        });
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
            // One switch for the whole train: wagons have none. A train left standing is dark.
            let are_headlights_lit =
                train.has_driver() && train.leading_vehicle().flag(values::HEADLIGHTS_LIT);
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

    /// Those that are around. `sky_openness` is that of `add_instances`.
    pub fn add_people(
        &self,
        placed_vehicles: &[PlacedVehicle],
        darkness: Darkness,
        rain: f32,
        sky_openness: impl Fn(DVec3) -> f64,
        people: &mut Vec<PersonInstance>,
    ) {
        let saloon_light = |train: TrainId, vehicle: usize, place: DVec3| {
            let vehicle = self
                .world
                .trains
                .get(&train)
                .and_then(|train| train.vehicles.get(vehicle));
            let is_lit = vehicle.is_some_and(|vehicle| vehicle.flag(values::SALOON_LIT));
            SaloonLight::new(is_lit, darkness, sky_openness(place) as f32).illuminance
        };
        // Nobody needs an umbrella below a roof.
        let rain_at = |place: DVec3| {
            let is_dry = rain == 0.0 || sky_openness(place + DVec3::Y * 1.5) < 0.35;
            if is_dry { 0.0 } else { rain }
        };
        self.passengers.add_instances(
            placed_vehicles,
            self.passengers.share(self.step_progress()),
            saloon_light,
            rain_at,
            people,
        );
        self.yard_staff.add_instances(self.step_progress(), people);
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
            force += brake.force_newtons * vehicle.brake_factor();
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
                    folder: folder.clone(),
                    name: file.name.clone(),
                    maximum_speed_kilometres_per_hour: file.maximum_speed_kilometres_per_hour,
                    files: files.clone(),
                    rig: rig.clone(),
                    cab_glass: CabGlass::of(file),
                    rear_cab_glass: CabGlass::of_rear(file),
                }
            },
        )
        .collect()
}

/// Equal neighbours are counted: `4 Eaos wagons, BB 26000`.
fn list_vehicles<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<&str> = names.collect();
    names
        .chunk_by(|first, second| first == second)
        .map(|group| match group.len() {
            1 => group[0].to_owned(),
            count => format!("{count} {}s", group[0]),
        })
        .collect::<Vec<_>>()
        .join(", ")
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
/// Signals of the path meant for the other direction: none or few on the usual track.
fn signals_against(track: &Track, path: &TrackPath) -> usize {
    path.segments()
        .map(|run| {
            let signals = track.signals().iter();
            signals
                .filter(|signal| {
                    signal.segment == run.segment
                        && signal.kind != SignalKind::Shunting
                        && signal.mount != SignalMount::Right
                        && Direction::from(signal.direction) != run.direction
                })
                .count()
        })
        .sum()
}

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

/// A part of the network for `Simulation::change_area`. Slow: any thread can do it. The player sets its
/// switches.
pub fn new_area(track: Arc<Track>) -> Area {
    let rules = signalling_rules(&track);
    Area::new(track, rules, true)
}

pub fn load_track(route_directory: &Path) -> anyhow::Result<(TrackFile, Track)> {
    let file = read_track(route_directory)?;
    let track = Track::new(&file)
        .with_context(|| format!("invalid track in {}", route_directory.display()))?;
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
/// By the cylinders or the parking brake. A train that tells neither only needs its brake applied.
fn is_held_by_brakes(train: &Train) -> bool {
    let cylinder_bar = |vehicle: &Vehicle| {
        [values::MOTOR_CYLINDER_BAR, values::TRAILER_CYLINDER_BAR]
            .into_iter()
            .filter_map(|name| vehicle.number(name))
            .reduce(f64::max)
    };
    let is_held = train.vehicles.iter().any(|vehicle| {
        vehicle.flag("parking_brake_applied")
            || cylinder_bar(vehicle).is_some_and(|bar| bar > HOLDING_CYLINDER_BAR)
    });
    let has_cylinder_values = train
        .vehicles
        .iter()
        .any(|vehicle| cylinder_bar(vehicle).is_some());
    let is_brake_applied = || {
        matches!(
            train.controls().brake,
            BrakeHandle::Apply | BrakeHandle::Emergency
        ) || train
            .leading_vehicle()
            .number(values::BRAKE_PIPE_BAR)
            .is_some_and(|bar| bar < RELEASED_PIPE_BAR - HOLDING_CYLINDER_BAR)
    };
    is_held || !has_cylinder_values && is_brake_applied()
}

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
