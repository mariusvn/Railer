//! Runs the simulation at its fixed step, and turns its trains into model instances.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, ensure};
use glam::DVec3;
use railer_sim::equipment::EquipmentSettings;
use railer_sim::format::read_file;
use railer_sim::format::track::{NodeId, SegmentId, TrackFile};
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::track::{Direction, Path as TrackPath, Track, TrackPose, TrackPosition};
use railer_sim::train::{Reverser, Train, TrainId, VehiclePlacement, VehicleShape};
use railer_sim::trip::{StopAssessment, Trip};
use railer_sim::world::{Event, STEP_SECONDS, World};
use serde::{Deserialize, Serialize};

use crate::renderer::Renderer;
use crate::scene::ModelInstance;

/// After a long pause the simulation slows down rather than trying to catch up at once.
const MAXIMUM_STEPS_PER_FRAME: u32 = 20;
const PLAYER_TRAIN: TrainId = TrainId(1);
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

/// Of a full service braking, once applied.
struct ServiceBraking {
    /// Metres per second squared, on level track.
    deceleration: f64,
    /// During which the train would run on at full speed to cover the same distance.
    delay_seconds: f64,
}

pub struct Simulation {
    pub world: World,
    /// Through the control API. Menus pause the game on their own.
    pub is_paused: bool,
    /// What the player's train follows.
    pub trip: Option<Trip>,
    /// Of the player's train.
    pub maximum_speed_kilometres_per_hour: Option<f64>,
    service_braking: ServiceBraking,
    /// One per vehicle of each train.
    vehicle_labels: BTreeMap<TrainId, Vec<VehicleLabel>>,
    loaded_models: HashSet<String>,
    /// Since they were last taken.
    axle_crossings: Vec<AxleCrossing>,
    step_count: u64,
    placed_train_count: u16,
    /// Time not simulated yet, always shorter than a step after `advance`.
    remaining_seconds: f64,
}

impl Simulation {
    pub fn new(track: Track) -> Self {
        Self {
            world: World::new(track),
            is_paused: false,
            trip: None,
            maximum_speed_kilometres_per_hour: None,
            service_braking: ServiceBraking {
                deceleration: 1.0,
                delay_seconds: 0.0,
            },
            vehicle_labels: BTreeMap::new(),
            loaded_models: HashSet::new(),
            axle_crossings: Vec::new(),
            step_count: 0,
            placed_train_count: 0,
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
        self.place_player_train(trip, start_distance, vehicles)?;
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
        self.maximum_speed_kilometres_per_hour = maximum_speed(vehicles);
        self.service_braking = ServiceBraking::of(vehicles);
        let labels = vehicles.iter().map(|vehicle| VehicleLabel {
            folder: vehicle.folder.clone(),
            name: vehicle.file.name.clone(),
        });
        self.vehicle_labels.insert(PLAYER_TRAIN, labels.collect());
        self.world.trains.insert(PLAYER_TRAIN, train);
        self.trip = Some(trip);
        self.axle_crossings.clear();
        self.placed_train_count = self.placed_train_count.wrapping_add(1);
        Ok(())
    }

    /// The simulation runs without a model that is missing or invalid.
    pub fn load_model(&mut self, model: &str, renderer: &mut Renderer) {
        if self.loaded_models.contains(model) {
            return;
        }
        match renderer.load_model(model, &model_path(model)) {
            Ok(()) => {
                self.loaded_models.insert(model.to_owned());
            }
            Err(error) => {
                log::warn!("vehicles stay invisible without their model {model}: {error:#}");
            }
        }
    }

    /// Advances by an exact number of steps, even when paused.
    pub fn run_steps(&mut self, step_count: u32) {
        for _ in 0..step_count {
            self.world.step();
            self.step_count += 1;
        }
    }

    pub fn advance(&mut self, elapsed: Duration) {
        self.remaining_seconds = (self.remaining_seconds + elapsed.as_secs_f64())
            .min(f64::from(MAXIMUM_STEPS_PER_FRAME) * STEP_SECONDS);
        while self.remaining_seconds >= STEP_SECONDS {
            self.run_steps(1);
            self.record_axle_crossings();
            self.remaining_seconds -= STEP_SECONDS;
        }
    }

    fn record_axle_crossings(&mut self) {
        for &event in &self.world.events {
            let Event::AxleCrossedNode { train, axle, node } = event;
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
                self.axle_crossings.push(AxleCrossing {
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

    pub fn take_axle_crossings(&mut self) -> Vec<AxleCrossing> {
        std::mem::take(&mut self.axle_crossings)
    }

    /// Since the start of the trip.
    pub fn elapsed_seconds(&self) -> f64 {
        self.step_count as f64 * STEP_SECONDS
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
        let deceleration = (deceleration + GRAVITY * gradient).max(slowest_deceleration);
        speed * delay_seconds + speed.powi(2) / (2.0 * deceleration)
    }

    /// Between the last two steps, so that movement stays smooth at any frame rate.
    pub fn place_vehicles(&self) -> Vec<PlacedVehicle> {
        let progress = self.remaining_seconds / STEP_SECONDS;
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

    /// The first body of the player's train is left out in the cab view: it would hide the line.
    pub fn model_instances(
        &self,
        placed_vehicles: &[PlacedVehicle],
        is_cab_view: bool,
    ) -> Vec<ModelInstance> {
        let mut instances = Vec::new();
        for placed in placed_vehicles {
            let shape = &self.world.trains[&placed.train].vehicles[placed.vehicle_index].shape;
            if !self.loaded_models.contains(&shape.model) {
                continue;
            }
            let is_leading_vehicle = placed.train == PLAYER_TRAIN && placed.vehicle_index == 0;
            let hidden_part = (is_cab_view && is_leading_vehicle).then_some(0);
            instances.extend(
                vehicle_parts(shape, &placed.placement)
                    .enumerate()
                    .filter(|(part_index, _)| Some(*part_index) != hidden_part)
                    .map(|(part_index, part)| ModelInstance {
                        instance_id: self.instance_id(placed, part_index),
                        model: shape.model.clone(),
                        node: Some(part.node.to_owned()),
                        position: part.pose.position
                            + part.pose.orientation * DVec3::Y * part.height,
                        orientation: part.pose.orientation.as_quat(),
                    }),
            );
        }
        instances
    }

    /// The same for a given part from one frame to the next, and never that of an earlier train.
    fn instance_id(&self, placed: &PlacedVehicle, part_index: usize) -> u64 {
        (u64::from(self.placed_train_count) << 48)
            | (u64::from(placed.train.0) << 32)
            | ((placed.vehicle_index as u64) << 16)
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

/// A node of the model of a vehicle, with its origin raised above the rails.
struct VehiclePart<'a> {
    node: &'a str,
    pose: &'a TrackPose,
    height: f64,
}

/// Always in the same order, which gives each part its number: bodies, then each bogie followed by
/// its two wheelsets.
fn vehicle_parts<'a>(
    shape: &'a VehicleShape,
    placement: &'a VehiclePlacement,
) -> impl Iterator<Item = VehiclePart<'a>> {
    let bodies = shape
        .bodies
        .iter()
        .zip(&placement.bodies)
        .map(|(body, pose)| VehiclePart {
            node: &body.node,
            pose,
            height: 0.0,
        });
    let bogies = shape
        .bogies
        .iter()
        .zip(&placement.bogies)
        .zip(placement.wheelsets.as_chunks::<2>().0)
        .flat_map(|((bogie, bogie_pose), wheelset_poses)| {
            let wheelset = move |index: usize| VehiclePart {
                node: &bogie.wheelset_nodes[index],
                pose: &wheelset_poses[index],
                height: bogie.wheel_diameter / 2.0,
            };
            let frame = VehiclePart {
                node: &bogie.node,
                pose: bogie_pose,
                height: 0.0,
            };
            [frame, wheelset(0), wheelset(1)]
        });
    bodies.chain(bogies)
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
