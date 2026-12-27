//! Runs the simulation at its fixed step, and turns its trains into model instances.

use std::path::Path;
use std::time::Duration;

use anyhow::{Context, ensure};
use glam::DVec3;
use railer_sim::format::read_file;
use railer_sim::format::track::{SegmentId, TrackFile};
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::track::{Direction, Path as TrackPath, Track, TrackPose, TrackPosition};
use railer_sim::train::{Train, TrainId, VehicleShape};
use railer_sim::world::{STEP_SECONDS, World};
use serde::Deserialize;

use crate::renderer::Renderer;
use crate::scene::ModelInstance;

/// After a long pause the simulation slows down rather than trying to catch up at once.
const MAXIMUM_STEPS_PER_FRAME: u32 = 20;

const PLAYER_TRAIN: TrainId = TrainId(1);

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

pub struct Simulation {
    pub world: World,
    pub is_paused: bool,
    /// Time not simulated yet, always shorter than a step after `advance`.
    remaining_seconds: f64,
}

impl Simulation {
    pub fn new(track: Track) -> Self {
        Self {
            world: World::new(track),
            is_paused: false,
            remaining_seconds: 0.0,
        }
    }

    /// Replaces the player's train, and loads the models it needs.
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
        let vehicle_files = request
            .vehicles
            .iter()
            .map(|name| load_vehicle(name))
            .collect::<anyhow::Result<Vec<VehicleFile>>>()?;
        let path = find_path(&self.world.track, &request.segments)?;
        for shape in vehicle_files.iter().map(|file| &file.shape) {
            if !renderer
                .models()
                .any(|model| model.identifier == shape.model)
            {
                let model_path = Path::new("content-packs")
                    .join(&shape.model)
                    .join("model.glb");
                renderer.load_model(&shape.model, &model_path)?;
            }
        }
        let mut train = Train::new(
            path,
            request.front_distance,
            &vehicle_files.iter().collect::<Vec<_>>(),
        )?;
        for vehicle in &mut train.vehicles {
            vehicle.speed = request.speed_kilometres_per_hour / 3.6;
        }
        self.world.trains.insert(PLAYER_TRAIN, train);
        Ok(())
    }

    /// Advances by an exact number of steps, even when paused.
    pub fn run_steps(&mut self, step_count: u32) {
        for _ in 0..step_count {
            self.world.step();
        }
    }

    pub fn advance(&mut self, elapsed: Duration) {
        if self.is_paused {
            return;
        }
        self.remaining_seconds = (self.remaining_seconds + elapsed.as_secs_f64())
            .min(f64::from(MAXIMUM_STEPS_PER_FRAME) * STEP_SECONDS);
        while self.remaining_seconds >= STEP_SECONDS {
            self.world.step();
            self.remaining_seconds -= STEP_SECONDS;
        }
    }

    /// Between the last two steps, so that movement stays smooth at any frame rate.
    pub fn model_instances(&self) -> Vec<ModelInstance> {
        let progress = self.remaining_seconds / STEP_SECONDS;
        let mut instances = Vec::new();
        for train in self.world.trains.values() {
            for vehicle in &train.vehicles {
                let shape = &vehicle.shape;
                let placement = shape.place(
                    &self.world.track,
                    &train.path,
                    vehicle.interpolated_front_distance(progress),
                );
                for (body, pose) in shape.bodies.iter().zip(&placement.bodies) {
                    instances.push(node_instance(shape, &body.node, pose, 0.0));
                }
                for (index, bogie) in shape.bogies.iter().enumerate() {
                    instances.push(node_instance(
                        shape,
                        &bogie.node,
                        &placement.bogies[index],
                        0.0,
                    ));
                    for (axle, node) in bogie.wheelset_nodes.iter().enumerate() {
                        instances.push(node_instance(
                            shape,
                            node,
                            &placement.wheelsets[index * 2 + axle],
                            bogie.wheel_diameter / 2.0,
                        ));
                    }
                }
            }
        }
        // Stable from one frame to the next, as the renderer follows each part's movement.
        for (instance, instance_id) in instances.iter_mut().zip(0..) {
            instance.instance_id = instance_id;
        }
        instances
    }
}

fn node_instance(shape: &VehicleShape, node: &str, pose: &TrackPose, height: f64) -> ModelInstance {
    ModelInstance {
        instance_id: 0,
        model: shape.model.clone(),
        node: Some(node.to_owned()),
        position: pose.position + pose.orientation * DVec3::Y * height,
        orientation: pose.orientation.as_quat(),
    }
}

pub fn load_track(route_directory: &Path) -> anyhow::Result<(TrackFile, Track)> {
    let path = route_directory.join("track.ron");
    let file: TrackFile = read_file(&path)?;
    let track = Track::new(&file).with_context(|| format!("invalid file {}", path.display()))?;
    Ok((file, track))
}

fn load_vehicle(name: &str) -> anyhow::Result<VehicleFile> {
    ensure!(
        !name.is_empty()
            && name
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_'),
        "vehicle {name:?}: expected lowercase letters, digits and underscores"
    );
    read_file(&Path::new("content/vehicles").join(name).join("vehicle.ron"))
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
