//! The cars of a trip: their traffic, in step with the world, and what the renderer shows of them.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, ensure};
use glam::{DQuat, DVec2, DVec3, Quat, Vec3, dvec3};
use railer_renderer::scene::{InstanceLight, Lamp, ModelId, ModelInstance, SignalLight};
use railer_renderer::{ModelData, read_model_file};
use railer_sim::world::World;
use serde::{Deserialize, Serialize};

use super::density_at;
use super::parked::{CarParks, ParkedCars};
use super::{
    CarKind, CarView, Conditions, RoadGround, RoadHeights, RoadNetwork, RoadTraffic, Turn,
};
use crate::background::{Background, Life};
use crate::dice::{roll, share};

const CARS_FOLDER: &str = "content-packs/cars";
const LIST_VERSION: u32 = 1;
const SEED: u64 = 0x6361_7273;

/// Apart from the instances of trains, of placed objects and of furniture.
const CAR_INSTANCES: u64 = 0xFFFB << 48;
const PARKED_INSTANCES: u64 = 0xFFF8 << 48;
/// Metres from the camera where the wheels are no longer drawn on their own.
const WHEEL_RANGE: f64 = 220.0;
/// The same for those that are parked, which hide each other.
const PARKED_WHEEL_RANGE: f64 = 90.0;
/// Metres. Lorries do not fit in the bays.
const LONGEST_PARKED: f64 = 5.5;

/// Metres of the viewer in one step of the world.
const CAMERA_JUMP: f64 = 100.0;

/// Luminances in cd/m2.
const BRAKE_LIGHT: f32 = 9_000.0;
const NIGHT_BRAKE_LIGHT: f32 = 900.0;
const TAIL_LIGHT: f32 = 90.0;
const TURN_SIGNAL: f32 = 9_000.0;
const NIGHT_TURN_SIGNAL: f32 = 1_200.0;
const FLASHES_PER_SECOND: f64 = 1.5;
const HEADLIGHT: f32 = 6_000.0;
/// Of the day running lights.
const DAY_LIGHT: f32 = 14_000.0;
/// Share of the night from which the lights are on.
const LIGHTS_ON: f32 = 0.15;
/// Cars whose headlights light the road, the nearest ones, and metres from the camera.
const MOST_BEAMS: usize = 6;
const BEAM_RANGE: f64 = 130.0;
/// Candelas.
const BEAM_INTENSITY: Vec3 = Vec3::new(2600.0, 2300.0, 1900.0);
/// Cars whose lights are still seen when they are smaller than a pixel. The signals of the line share the
/// same list, and come first.
const MOST_FAR_LIGHTS: usize = 14;
const MOST_SIGNAL_LIGHTS: usize = 56;
const FAR_LIGHT_RANGE: [f64; 2] = [90.0, 600.0];

/// A line of `cars.ron`. Lengths are in metres, along the car from the origin of its model.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CarDescription {
    /// Of its folder.
    pub name: String,
    pub weight: u32,
    pub front_bumper: f64,
    pub rear_bumper: f64,
    pub front_axle: f64,
    pub rear_axle: f64,
    pub wheel_radius: f64,
    pub paints: Vec<Paint>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Paint {
    /// In sRGB, on 8 bits.
    pub color: [u8; 3],
    pub weight: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CarsFile {
    version: u32,
    cars: Vec<CarDescription>,
}

/// A kind of car, and the parts of its model.
#[derive(Clone)]
pub struct CarModel {
    pub description: CarDescription,
    model: ModelId,
    body: usize,
    /// The drawn node and the place of each wheel.
    wheels: Vec<(usize, Vec3)>,
    headlights: Option<usize>,
    tail_lights: Option<usize>,
    brake_lights: Option<usize>,
    /// On the left, then on the right.
    turn_signals: [Option<usize>; 2],
}

/// Reads the list and the models. `add` gives each one to the renderer.
pub fn read_cars(
    mut add: impl FnMut(ModelData) -> anyhow::Result<ModelId>,
) -> anyhow::Result<Vec<CarModel>> {
    let folder = Path::new(CARS_FOLDER);
    let list_path = folder.join("cars.ron");
    let list: CarsFile = fs::read_to_string(&list_path)
        .map_err(anyhow::Error::from)
        .and_then(|text| Ok(ron::from_str(&text)?))
        .with_context(|| format!("invalid file {}", list_path.display()))?;
    ensure!(
        list.version == LIST_VERSION,
        "{} has version {}, this game reads version {LIST_VERSION}",
        list_path.display(),
        list.version
    );
    list.cars
        .into_iter()
        .map(|description| {
            ensure!(
                !description.paints.is_empty() && description.wheel_radius > 0.0,
                "{}: expected a colour and a wheel",
                description.name
            );
            let path = folder.join(&description.name).join("model.glb");
            let data = read_model_file(&format!("cars/{}", description.name), &path)?;
            let nodes = &data.drawn_nodes;
            let body = nodes
                .iter()
                .position(|node| node.name == "body")
                .with_context(|| format!("{} has no body", path.display()))?;
            let wheels = nodes
                .iter()
                .enumerate()
                .filter(|(_, node)| node.name.starts_with("wheel"))
                .map(|(index, node)| (index, node.transform.w_axis.truncate()))
                .collect();
            let material = |name: &str| {
                let mut names = data.summary.materials.iter();
                names.position(|known| known == name)
            };
            let turn_signals = ["car_signal_left", "car_signal_right"].map(material);
            if turn_signals.contains(&None) {
                log::warn!(
                    "{} never flashes: run assets/cars/build_cars.py again",
                    path.display()
                );
            }
            Ok(CarModel {
                body,
                wheels,
                headlights: material("car_headlight"),
                tail_lights: material("car_tail_light"),
                brake_lights: material("car_brake_light"),
                turn_signals,
                model: add(data)?,
                description,
            })
        })
        .collect()
}

/// What the image needs to know.
pub struct CarView3d<'a> {
    pub camera: DVec3,
    /// From 0 by day to 1.
    pub night_share: f32,
    /// Between the last two steps of the simulation.
    pub progress: f64,
    /// Of the clock of the lights that flash.
    pub seconds: f64,
    pub instances: &'a mut Vec<ModelInstance>,
    pub lamps: &'a mut Vec<Lamp>,
    pub signal_lights: &'a mut Vec<SignalLight>,
}

/// What the cars see of the world.
pub struct RoadSurroundings {
    viewer: DVec2,
    clock_seconds: f64,
    density: f64,
    most_cars: usize,
    /// The level crossings whose lights are on.
    closed_crossings: Vec<u32>,
}

impl RoadSurroundings {
    fn of(world: &World, density: f64, most_cars: usize) -> Self {
        let viewer = world.traffic.viewer.unwrap_or_default();
        let crossings = world.level_crossings.iter();
        Self {
            viewer: DVec2::new(viewer.x, viewer.z),
            clock_seconds: world.clock_seconds(),
            density,
            most_cars,
            closed_crossings: crossings
                .filter(|crossing| crossing.are_lights_on())
                .map(|crossing| crossing.id)
                .collect(),
        }
    }

    fn look(&self, use_conditions: impl FnOnce(&Conditions<'_>)) {
        use_conditions(&Conditions {
            viewer: self.viewer,
            clock_seconds: self.clock_seconds,
            density: self.density,
            most_cars: self.most_cars,
            are_lights_on: &|id| self.closed_crossings.contains(&id),
        });
    }
}

impl Life for RoadTraffic {
    type Surroundings = RoadSurroundings;

    fn tick(&mut self, around: &RoadSurroundings) {
        around.look(|conditions| self.step(conditions));
    }

    fn shown(&self) -> Self {
        self.shown()
    }
}

/// Nothing of it is saved.
pub struct RoadCars {
    models: Vec<CarModel>,
    network: Option<Arc<RoadNetwork>>,
    traffic: Option<Background<RoadTraffic>>,
    /// Of the part of the network that was just loaded. The cars keep the roads of the one before, which go
    /// far enough, until nobody can see the change.
    next_network: Option<Arc<RoadNetwork>>,
    /// At the last step.
    viewer: DVec3,
    heights: RoadHeights,
    car_parks: Arc<CarParks>,
    parked: ParkedCars,
    /// Of the trip, from 0 by night to 1: nobody comes or leaves during it.
    day_share: f64,
    /// 1 is usual, 0 empties the roads.
    pub density: f64,
    /// From the quality level.
    pub most_cars: usize,
    /// Nobody has come yet.
    is_new: bool,
}

impl Default for RoadCars {
    fn default() -> Self {
        Self {
            models: Vec::new(),
            network: None,
            traffic: None,
            next_network: None,
            viewer: DVec3::ZERO,
            heights: RoadHeights::default(),
            car_parks: Arc::default(),
            parked: ParkedCars::default(),
            day_share: 1.0,
            density: 1.0,
            most_cars: 80,
            is_new: true,
        }
    }
}

#[derive(Serialize)]
pub struct CarReport {
    pub id: u64,
    pub kind: String,
    pub position: [f64; 3],
    /// Clockwise from the north.
    pub heading_degrees: f64,
    pub kilometres_per_hour: f64,
    pub is_braking: bool,
    /// Where its lights say that it turns.
    pub turn: Option<Turn>,
    /// The level crossing that it is on.
    pub crossing: Option<u32>,
}

impl RoadCars {
    /// Nobody drives before there are models.
    pub fn set_models(&mut self, models: Vec<CarModel>) {
        self.models = models;
        self.restart();
    }

    /// For a new trip, or without roads for none.
    pub fn set_network(
        &mut self,
        network: Option<Arc<RoadNetwork>>,
        car_parks: Option<Arc<CarParks>>,
    ) {
        self.car_parks = car_parks.unwrap_or_default();
        self.network = network.filter(|network| !network.is_empty());
        self.next_network = None;
        self.heights = RoadHeights::default();
        self.restart();
    }

    /// For another part of the same network.
    pub fn change_network(&mut self, network: Arc<RoadNetwork>, car_parks: Arc<CarParks>) {
        // The same cars stand on the car parks that both have.
        self.car_parks = car_parks;
        self.parked.choose_again();
        self.next_network = Some(network);
    }

    /// Takes the roads of the next part of the network, once no car is there to vanish.
    fn change_roads(&mut self, world: &World) {
        let viewer = world.traffic.viewer.unwrap_or_default();
        let has_jumped = viewer.distance(self.viewer) > CAMERA_JUMP;
        self.viewer = viewer;
        let is_empty = self
            .traffic
            .as_ref()
            .is_none_or(|traffic| traffic.is_empty());
        if self.next_network.is_none() || !(is_empty || has_jumped) {
            return;
        }
        let network = self.next_network.take();
        let car_parks = Arc::clone(&self.car_parks);
        self.set_network(network, Some(car_parks));
        if has_jumped {
            return;
        }
        self.settle_quietly(world);
    }

    fn settle_quietly(&mut self, world: &World) {
        self.is_new = false;
        let around = RoadSurroundings::of(world, self.density, self.most_cars);
        if let Some(traffic) = &mut self.traffic {
            traffic.change(|traffic| around.look(|conditions| traffic.start_empty(conditions)));
        }
    }

    pub fn set_density(&mut self, density: f64) {
        self.density = density;
        self.restart();
    }

    fn restart(&mut self) {
        self.is_new = true;
        self.parked.clear();
        self.traffic = self
            .network
            .as_ref()
            .filter(|_| !self.models.is_empty())
            .map(|network| {
                let kinds = self.models.iter().map(CarModel::kind).collect();
                Background::new(RoadTraffic::new(Arc::clone(network), kinds, SEED))
            });
    }

    /// After each step of the world.
    pub fn step(&mut self, world: &World) {
        self.change_roads(world);
        self.settle(world, false);
        let (density, most_cars) = (self.density, self.most_cars);
        if let Some(traffic) = &mut self.traffic {
            traffic.step(|| RoadSurroundings::of(world, density, most_cars));
        }
    }

    /// Before the first step of a trip, for a game that is paused.
    pub fn settle(&mut self, world: &World, is_elsewhere: bool) {
        if self.is_new {
            self.day_share = density_at(world.clock_seconds());
        } else if !is_elsewhere {
            return;
        }
        self.is_new = false;
        let around = RoadSurroundings::of(world, self.density, self.most_cars);
        if let Some(traffic) = &mut self.traffic {
            traffic.change(|traffic| traffic.tick(&around));
        }
    }

    /// Once for each image, before `add_to_scene`.
    pub fn find_heights(&mut self, camera: DVec3, ground: &impl RoadGround) {
        if !self.models.is_empty() && !self.is_new {
            let weights: Vec<u32> = self
                .models
                .iter()
                .map(|model| {
                    let fits = model.kind().length < LONGEST_PARKED;
                    if fits { model.description.weight } else { 0 }
                })
                .collect();
            self.parked.update(
                &self.car_parks,
                camera,
                (&weights, self.most_cars),
                (self.density, self.day_share),
                ground,
            );
        }
        let Some(traffic) = &self.traffic else {
            return;
        };
        let places = traffic.cars(1.0).flat_map(|car| car.places);
        let viewer = DVec2::new(camera.x, camera.z);
        self.heights
            .prepare(traffic.network(), places, viewer, ground);
    }

    /// Where the origin of the model of a car is, and its axes. Nothing before the ground is known there.
    fn pose(&self, car: &CarView) -> Option<(DVec3, DQuat)> {
        let description = &self.models[car.kind].description;
        let [front, rear] = [(car.front_axle, 0), (car.rear_axle, 1)].map(|(place, axle)| {
            let height = self.heights.height(car.places[axle])?;
            Some(dvec3(place.x, height, place.y))
        });
        let (front, rear) = (front?, rear?);
        let forward = (front - rear).try_normalize()?;
        let left = DVec3::Y.cross(forward).try_normalize()?;
        let axes = glam::DMat3::from_cols(left, forward.cross(left), forward);
        Some((
            rear - forward * description.rear_axle,
            DQuat::from_mat3(&axes),
        ))
    }

    fn add_parked(&self, view: &mut CarView3d<'_>) {
        for car in &self.parked.cars {
            let model = &self.models[car.kind];
            let description = &model.description;
            // From the middle of the car to the origin of its model.
            let middle = f64::midpoint(description.front_bumper, description.rear_bumper);
            let position = car.middle - car.orientation * DVec3::Z * middle;
            let orientation = car.orientation.as_quat();
            let instance = |part: u64, node, position, light| ModelInstance {
                instance_id: PARKED_INSTANCES | (car.id << 8) | part,
                model: model.model,
                node: Some(node),
                position,
                orientation,
                scale: Vec3::ONE,
                light,
            };
            let paint = InstanceLight {
                tint: Some(model.tint(car.id)),
                ..InstanceLight::default()
            };
            view.instances
                .push(instance(0, model.body, position, paint));
            if position.distance(view.camera) < PARKED_WHEEL_RANGE {
                for (index, (node, place)) in model.wheels.iter().enumerate() {
                    let position = position + car.orientation * place.as_dvec3();
                    let light = InstanceLight::default();
                    view.instances
                        .push(instance(index as u64 + 1, *node, position, light));
                }
            }
        }
    }

    pub fn parked_count(&self) -> usize {
        self.parked.cars.len()
    }

    pub fn add_to_scene(&self, view: &mut CarView3d<'_>) {
        self.add_parked(view);
        let Some(traffic) = &self.traffic else {
            return;
        };
        let has_lights = view.night_share > LIGHTS_ON;
        let mut lit_cars = Vec::new();
        for car in traffic.cars(traffic.share(view.progress)) {
            let Some((position, orientation)) = self.pose(&car) else {
                continue;
            };
            let model = &self.models[car.kind];
            let distance = position.distance(view.camera);
            let orientation32 = orientation.as_quat();
            let light = model.light(&car, has_lights, view.seconds);
            let instance = |part: u64, node, position, orientation| ModelInstance {
                instance_id: CAR_INSTANCES | (car.id << 8) | part,
                model: model.model,
                node: Some(node),
                position,
                orientation,
                scale: Vec3::ONE,
                light: InstanceLight::default(),
            };
            view.instances.push(ModelInstance {
                light,
                ..instance(0, model.body, position, orientation32)
            });
            if distance < WHEEL_RANGE {
                let turn = (car.travelled / model.description.wheel_radius)
                    .rem_euclid(std::f64::consts::TAU) as f32;
                for (index, (node, place)) in model.wheels.iter().enumerate() {
                    let is_front = f64::from(place.z) > model.description.rear_axle + 0.5;
                    let steering = if is_front { car.steering as f32 } else { 0.0 };
                    view.instances.push(instance(
                        index as u64 + 1,
                        *node,
                        position + orientation * place.as_dvec3(),
                        orientation32
                            * Quat::from_rotation_y(steering)
                            * Quat::from_rotation_x(turn),
                    ));
                }
            }
            if has_lights {
                lit_cars.push((distance, position, orientation, car.kind, car.is_braking));
            }
        }
        lit_cars.sort_by(|(first, ..), (second, ..)| first.total_cmp(second));
        let nearest = lit_cars
            .iter()
            .filter(|(distance, ..)| *distance < BEAM_RANGE)
            .take(MOST_BEAMS);
        for (_, position, orientation, kind, _) in nearest {
            let front = self.models[*kind].description.front_bumper;
            view.lamps.push(Lamp {
                position: *position + *orientation * dvec3(0.0, 0.65, front + 0.1),
                direction: (*orientation * dvec3(0.0, -0.09, 1.0))
                    .normalize()
                    .as_vec3(),
                intensity: BEAM_INTENSITY * view.night_share,
                range: 45.0,
                outer_cosine: 0.86,
                focus: 4.0,
            });
        }
        let room = MOST_SIGNAL_LIGHTS.saturating_sub(view.signal_lights.len());
        let far = lit_cars
            .iter()
            .filter(|(distance, ..)| (FAR_LIGHT_RANGE[0]..FAR_LIGHT_RANGE[1]).contains(distance))
            .take(MOST_FAR_LIGHTS.min(room / 2));
        let far_lights: Vec<SignalLight> = far
            .flat_map(|(_, position, orientation, kind, is_braking)| {
                let description = &self.models[*kind].description;
                let light = |along: f64, sign: f64, color: Vec3, level: f32| SignalLight {
                    position: *position + *orientation * dvec3(0.0, 0.7, along),
                    direction: (*orientation * DVec3::Z * sign).as_vec3(),
                    color,
                    radius: 0.07,
                    level: level * view.night_share,
                    is_wide: true,
                };
                [
                    light(
                        description.front_bumper + 0.05,
                        1.0,
                        Vec3::new(1.0, 0.93, 0.8),
                        0.5,
                    ),
                    light(
                        description.rear_bumper - 0.05,
                        -1.0,
                        Vec3::new(1.0, 0.01, 0.0),
                        if *is_braking { 0.3 } else { 0.06 },
                    ),
                ]
            })
            .collect();
        view.signal_lights.extend(far_lights);
    }

    /// The nearest to a place first.
    pub fn reports(&self, place: DVec3) -> Vec<CarReport> {
        let Some(traffic) = &self.traffic else {
            return Vec::new();
        };
        let mut reports: Vec<(f64, CarReport)> = traffic
            .cars(1.0)
            .map(|car| {
                let pose = self.pose(&car);
                let position = pose.map_or(
                    dvec3(car.front_axle.x, f64::NAN, car.front_axle.y),
                    |(position, _)| position,
                );
                let along = car.front_axle - car.rear_axle;
                let report = CarReport {
                    id: car.id,
                    kind: self.models[car.kind].description.name.clone(),
                    position: position.to_array(),
                    heading_degrees: along.x.atan2(-along.y).to_degrees().rem_euclid(360.0),
                    kilometres_per_hour: car.speed * 3.6,
                    is_braking: car.is_braking,
                    turn: car.turn,
                    crossing: car.crossing,
                };
                let distance = DVec2::new(place.x, place.z).distance(car.front_axle);
                (distance, report)
            })
            .collect();
        reports.sort_by(|(first, _), (second, _)| first.total_cmp(second));
        reports.into_iter().map(|(_, report)| report).collect()
    }
}

impl CarModel {
    fn kind(&self) -> CarKind {
        let description = &self.description;
        CarKind {
            length: description.front_bumper - description.rear_bumper,
            wheelbase: description.front_axle - description.rear_axle,
            front_axle: description.front_bumper - description.front_axle,
            weight: description.weight,
            paint_count: description.paints.len(),
        }
    }

    fn light(&self, car: &CarView, has_lights: bool, seconds: f64) -> InstanceLight {
        let luminance = |by_night: f32, by_day: f32| if has_lights { by_night } else { by_day };
        let brake = if car.is_braking {
            luminance(NIGHT_BRAKE_LIGHT, BRAKE_LIGHT)
        } else {
            luminance(TAIL_LIGHT, 0.0)
        };
        // Not all together.
        let flash = (seconds * FLASHES_PER_SECOND + share(&[SEED, car.id])).rem_euclid(1.0);
        let [left, right] = [Turn::Left, Turn::Right].map(|side| {
            let is_on = car.turn == Some(side) && flash < 0.5;
            if is_on {
                luminance(NIGHT_TURN_SIGNAL, TURN_SIGNAL)
            } else {
                0.0
            }
        });
        let lamps = [
            (self.turn_signals[0], left),
            (self.turn_signals[1], right),
            (self.headlights, luminance(HEADLIGHT, DAY_LIGHT)),
            (self.tail_lights, luminance(TAIL_LIGHT, 0.0)),
            (self.brake_lights, brake),
        ]
        .into_iter()
        .filter_map(|(material, luminance)| Some((material?, luminance)))
        .collect();
        InstanceLight {
            lamps,
            tint: Some(self.tint(car.id)),
            ..InstanceLight::default()
        }
    }

    /// Of this car for life, the common colours more often.
    fn tint(&self, id: u64) -> [f32; 3] {
        let paints = &self.description.paints;
        let total: u32 = paints.iter().map(|paint| paint.weight).sum();
        let mut chance = (roll(&[SEED, id]) % u64::from(total.max(1))) as u32;
        let paint = paints.iter().find(|paint| {
            let is_chosen = chance < paint.weight;
            chance = chance.saturating_sub(paint.weight);
            is_chosen
        });
        let color = paint.unwrap_or(&paints[0]).color;
        color.map(|channel| {
            let value = f32::from(channel) / 255.0;
            if value <= 0.040_45 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        })
    }
}
