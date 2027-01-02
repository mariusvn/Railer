//! The moving arms and the red lights of the level crossings. A model whose name ends with
//! `level_crossing` works by itself: its road follows its Z axis, each arm is a node `half_barrier...`
//! drawn raised, with its origin on its axis, and its lights have the material `crossing_lamp_red`.

use std::sync::Arc;

use glam::{DVec3, Quat, Vec3};
use railer_sim::level_crossing::LevelCrossing;
use railer_sim::track::Track;

use crate::ModelData;
use crate::scene::{InstanceLight, ModelInstance, SignalLight};

const MODEL_ENDING: &str = "level_crossing";
const ARM_NODES: &str = "half_barrier";
const LAMP_MATERIAL: &str = "crossing_lamp_red";

/// Apart from the instances of trains, of placed objects, of the furniture and of the signals.
const CROSSING_INSTANCES: u64 = 0xFFFC << 48;
/// Between an arm drawn raised and the horizontal.
const RAISED_DEGREES: f32 = 82.0;
const RED: Vec3 = Vec3::new(1.0, 0.008, 0.0);
const FLASHES_PER_SECOND: f64 = 1.0;
/// For about two thirds of the light of a lamp to come or go.
const FILAMENT_SECONDS: f64 = 0.15;
/// Metres. Vertices closer than this belong to the same light.
const LIGHT_SPACING: f32 = 1.0;

/// What moves and shines in a model, in its axes.
#[derive(Debug, PartialEq)]
pub struct CrossingRig {
    nodes: Vec<RigNode>,
    lenses: Vec<Lens>,
    /// Both ends of the road, at the level of the rails.
    road: [Vec3; 2],
}

#[derive(Debug, PartialEq)]
struct RigNode {
    drawn_node: usize,
    translation: Vec3,
    rotation: Quat,
    scale: Vec3,
    /// Around its Z axis, in radians, to lower it. Zero for what does not move.
    largest_turn: f32,
}

#[derive(Debug, PartialEq)]
struct Lens {
    /// Of its outer face.
    center: Vec3,
    /// Towards the road users.
    direction: Vec3,
    radius: f32,
}

impl CrossingRig {
    /// Nothing for any other model.
    pub fn of(identifier: &str, model: &ModelData) -> Option<Self> {
        if !identifier.ends_with(MODEL_ENDING) {
            return None;
        }
        let position = |index: u32, base: i32| {
            Vec3::from(model.vertices[(index as i32 + base) as usize].position)
        };
        let lamp_material = model
            .summary
            .materials
            .iter()
            .position(|name| name == LAMP_MATERIAL);
        let mut nodes = Vec::new();
        let mut lights: Vec<Vec<Vec3>> = Vec::new();
        for (drawn_node, node) in model.drawn_nodes.iter().enumerate() {
            let (scale, rotation, translation) = node.transform.to_scale_rotation_translation();
            let mut highest = Vec3::ZERO;
            for primitive in &node.detail_levels[0].primitives {
                let range =
                    primitive.index_range.start as usize..primitive.index_range.end as usize;
                let corners = model.indices[range]
                    .iter()
                    .map(|index| position(*index, primitive.base_vertex));
                for corner in corners {
                    if corner.y > highest.y {
                        highest = corner;
                    }
                    if Some(primitive.material) == lamp_material {
                        let place = node.transform.transform_point3(corner);
                        let known = lights
                            .iter_mut()
                            .find(|light| light[0].distance(place) < LIGHT_SPACING);
                        match known {
                            Some(light) => light.push(place),
                            None => lights.push(vec![place]),
                        }
                    }
                }
            }
            // The end of an arm leans to the side where it goes down.
            let largest_turn = if node.name.starts_with(ARM_NODES) {
                -RAISED_DEGREES.to_radians().copysign(highest.x)
            } else {
                0.0
            };
            nodes.push(RigNode {
                drawn_node,
                translation,
                rotation,
                scale,
                largest_turn,
            });
        }
        let [_, _, first_z] = model.summary.minimum;
        let [_, _, last_z] = model.summary.maximum;
        Some(Self {
            nodes,
            lenses: find_lenses(&lights),
            road: [first_z, last_z].map(|z| Vec3::new(0.0, 0.0, z)),
        })
    }

    /// Both ends of the road, in the axes of the model.
    pub fn road(&self) -> [Vec3; 2] {
        self.road
    }

    /// `lowered_share` goes from 0, arms up, to 1.
    pub fn instances(
        &self,
        object: &ModelInstance,
        lowered_share: f64,
    ) -> impl Iterator<Item = ModelInstance> {
        self.nodes.iter().map(move |node| {
            let turn = Quat::from_rotation_z(node.largest_turn * lowered_share as f32);
            ModelInstance {
                instance_id: CROSSING_INSTANCES
                    | (u64::from(crossing_id(object)) << 8)
                    | node.drawn_node as u64,
                model: object.model,
                node: Some(node.drawn_node),
                position: placed(object, node.translation),
                orientation: object.orientation * node.rotation * turn,
                scale: node.scale,
                light: InstanceLight::default(),
            }
        })
    }

    /// Seen from the cab too, although they look at the road.
    pub fn lights(&self, object: &ModelInstance, level: f32) -> impl Iterator<Item = SignalLight> {
        self.lenses.iter().map(move |lens| SignalLight {
            position: placed(object, lens.center),
            direction: object.orientation * lens.direction,
            color: RED,
            radius: lens.radius,
            level,
            is_wide: true,
        })
    }
}

fn placed(object: &ModelInstance, position: Vec3) -> DVec3 {
    object.position + (object.orientation * position).as_dvec3()
}

/// The number of the object in the scenery.
pub fn crossing_id(object: &ModelInstance) -> u32 {
    object.instance_id as u32
}

/// Those of the scenery, open.
pub fn place_level_crossings(objects: &[ModelInstance], track: &Track) -> Vec<LevelCrossing> {
    objects
        .iter()
        .filter_map(|object| {
            let rig: &Arc<CrossingRig> = object.light.level_crossing.as_ref()?;
            let road = rig.road.map(|end| placed(object, end));
            let crossing = LevelCrossing::new(crossing_id(object), track, road);
            if crossing.segments().next().is_none() {
                log::warn!("level crossing {} is on no track", crossing.id);
            }
            Some(crossing)
        })
        .collect()
}

/// Of flashing lights, from 0 to 1. `seconds` is any clock.
pub fn flash_level(seconds: f64) -> f32 {
    let half_period = 0.5 / FLASHES_PER_SECOND;
    let since_change = seconds.rem_euclid(half_period);
    let left = (-since_change / FILAMENT_SECONDS).exp();
    let is_on = seconds.rem_euclid(2.0 * half_period) < half_period;
    (if is_on { 1.0 - left } else { left }) as f32
}

/// `lights` holds the vertices of each one. They look away from the middle of the crossing.
fn find_lenses(lights: &[Vec<Vec3>]) -> Vec<Lens> {
    let boxes: Vec<(Vec3, Vec3)> = lights
        .iter()
        .map(|vertices| {
            vertices.iter().fold(
                (Vec3::INFINITY, Vec3::NEG_INFINITY),
                |(low, high), vertex| (low.min(*vertex), high.max(*vertex)),
            )
        })
        .collect();
    let middle_z = boxes.iter().map(|(low, high)| low.z + high.z).sum::<f32>()
        / (2 * boxes.len().max(1)) as f32;
    boxes
        .into_iter()
        .map(|(low, high)| {
            let center = (low + high) / 2.0;
            let (direction, face) = if center.z > middle_z {
                (Vec3::Z, high.z)
            } else {
                (Vec3::NEG_Z, low.z)
            };
            Lens {
                center: center.with_z(face),
                direction,
                radius: (high.y - low.y) / 2.0,
            }
        })
        .collect()
}
