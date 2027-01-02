//! Places every node of a vehicle model: the bodies, the bogies and the wheels on the track, then the
//! doors, the pantograph and the wipers on them, as `vehicle.ron` describes. Names are only looked up
//! once, when the train is placed.

use std::f64::consts::{PI, TAU};
use std::sync::Arc;

use glam::{DQuat, DVec3};
use railer_sim::format::vehicle::{
    AnimationDriver, NodeAnimation, NodeMovement, VehicleEnd, VehicleFile,
};
use railer_sim::goods::Goods;
use railer_sim::track::TrackPose;
use railer_sim::train::{PartPositions, Vehicle, VehiclePlacement};

use crate::scene::ModelId;
use crate::{INTERIOR_NODES, ModelSummary, NodeSummary};

// shortcut: the height of the wire that track_mesh.rs draws everywhere, until routes describe their
// overhead line.
const CONTACT_WIRE_HEIGHT: f64 = 5.5;
/// In cd/m2. The lamps are much brighter, but only towards the track.
const HEADLIGHT_LUMINANCE: f32 = 25_000.0;
const TAIL_LIGHT_LUMINANCE: f32 = 8_000.0;
// shortcut: the usual height of the lower lamps above the rails, until a vehicle needs another one.
const LAMP_HEIGHT: f64 = 1.7;
/// Start of the names of the materials inside a vehicle.
const INTERIOR_MATERIALS: &str = "interior_";
/// Of the ceiling lights of the passengers.
const SALOON_LIGHT_MATERIAL: &str = "saloon_light";

/// The nodes of a vehicle model, ready to be placed at every frame.
pub struct VehicleRig {
    pub model: ModelId,
    /// Numbers of the materials that the lamps of the passengers light.
    pub interior_materials: Arc<[usize]>,
    /// Number of the material of their ceiling lights.
    pub saloon_light: Option<usize>,
    /// Parents come before their children.
    nodes: Vec<RigNode>,
}

struct RigNode {
    name: String,
    /// See `ModelInstance::node`.
    drawn_node: Option<usize>,
    base: NodeBase,
    animation: Option<(AnimationDriver, NodeMovement)>,
    lamps: Option<Lamps>,
    /// Middle and half length of a saloon, in the axes of the node.
    saloon: Option<(DVec3, f64)>,
    /// Only drawn with one of these on board. Empty for what is always there.
    shown_with: Vec<Goods>,
}

/// What a node stands on. The numbers are those of `VehiclePlacement`.
enum NodeBase {
    Body(usize),
    Bogie(usize),
    Wheelset {
        index: usize,
        radius: f64,
    },
    /// Halfway between the two others of this bogie.
    MiddleWheelset {
        bogie: usize,
        radius: f64,
    },
    Node {
        /// In `VehicleRig::nodes`.
        parent: usize,
        translation: DVec3,
        rotation: DQuat,
    },
}

/// Numbers of materials of the model.
struct Lamps {
    end: VehicleEnd,
    headlight: usize,
    tail_light: usize,
    /// In front of the middle of the lamps, in the axes of the node.
    position: DVec3,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EndLight {
    Off,
    Headlights,
    TailLights,
}

/// What decides of the shape of a vehicle in one frame.
pub struct VehicleMotion<'a> {
    pub placement: &'a VehiclePlacement,
    /// Along the path. Turns the wheels.
    pub front_distance: f64,
    pub parts: PartPositions,
    /// For the animations driven by a declared value.
    pub vehicle: Option<&'a Vehicle>,
}

/// A node to draw.
pub struct PlacedNode {
    /// In the vehicle: tells the parts apart when a model node is used several times.
    pub index: usize,
    pub drawn_node: usize,
    pub pose: TrackPose,
    pub lamps: Vec<(usize, f32)>,
    pub end: Option<LitEnd>,
    /// Where the passengers are, for the node that holds the inside of a car.
    pub saloon: Option<Saloon>,
}

pub struct Saloon {
    /// In its middle, with the axes of the car.
    pub pose: TrackPose,
    /// Metres.
    pub half_length: f64,
}

/// The end of a vehicle that carries lamps.
pub struct LitEnd {
    pub light: EndLight,
    /// In the middle of the lamps. The Z axis goes away from the vehicle.
    pub pose: TrackPose,
}

/// A node that stands on another one.
pub fn child_pose(parent: TrackPose, translation: DVec3, rotation: DQuat) -> TrackPose {
    TrackPose {
        position: parent.position + parent.orientation * translation,
        orientation: (parent.orientation * rotation).normalize(),
    }
}

impl VehicleRig {
    pub fn new(folder: &str, file: &VehicleFile, id: ModelId, model: &ModelSummary) -> Self {
        let shape = &file.shape;
        let bodies = shape
            .bodies
            .iter()
            .enumerate()
            .map(|(index, body)| (&body.node, NodeBase::Body(index)));
        let bogies = shape.bogies.iter().enumerate().flat_map(|(index, bogie)| {
            let wheelset = |side: usize| {
                let base = NodeBase::Wheelset {
                    index: 2 * index + side,
                    radius: bogie.wheel_diameter / 2.0,
                };
                (&bogie.wheelset_nodes[side], base)
            };
            let middle = bogie.middle_wheelset_node.as_ref().map(|node| {
                let base = NodeBase::MiddleWheelset {
                    bogie: index,
                    radius: bogie.wheel_diameter / 2.0,
                };
                (node, base)
            });
            [
                (&bogie.node, NodeBase::Bogie(index)),
                wheelset(0),
                wheelset(1),
            ]
            .into_iter()
            .chain(middle)
        });
        let placed_nodes: Vec<(&String, NodeBase)> = bodies.chain(bogies).collect();
        let is_placed: Vec<bool> = model
            .nodes
            .iter()
            .map(|node| placed_nodes.iter().any(|(name, _)| **name == node.name))
            .collect();

        let mut builder = RigBuilder {
            file,
            model,
            is_placed,
            nodes: Vec::new(),
        };
        for (name, base) in placed_nodes {
            match model.nodes.iter().position(|node| node.name == *name) {
                Some(model_index) => builder.add(model_index, base),
                None => log::warn!(
                    "{folder}: node {name} of vehicle.ron is not in the model {}",
                    model.identifier
                ),
            }
        }
        let rig = Self {
            model: id,
            interior_materials: model
                .materials
                .iter()
                .enumerate()
                .filter(|(_, name)| name.starts_with(INTERIOR_MATERIALS))
                .map(|(index, _)| index)
                .collect(),
            saloon_light: model
                .materials
                .iter()
                .position(|name| name == SALOON_LIGHT_MATERIAL),
            nodes: builder.nodes,
        };
        let named_nodes = file
            .animations
            .iter()
            .flat_map(|animation| &animation.nodes)
            .chain(file.lamps.iter().map(|lamps| &lamps.node))
            .chain(file.loads.iter().flat_map(|load| &load.nodes));
        for name in named_nodes {
            if !rig.nodes.iter().any(|node| node.name == *name) {
                log::warn!(
                    "{folder}: node {name}, animated, lit or loaded by vehicle.ron, is not placed with the model {}",
                    model.identifier
                );
            }
        }
        rig
    }

    /// For the cab view, one answer per node: hides those of the list and all they carry, but the
    /// wipers, which the driver sees through the windscreen. The names are those of the front end:
    /// in the cab at the rear end, a named body stands for the one at the same place from the rear,
    /// and the part with the lamps of the front end for the one with those of the rear end.
    pub fn named(&self, names: &[String], cab_end: VehicleEnd) -> Vec<bool> {
        for name in names {
            if !self.nodes.iter().any(|node| node.name == *name) {
                log::warn!("hidden_exterior_nodes: the vehicle has no node {name}");
            }
        }
        let has_lamps_of = |node: &RigNode, end: VehicleEnd| {
            node.lamps.as_ref().is_some_and(|lamps| lamps.end == end)
        };
        let is_front_listed = self
            .nodes
            .iter()
            .any(|node| has_lamps_of(node, VehicleEnd::Front) && names.contains(&node.name));
        let mut is_hidden: Vec<bool> = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            let is_wiper = matches!(
                node.animation,
                Some((AnimationDriver::Wipers | AnimationDriver::RearWipers, _))
            );
            let is_carrier_hidden = match node.base {
                NodeBase::Node { parent, .. } => is_hidden[parent],
                _ => false,
            };
            let is_listed = match (cab_end, &node.base) {
                (VehicleEnd::Front, _) => names.contains(&node.name),
                (VehicleEnd::Rear, NodeBase::Body(index)) => self.nodes.iter().any(|front| {
                    matches!(front.base, NodeBase::Body(front_index)
                        if front_index + index == self.last_body())
                        && names.contains(&front.name)
                }),
                // shortcut: of the parts of a body, only the one with the lamps, until a cab hides others.
                (VehicleEnd::Rear, _) => is_front_listed && has_lamps_of(node, VehicleEnd::Rear),
            };
            is_hidden.push(is_listed || (is_carrier_hidden && !is_wiper));
        }
        is_hidden
    }

    fn last_body(&self) -> usize {
        let body_index = |node: &RigNode| match node.base {
            NodeBase::Body(index) => Some(index),
            _ => None,
        };
        self.nodes.iter().filter_map(body_index).max().unwrap_or(0)
    }

    /// For the cab view of a train without a cab model: hides the body of the cab and all it carries.
    pub fn on_leading_body(&self, cab_end: VehicleEnd) -> Vec<bool> {
        let cab_body = match cab_end {
            VehicleEnd::Front => 0,
            VehicleEnd::Rear => self.last_body(),
        };
        let mut is_carried = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            is_carried.push(match node.base {
                NodeBase::Body(index) => index == cab_body,
                NodeBase::Node { parent, .. } => is_carried[parent],
                NodeBase::Bogie(_)
                | NodeBase::Wheelset { .. }
                | NodeBase::MiddleWheelset { .. } => false,
            });
        }
        is_carried
    }

    /// `poses` is only lent, to use the same memory for every vehicle.
    pub fn place<'a>(
        &'a self,
        motion: &VehicleMotion,
        end_light: impl Fn(VehicleEnd) -> EndLight + 'a,
        poses: &'a mut Vec<TrackPose>,
    ) -> impl Iterator<Item = PlacedNode> + 'a {
        poses.clear();
        for node in &self.nodes {
            let placement = motion.placement;
            let mut pose = match node.base {
                NodeBase::Body(index) => placement.bodies[index],
                NodeBase::Bogie(index) => placement.bogies[index],
                NodeBase::Wheelset { index, radius } => {
                    rolling(placement.wheelsets[index], radius, motion.front_distance)
                }
                NodeBase::MiddleWheelset { bogie, radius } => {
                    rolling(placement.bogies[bogie], radius, motion.front_distance)
                }
                NodeBase::Node {
                    parent,
                    translation,
                    rotation,
                } => child_pose(poses[parent], translation, rotation),
            };
            if let Some((driver, movement)) = &node.animation {
                let (translation, rotation) = moved(movement, driver, motion);
                pose = child_pose(pose, translation, rotation);
            }
            poses.push(pose);
        }
        let goods = motion.vehicle.and_then(Vehicle::goods);
        self.nodes
            .iter()
            .zip(&*poses)
            .enumerate()
            .filter(move |(_, (node, _))| {
                node.shown_with.is_empty()
                    || goods.is_some_and(|goods| node.shown_with.contains(&goods))
            })
            .filter_map(move |(index, (node, pose))| {
                Some(PlacedNode {
                    index,
                    drawn_node: node.drawn_node?,
                    pose: *pose,
                    lamps: node
                        .lamps
                        .as_ref()
                        .map_or_else(Vec::new, |lamps| lamps.luminances(end_light(lamps.end))),
                    end: node.lamps.as_ref().map(|lamps| LitEnd {
                        light: end_light(lamps.end),
                        pose: child_pose(*pose, lamps.position, lamps.rotation()),
                    }),
                    saloon: node.saloon.map(|(middle, half_length)| Saloon {
                        pose: child_pose(*pose, middle, DQuat::IDENTITY),
                        half_length,
                    }),
                })
            })
    }
}

/// A wheelset on the rails at this place.
fn rolling(rails: TrackPose, radius: f64, front_distance: f64) -> TrackPose {
    let turn = DQuat::from_rotation_x((front_distance / radius) % TAU);
    child_pose(rails, DVec3::Y * radius, turn)
}

struct RigBuilder<'a> {
    file: &'a VehicleFile,
    model: &'a ModelSummary,
    /// One per node of the model: those that the vehicle file places on the track by themselves.
    is_placed: Vec<bool>,
    nodes: Vec<RigNode>,
}

impl RigBuilder<'_> {
    /// With everything that the node carries.
    fn add(&mut self, model_index: usize, base: NodeBase) {
        let model = self.model;
        let node = &model.nodes[model_index];
        let index = self.nodes.len();
        let mut shown_with: Vec<Goods> = self
            .file
            .loads
            .iter()
            .filter(|load| load.nodes.contains(&node.name))
            .map(|load| load.goods)
            .collect();
        if let NodeBase::Node { parent, .. } = base
            && shown_with.is_empty()
        {
            shown_with.clone_from(&self.nodes[parent].shown_with);
        }
        self.nodes.push(RigNode {
            name: node.name.clone(),
            drawn_node: node.drawn_node,
            base,
            animation: self
                .file
                .animations
                .iter()
                .find(|animation| animation.nodes.contains(&node.name))
                .map(
                    |NodeAnimation {
                         driven_by,
                         movement,
                         ..
                     }| (driven_by.clone(), movement.clone()),
                ),
            lamps: self.find_lamps(node),
            saloon: node
                .sphere
                .filter(|_| node.name.starts_with(INTERIOR_NODES))
                .map(|(center, radius)| (center.as_dvec3(), f64::from(radius))),
            shown_with,
        });
        let first_child = self.nodes.len();
        for (child_index, child) in model.nodes.iter().enumerate() {
            if child.parent_index == Some(model_index) && !self.is_placed[child_index] {
                let base = NodeBase::Node {
                    parent: index,
                    translation: child.translation.as_dvec3(),
                    rotation: child.rotation.as_dquat().normalize(),
                };
                self.add(child_index, base);
            }
        }
        // Levels of detail and empty nodes that carry nothing.
        if self.nodes.len() == first_child && node.drawn_node.is_none() {
            self.nodes.pop();
        }
    }

    fn find_lamps(&self, node: &NodeSummary) -> Option<Lamps> {
        let node_name = &node.name;
        let lamps = self
            .file
            .lamps
            .iter()
            .find(|lamps| lamps.node == *node_name)?;
        let find_material = |name: &str| {
            let index = self.model.materials.iter().position(|known| known == name);
            if index.is_none() {
                log::warn!("{node_name}: the model has no material {name} for its lamps");
            }
            index
        };
        Some(Lamps {
            end: lamps.end,
            headlight: find_material(&lamps.headlight_material)?,
            tail_light: find_material(&lamps.tail_light_material)?,
            position: DVec3::new(
                0.0,
                LAMP_HEIGHT - f64::from(node.position[1]),
                f64::from(match lamps.end {
                    VehicleEnd::Front => self.model.maximum[2],
                    VehicleEnd::Rear => self.model.minimum[2],
                }) - f64::from(node.position[2]),
            ),
        })
    }
}

impl Lamps {
    fn rotation(&self) -> DQuat {
        match self.end {
            VehicleEnd::Front => DQuat::IDENTITY,
            VehicleEnd::Rear => DQuat::from_rotation_y(PI),
        }
    }

    fn luminances(&self, light: EndLight) -> Vec<(usize, f32)> {
        let lit = |is_lit: bool, luminance: f32| if is_lit { luminance } else { 0.0 };
        vec![
            (
                self.headlight,
                lit(light == EndLight::Headlights, HEADLIGHT_LUMINANCE),
            ),
            (
                self.tail_light,
                lit(light == EndLight::TailLights, TAIL_LIGHT_LUMINANCE),
            ),
        ]
    }
}

fn moved(
    movement: &NodeMovement,
    driver: &AnimationDriver,
    motion: &VehicleMotion,
) -> (DVec3, DQuat) {
    let parts = &motion.parts;
    let value = |first_key: f64| match driver {
        AnimationDriver::LeftDoors => parts.left_doors,
        AnimationDriver::RightDoors => parts.right_doors,
        AnimationDriver::Wipers => parts.wipers,
        AnimationDriver::RearWipers => parts.rear_wipers,
        AnimationDriver::Pantograph => {
            first_key + (CONTACT_WIRE_HEIGHT - first_key) * parts.pantograph
        }
        // shortcut: not interpolated between two steps, keep the previous value when it shows.
        AnimationDriver::Value(name) => motion.vehicle.map_or(0.0, |vehicle| {
            vehicle
                .number(name)
                .unwrap_or_else(|| f64::from(vehicle.flag(name)))
        }),
    };
    match movement {
        NodeMovement::Translation { keys } => {
            let (before, after, share) = surrounding_keys(keys, value(keys[0].0));
            let (before, after) = (DVec3::from(*before), DVec3::from(*after));
            (before.lerp(after, share), DQuat::IDENTITY)
        }
        NodeMovement::Rotation { axis, keys } => {
            let (before, after, share) = surrounding_keys(keys, value(keys[0].0));
            let degrees = before + (after - before) * share;
            let axis = DVec3::from(*axis).normalize();
            (
                DVec3::ZERO,
                DQuat::from_axis_angle(axis, degrees.to_radians()),
            )
        }
    }
}

/// The two keys on each side of the value, and where it is between them, from 0 to 1. The file format
/// guarantees at least two keys, in order.
fn surrounding_keys<T>(keys: &[(f64, T)], value: f64) -> (&T, &T, f64) {
    let next = keys
        .partition_point(|(key, _)| *key <= value)
        .clamp(1, keys.len() - 1);
    let (start, before) = &keys[next - 1];
    let (end, after) = &keys[next];
    let share = ((value - start) / (end - start)).clamp(0.0, 1.0);
    (before, after, share)
}

#[cfg(test)]
mod tests {
    use glam::{Quat, Vec3};
    use railer_sim::format::parse;

    use super::*;

    fn node(
        name: &str,
        parent_index: Option<usize>,
        translation: Vec3,
        drawn: usize,
    ) -> NodeSummary {
        NodeSummary {
            name: name.to_owned(),
            parent: None,
            position: [0.0; 3],
            triangle_count: 1,
            parent_index,
            translation,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
            drawn_node: Some(drawn),
            sphere: None,
        }
    }

    fn pose(position: DVec3) -> TrackPose {
        TrackPose {
            position,
            // Runs towards the east.
            orientation: DQuat::from_rotation_y(std::f64::consts::FRAC_PI_2),
        }
    }

    #[test]
    fn a_load_is_shown_with_its_goods_and_all_it_carries() {
        let text = include_str!("../../../content/vehicles/eaos_wagon/vehicle.ron");
        let mut file: VehicleFile = parse(text).unwrap();
        file.loads[0].nodes = vec!["load".to_owned()];
        let model = ModelSummary {
            identifier: "test".to_owned(),
            minimum: [0.0; 3],
            maximum: [0.0; 3],
            size_metres: [0.0; 3],
            triangle_count: 3,
            nodes: vec![
                node("body", None, Vec3::ZERO, 0),
                node("load", Some(0), Vec3::ZERO, 1),
                node("heap", Some(1), Vec3::ZERO, 2),
            ],
            materials: Vec::new(),
        };
        let rig = VehicleRig::new("test", &file, ModelId(0), &model);
        let shown: Vec<&[Goods]> = rig.nodes.iter().map(|n| n.shown_with.as_slice()).collect();
        let goods: &[Goods] = &[file.loads[0].goods];
        assert_eq!(shown, [&[], goods, goods]);
    }

    #[test]
    fn each_cab_of_a_locomotive_hides_the_nose_of_its_own_end() {
        let text = include_str!("../../../content/vehicles/bb26000/vehicle.ron");
        let file: VehicleFile = parse(text).unwrap();
        let model = ModelSummary {
            identifier: "test".to_owned(),
            minimum: [0.0; 3],
            maximum: [0.0; 3],
            size_metres: [0.0; 3],
            triangle_count: 3,
            nodes: vec![
                node("body", None, Vec3::ZERO, 0),
                node("cab_front", Some(0), Vec3::ZERO, 1),
                node("cab_rear", Some(0), Vec3::ZERO, 2),
            ],
            materials: vec!["headlight".to_owned(), "tail_light".to_owned()],
        };
        let rig = VehicleRig::new("test", &file, ModelId(0), &model);
        let names = ["cab_front".to_owned()];
        assert_eq!(rig.named(&names, VehicleEnd::Front), [false, true, false]);
        assert_eq!(rig.named(&names, VehicleEnd::Rear), [false, false, true]);
    }

    #[test]
    fn wheels_roll_without_sliding_and_children_follow_their_parent() {
        let mut file: VehicleFile =
            parse(include_str!("../../../content/vehicles/z27500/vehicle.ron")).unwrap();
        file.shape.bodies.truncate(1);
        file.shape.bogies.truncate(1);
        file.lamps.clear();
        let model = ModelSummary {
            identifier: "test".to_owned(),
            minimum: [0.0; 3],
            maximum: [0.0; 3],
            size_metres: [0.0; 3],
            triangle_count: 7,
            nodes: vec![
                node("bogie_1", None, Vec3::ZERO, 0),
                node("wheelset_1", Some(0), Vec3::ZERO, 1),
                node("car_m1", None, Vec3::ZERO, 2),
                node(
                    "pantograph_lower_arm",
                    Some(2),
                    Vec3::new(0.0, 3.65, -6.8),
                    3,
                ),
                node(
                    "pantograph_upper_arm",
                    Some(3),
                    Vec3::new(0.0, 0.0837, 1.5978),
                    4,
                ),
                node(
                    "pantograph_head",
                    Some(4),
                    Vec3::new(0.0, 0.1055, -1.9471),
                    5,
                ),
                node("wiper_m1", Some(2), Vec3::ZERO, 6),
            ],
            materials: Vec::new(),
        };
        let rig = VehicleRig::new("test", &file, ModelId(0), &model);

        let place = |front_distance: f64| {
            let place = pose(DVec3::X * front_distance);
            let placement = VehiclePlacement {
                wheelsets: vec![place; 2],
                bogies: vec![place],
                bodies: vec![place],
            };
            let motion = VehicleMotion {
                placement: &placement,
                front_distance,
                parts: PartPositions {
                    pantograph: 1.0,
                    ..Default::default()
                },
                vehicle: None,
            };
            let mut poses = Vec::new();
            let mut placed: Vec<PlacedNode> =
                rig.place(&motion, |_| EndLight::Off, &mut poses).collect();
            placed.sort_by_key(|node| node.drawn_node);
            placed
        };
        // Without the leading car, the driver still sees the wiper, but nothing else that it carries.
        assert_eq!(
            rig.named(&["car_m1".to_owned()], VehicleEnd::Front),
            [true, true, true, true, false, false, false]
        );

        // The renderer takes the previous transform from the previous frame, by part number.
        let (before, after) = (place(100.0), place(100.001));
        assert!(
            before
                .iter()
                .zip(&after)
                .all(|(before, after)| before.index == after.index)
        );

        let (wheel_before, wheel_after) = (before[1].pose, after[1].pose);
        let contact = wheel_before.orientation.inverse() * (DVec3::NEG_Y * 0.42);
        let slide = wheel_after.position + wheel_after.orientation * contact
            - wheel_before.position
            - wheel_before.orientation * contact;
        assert!(slide.length() < 1e-5, "{slide}");
        let top = wheel_after.position - wheel_after.orientation * contact - wheel_before.position
            + wheel_before.orientation * contact;
        assert!((top.x - 0.002).abs() < 1e-5, "{top}");

        // The strips are 0.13 m above the head: they touch the wire, level, above the same place.
        let head = after[5].pose;
        assert!(
            (head.position.y + 0.13 - 5.5).abs() < 0.01,
            "{}",
            head.position
        );
        assert!((head.orientation * DVec3::Y).distance(DVec3::Y) < 0.01);
        assert!((head.position.x - 100.001 - (-6.8 + 1.5978 - 1.9471)).abs() < 0.02);
    }
}
