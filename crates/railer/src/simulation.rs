//! Runs the simulation at its fixed step, and turns its trains into model instances.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, ensure};
use glam::{DVec3, Vec3};
use railer_sim::equipment::EquipmentSettings;
use railer_sim::format::read_file;
use railer_sim::format::signalling::SignallingFile;
use railer_sim::format::track::{NodeId, NodeKind, SegmentEnd, SegmentId, SignKind, TrackFile};
use railer_sim::format::vehicle::{VehicleEnd, VehicleFile};
use railer_sim::signals::Signalling;
use railer_sim::track::{Direction, Path as TrackPath, Track, TrackPosition};
use railer_sim::train::{DriverControls, Reverser, Train, TrainId, VehiclePlacement};
use railer_sim::trip::{StopAssessment, Trip};
use railer_sim::world::{Event, STEP_SECONDS, World, adhesion_at};
use serde::{Deserialize, Serialize};

use crate::night::{Darkness, SaloonLight, add_headlights, add_tail_lights, add_window_lights};
use crate::rain::{CabGlass, RailSurface};
use crate::renderer::{ModelSummary, Renderer};
use crate::safety_watch::SafetyWatch;
use crate::scene::{InstanceLight, Lamp, ModelId, ModelInstance};
use crate::vehicle_animation::{EndLight, VehicleMotion, VehicleRig};
use crate::weather::WeatherConditions;

/// After a long pause the simulation slows down rather than trying to catch up at once.
const MAXIMUM_STEPS_PER_FRAME: u32 = 20;
const PLAYER_TRAIN: TrainId = TrainId(1);
/// In place of the number of a vehicle, in the identifiers of the instances of the cab.
const CAB_VEHICLE_INDEX: usize = 0xFFFF;
const GRAVITY: f64 = 9.81;
/// To lower the brake pipe down to the full service braking.
const SERVICE_APPLICATION_SECONDS: f64 = 6.0;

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

/// A vehicle file, with the folder of `content/vehicles` it comes from.
#[derive(Clone)]
pub struct LoadedVehicle {
    pub folder: String,
    pub file: VehicleFile,
}

struct VehicleLabel {
    folder: String,
    name: String,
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

pub struct Simulation {
    pub world: World,
    pub rails: RailSurface,
    /// Through the control API. Menus pause the game on their own.
    pub is_paused: bool,
    /// What the player's train follows.
    pub trip: Option<Trip>,
    /// Of the player's train.
    pub maximum_speed_kilometres_per_hour: Option<f64>,
    /// That the signal repetition of the player's train gives.
    pub acknowledge_seconds: Option<f64>,
    pub safety_watch: SafetyWatch,
    service_braking: ServiceBraking,
    /// One per vehicle of each train.
    vehicle_labels: BTreeMap<TrainId, Vec<VehicleLabel>>,
    loaded_models: HashMap<String, (ModelId, Arc<ModelSummary>)>,
    /// One per node of the leading vehicle: true for those that would be in front of the driver.
    hidden_in_cab_view: Vec<bool>,
    news: SimulationNews,
    step_count: u64,
    placed_train_count: u16,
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
            trip: None,
            maximum_speed_kilometres_per_hour: None,
            acknowledge_seconds: None,
            safety_watch: SafetyWatch::default(),
            service_braking: ServiceBraking {
                deceleration: 1.0,
                delay_seconds: 0.0,
            },
            vehicle_labels: BTreeMap::new(),
            loaded_models: HashMap::new(),
            hidden_in_cab_view: Vec::new(),
            news: SimulationNews::default(),
            step_count: 0,
            placed_train_count: 0,
            trip_count: 0,
            diverging_switches: HashSet::new(),
            remaining_seconds: 0.0,
        }
    }

    pub fn player_train(&self) -> Option<&Train> {
        self.world.trains.get(&PLAYER_TRAIN)
    }

    pub fn player_train_mut(&mut self) -> Option<&mut Train> {
        self.world.trains.get_mut(&PLAYER_TRAIN)
    }

    pub fn remove_player_train(&mut self) {
        self.world.trains.remove(&PLAYER_TRAIN);
        self.trip = None;
    }

    /// Replaces the player's train by one standing at the origin of the trip, ready to leave.
    pub fn start_trip(&mut self, trip: Trip, vehicles: &[LoadedVehicle]) -> anyhow::Result<()> {
        let start_distance = trip
            .start_distance()
            .context("this trip has no origin platform")?;
        self.start_trip_at(trip, start_distance, vehicles)
    }

    pub fn start_trip_at(
        &mut self,
        trip: Trip,
        front_distance: f64,
        vehicles: &[LoadedVehicle],
    ) -> anyhow::Result<()> {
        let track = &self.world.track;
        self.world.signalling = Signalling::new(track, signalling_rules(track));
        self.trip_count = self.trip_count.wrapping_add(1);
        self.place_player_train(trip, front_distance, vehicles)?;
        if let Some(train) = self.player_train_mut() {
            train.apply_service_brake();
        }
        self.step_count = 0;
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
        let vehicles = load_vehicles(request.vehicles.iter().map(String::as_str))?;
        let path = find_path(&self.world.track, &request.segments)?;
        for vehicle in &vehicles {
            self.load_model(&vehicle.file.shape.model, renderer);
        }
        let trip = Trip::along(&self.world.track, path);
        self.place_player_train(trip, request.front_distance, &vehicles)?;
        if let Some(train) = self.player_train_mut() {
            for vehicle in &mut train.vehicles {
                vehicle.speed = request.speed_kilometres_per_hour / 3.6;
            }
        }
        Ok(())
    }

    fn place_player_train(
        &mut self,
        trip: Trip,
        front_distance: f64,
        vehicles: &[LoadedVehicle],
    ) -> anyhow::Result<()> {
        let mut train = Train::new(
            trip.path.clone(),
            front_distance,
            &vehicles
                .iter()
                .map(|vehicle| &vehicle.file)
                .collect::<Vec<_>>(),
        )?;
        train.controls.reverser = Reverser::Forward;
        train.controls.pantograph_raised = true;
        train.controls.line_breaker_closed = true;
        train.controls.headlights_on = true;
        train.settle_moving_parts();
        self.maximum_speed_kilometres_per_hour = maximum_speed(vehicles);
        self.acknowledge_seconds = vehicles.first().and_then(|leading| {
            leading
                .file
                .equipment
                .iter()
                .find_map(|equipment| match equipment {
                    EquipmentSettings::SignalRepetition(settings) => {
                        Some(settings.acknowledge_seconds)
                    }
                    _ => None,
                })
        });
        self.safety_watch = SafetyWatch::default();
        self.service_braking = ServiceBraking::of(vehicles);
        let labels = self.label_vehicles(vehicles);
        self.hidden_in_cab_view = labels
            .first()
            .and_then(|leading| leading.rig.as_ref())
            .map_or_else(Vec::new, |rig| rig.on_leading_body());
        self.vehicle_labels.insert(PLAYER_TRAIN, labels);
        self.world.trains.insert(PLAYER_TRAIN, train);
        self.diverging_switches = diverging_switches(&self.world.track, &trip.path);
        self.trip = Some(trip);
        self.news = SimulationNews::default();
        self.placed_train_count = self.placed_train_count.wrapping_add(1);
        Ok(())
    }

    fn label_vehicles(&self, vehicles: &[LoadedVehicle]) -> Vec<VehicleLabel> {
        let mut rigs: BTreeMap<&str, Option<Arc<VehicleRig>>> = BTreeMap::new();
        vehicles
            .iter()
            .map(|LoadedVehicle { folder, file }| {
                let rig = rigs.entry(folder).or_insert_with(|| {
                    let (id, model) = self.loaded_models.get(&file.shape.model)?;
                    Some(Arc::new(VehicleRig::new(folder, file, *id, model)))
                });
                VehicleLabel {
                    folder: folder.clone(),
                    name: file.name.clone(),
                    rig: rig.clone(),
                    cab_glass: CabGlass::of(file),
                }
            })
            .collect()
    }

    /// Of the leading vehicle of the player's train.
    pub fn cab_glass(&self) -> Option<CabGlass> {
        self.vehicle_labels.get(&PLAYER_TRAIN)?.first()?.cab_glass
    }

    /// Once the cab of the leading vehicle is there to be seen. Until then, its whole leading body is
    /// hidden: it would hide the line.
    pub fn hide_in_cab_view(&mut self, node_names: &[String]) {
        let leading = self
            .vehicle_labels
            .get(&PLAYER_TRAIN)
            .and_then(|labels| labels.first());
        if let Some(rig) = leading.and_then(|leading| leading.rig.as_ref()) {
            self.hidden_in_cab_view = rig.named(node_names);
        }
    }

    /// The simulation runs without a model that is missing or invalid.
    pub fn load_model(&mut self, model: &str, renderer: &mut Renderer) {
        if self.loaded_models.contains_key(model) {
            return;
        }
        match renderer.load_model(model, &model_path(model)) {
            Ok(loaded) => {
                self.loaded_models.insert(model.to_owned(), loaded);
            }
            Err(error) => {
                log::warn!("vehicles stay invisible without their model {model}: {error:#}");
            }
        }
    }

    /// Advances by an exact number of steps, even when paused.
    pub fn run_steps(&mut self, step_count: u32) {
        for _ in 0..step_count {
            self.rails.step();
            self.world.rail_adhesion = self.rails.adhesion();
            self.world.step();
            self.safety_watch.follow(&self.world, PLAYER_TRAIN);
            self.step_count += 1;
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
                    self.news.is_signal_repeated |= train == PLAYER_TRAIN
                        && self.world.signalling.aspect_at(aspect).is_repeated;
                    continue;
                }
                Event::SignPassed { train, sign } => {
                    let mut signs = self.world.track.signs().iter();
                    self.news.is_signal_repeated |= train == PLAYER_TRAIN
                        && signs.any(|known| {
                            known.id == sign && matches!(known.kind, SignKind::SpeedAnnounced(_))
                        });
                    continue;
                }
                _ => continue,
            };
            let crossing_train = &self.world.trains[&train];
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

    pub fn vehicle_folder(&self, placed: &PlacedVehicle) -> &str {
        &self.vehicle_labels[&placed.train][placed.vehicle_index].folder
    }

    /// Of the vehicles of the player's train, from the front.
    pub fn vehicle_names(&self) -> impl Iterator<Item = &str> {
        self.vehicle_labels
            .get(&PLAYER_TRAIN)
            .into_iter()
            .flatten()
            .map(|label| label.name.as_str())
    }

    pub fn take_news(&mut self) -> SimulationNews {
        std::mem::take(&mut self.news)
    }

    /// Since the start of the trip.
    pub fn elapsed_seconds(&self) -> f64 {
        self.step_count as f64 * STEP_SECONDS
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
        let (train, trip) = (self.player_train()?, self.trip.as_ref()?);
        let line_limit = trip.speed_limit(train.rear_distance(), train.front_distance());
        [line_limit, self.maximum_speed_kilometres_per_hour]
            .into_iter()
            .flatten()
            .min_by(f64::total_cmp)
    }

    /// Only for a train that stands still at one of its stops.
    pub fn assess_stop(&self) -> Option<StopAssessment> {
        let (train, trip) = (self.player_train()?, self.trip.as_ref()?);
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
            .path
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

    /// Between the last two steps, so that movement stays smooth at any frame rate.
    pub fn place_vehicles(&self) -> Vec<PlacedVehicle> {
        let progress = self.step_progress();
        let mut placed_vehicles = Vec::new();
        for (&train_id, train) in &self.world.trains {
            for (vehicle_index, vehicle) in train.vehicles.iter().enumerate() {
                let front_distance = vehicle.interpolated_front_distance(progress);
                placed_vehicles.push(PlacedVehicle {
                    train: train_id,
                    vehicle_index,
                    front_distance,
                    placement: vehicle
                        .shape
                        .place(&self.world.track, &train.path, front_distance),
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
            let Some(rig) = &self.vehicle_labels[&placed.train][vehicle_index].rig else {
                continue;
            };
            let train = &self.world.trains[&placed.train];
            let is_leading_vehicle = placed.train == PLAYER_TRAIN && vehicle_index == 0;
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
            };
            let end_light = |end| {
                let is_end_of_train = match end {
                    VehicleEnd::Front => vehicle_index == 0,
                    VehicleEnd::Rear => vehicle_index == train.vehicles.len() - 1,
                };
                if is_end_of_train {
                    light_at_end(&train.controls, end)
                } else {
                    EndLight::Off
                }
            };
            let is_powered = train.controls.pantograph_raised && train.controls.line_breaker_closed;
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
                    is_powered,
                    darkness,
                    sky_openness(node.pose.position) as f32,
                );
                if let Some(saloon) = &node.saloon {
                    if is_powered {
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
        self.instance_id(PLAYER_TRAIN, CAB_VEHICLE_INDEX, node_index)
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
    fn of(vehicles: &[LoadedVehicle]) -> Self {
        let mut force = 0.0;
        let mut moving_mass = 0.0;
        let mut slowest_fill_seconds = SERVICE_APPLICATION_SECONDS;
        for LoadedVehicle { file, .. } in vehicles {
            moving_mass +=
                (file.empty_mass_kilograms + file.payload_kilograms) * file.rotating_mass_factor;
            for equipment in &file.equipment {
                if let EquipmentSettings::AirBrake(brake) = equipment {
                    force += brake.motor_axle_force_newtons + brake.trailer_axle_force_newtons;
                    slowest_fill_seconds = slowest_fill_seconds.max(brake.fill_seconds);
                }
            }
        }
        Self {
            deceleration: (force / moving_mass).max(0.01),
            // The force rises steadily, which is worth half of that time without any.
            delay_seconds: slowest_fill_seconds / 2.0,
        }
    }
}

/// White towards the way the train is set to go, red on the other side.
fn light_at_end(controls: &DriverControls, end: VehicleEnd) -> EndLight {
    let leading_end = match controls.reverser {
        Reverser::Forward | Reverser::Neutral => VehicleEnd::Front,
        Reverser::Reverse => VehicleEnd::Rear,
    };
    if !controls.headlights_on {
        EndLight::Off
    } else if end == leading_end {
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

/// One file per vehicle, in order. Each file is read once.
pub fn load_vehicles<'a>(
    names: impl IntoIterator<Item = &'a str>,
) -> anyhow::Result<Vec<LoadedVehicle>> {
    let mut read_vehicles: BTreeMap<&str, LoadedVehicle> = BTreeMap::new();
    let mut vehicles = Vec::new();
    for name in names {
        if let Some(vehicle) = read_vehicles.get(name) {
            vehicles.push(vehicle.clone());
            continue;
        }
        ensure_content_name(name).context("vehicle")?;
        let path = Path::new("content/vehicles").join(name).join("vehicle.ron");
        let vehicle = LoadedVehicle {
            folder: name.to_owned(),
            file: read_file(&path)?,
        };
        vehicles.push(vehicle.clone());
        read_vehicles.insert(name, vehicle);
    }
    Ok(vehicles)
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
