//! The cab of the leading vehicle: its model, whose levers, needles and lamps follow the train, and
//! what the pointer does in it.

mod cab_file;
mod parts;
mod pointer;
mod shapes;

use std::path::Path;
use std::time::Duration;

use anyhow::{Context, ensure};
use glam::{DVec3, Quat, Vec3};
use railer_sim::format::read_file;
use railer_sim::track::TrackPose;
use railer_sim::train::Train;
use railer_train::VehicleDeclaration;

use cab_file::{CabFile, Movement, PartSettings};
use parts::BoundFunction;
pub use parts::{PartFunction, PartKind};
use pointer::HeldPart;
use railer_play::simulation::Simulation;
use railer_renderer::night::{Darkness, add_dial_lamps};
use railer_renderer::scene::{InstanceLight, Lamp, ModelId, ModelInstance};
use railer_renderer::vehicle_animation::child_pose;
use railer_renderer::{ModelData, Renderer, read_model_file};
use shapes::{NodeShape, spread_image};

// Seconds to cover about two thirds of a movement.
const GAUGE_INERTIA: f64 = 0.18;
const CONTROL_INERTIA: f64 = 0.04;

/// In cd/m2, by day. At night the driver dims them.
const LAMP_LUMINANCE: f32 = 4000.0;
/// Of LS(SF): SAM S 703, a recommendation of the French safety authority.
const FLASHES_PER_SECOND: f64 = 6.0;
const SCREEN_LUMINANCE: f32 = 2000.0;
const NIGHT_DIMMING: f32 = 0.001;
/// In lux, at dusk, then in the middle of the night.
const CAB_LIGHT_ILLUMINANCE: f32 = 20.0;
const CAB_LIGHT_NIGHT_ILLUMINANCE: f32 = 10.0;
/// What the screens and the lamps give to everything around.
const DASHBOARD_ILLUMINANCE: f32 = 0.15;
/// A bar at zero keeps a little thickness: a flat shape has no normals.
const SMALLEST_SCALE: f32 = 0.001;

pub struct Cab {
    /// Path of its folder in the content packs, the same as the model of its vehicle.
    folder: String,
    model: ModelId,
    /// In the axes of the leading body.
    pub eye_point: DVec3,
    pub desk_edge: Option<DVec3>,
    pub hidden_exterior_nodes: Vec<String>,
    /// Those of the model, in the same order: parents come before their children.
    nodes: Vec<CabNode>,
    parts: Vec<CabPart>,
    /// Of the leading body and of each node, as last shown.
    body: TrackPose,
    placed_nodes: Vec<PlacedNode>,
    hovered_part: Option<usize>,
    /// Through the control API. Comes before the pointer.
    part_hovered_by_script: Option<usize>,
    held_part: Option<HeldPart>,
}

struct CabNode {
    drawn_node: Option<usize>,
    parent: Option<usize>,
    translation: DVec3,
    rotation: Quat,
    /// The part it belongs to, by itself or through the node that carries it.
    part: Option<usize>,
    shape: Option<NodeShape>,
    /// Materials that light up with the lamp it belongs to.
    lamp_materials: Vec<usize>,
}

pub struct CabPart {
    pub node_name: String,
    node: usize,
    pub function: BoundFunction,
    movement: Movement,
    value_range: Option<(f64, f64)>,
    /// From 0, the start of its movement, to 1. Late on the train, like a real needle.
    shown_position: f64,
    /// In pixels. Zero when it is not a screen.
    pub image_size: [u32; 2],
}

#[derive(Clone, Copy)]
struct PlacedNode {
    pose: TrackPose,
    scale: Vec3,
}

impl Cab {
    /// `folder` names the cab whose files are in `directory`, `declaration` is that of the vehicle.
    pub fn load(
        folder: &str,
        directory: &Path,
        declaration: &VehicleDeclaration,
        renderer: &mut Renderer,
    ) -> anyhow::Result<Self> {
        let file: CabFile = read_file(&directory.join("cab.ron"))?;
        let identifier = format!("{folder}/cab");
        let mut model = read_model_file(&identifier, &directory.join("cab.glb"))?;
        let parts = file
            .parts
            .into_iter()
            .enumerate()
            .map(|(index, settings)| {
                let name = settings.node.clone();
                CabPart::new(settings, declaration, &mut model, file.eye_point)
                    .with_context(|| format!("part {} ({name:?})", index + 1))
            })
            .collect::<anyhow::Result<Vec<CabPart>>>()
            .with_context(|| {
                let path = directory.join("cab.ron");
                format!("{} does not match cab.glb or its train", path.display())
            })?;
        let nodes = build_nodes(&model, &parts)
            .with_context(|| format!("{folder}: cab.glb cannot be used"))?;
        Ok(Self {
            folder: folder.to_owned(),
            eye_point: file.eye_point.as_dvec3(),
            desk_edge: file.desk_edge.map(|edge| edge.as_dvec3()),
            hidden_exterior_nodes: file.hidden_exterior_nodes,
            nodes,
            parts,
            body: TrackPose {
                position: DVec3::ZERO,
                orientation: Default::default(),
            },
            placed_nodes: Vec::new(),
            hovered_part: None,
            part_hovered_by_script: None,
            held_part: None,
            model: renderer.add_model(model)?,
        })
    }

    pub fn folder(&self) -> &str {
        &self.folder
    }

    /// Whether another vehicle with this model can use the cab as it was loaded.
    pub fn fits(&self, declaration: &VehicleDeclaration) -> bool {
        self.parts.iter().all(|part| {
            BoundFunction::new(
                part.function.represents.clone(),
                declaration,
                !matches!(part.movement, Movement::None),
                part.value_range.is_some(),
            )
            .is_ok_and(|function| function == part.function)
        })
    }

    pub fn parts(&self) -> &[CabPart] {
        &self.parts
    }

    /// For a new trip in the same train.
    pub fn reset(&mut self) {
        self.placed_nodes.clear();
        self.hovered_part = None;
        self.part_hovered_by_script = None;
        self.held_part = None;
    }

    /// Moves the parts. Without any time to do it, or the first time, they are at once where they
    /// have to be: a screenshot taken through the control API shows the current state.
    pub fn follow(&mut self, train: &Train, body: TrackPose, elapsed: Duration) {
        let is_immediate = elapsed.is_zero() || self.placed_nodes.is_empty();
        let held_part = self.held_part.map(|held| held.part);
        for (index, part) in self.parts.iter_mut().enumerate() {
            let position = part.position(train, held_part == Some(index));
            let inertia = match part.function.kind() {
                PartKind::Gauge => GAUGE_INERTIA,
                _ => CONTROL_INERTIA,
            };
            let share = if is_immediate {
                1.0
            } else {
                -(-elapsed.as_secs_f64() / inertia).exp_m1()
            };
            part.shown_position += (position - part.shown_position) * share;
        }

        self.body = body;
        self.placed_nodes.clear();
        for (index, node) in self.nodes.iter().enumerate() {
            let parent = node
                .parent
                .map_or(body, |parent| self.placed_nodes[parent].pose);
            let moving_part = node
                .part
                .map(|part| &self.parts[part])
                .filter(|part| part.node == index);
            self.placed_nodes.push(match moving_part {
                Some(part) => node.placed(parent, &part.movement, part.shown_position),
                None => node.placed(parent, &Movement::None, 0.0),
            });
        }
    }

    pub fn add_instances(
        &self,
        simulation: &Simulation,
        train: &Train,
        darkness: Darkness,
        instances: &mut Vec<ModelInstance>,
        lamps: &mut Vec<Lamp>,
    ) {
        let lamp_illuminance = if train.controls().cab_light_on {
            darkness.dimmed(CAB_LIGHT_ILLUMINANCE, CAB_LIGHT_NIGHT_ILLUMINANCE)
        } else {
            DASHBOARD_ILLUMINANCE * darkness.lamps
        };
        let dimming =
            NIGHT_DIMMING.powf((darkness.lamps - 0.5 * darkness.by_day + darkness.depth) / 2.0);
        let dials = self
            .parts
            .iter()
            .filter(|part| part.function.kind() == PartKind::Gauge)
            .map(|part| self.placed_nodes[part.node].pose.position);
        let eye = self.body.position + self.body.orientation * self.eye_point;
        add_dial_lamps(dials, eye, darkness, lamps);
        let highlighted_part = self.pointed_part();
        for (index, (node, placed)) in self.nodes.iter().zip(&self.placed_nodes).enumerate() {
            let Some(drawn_node) = node.drawn_node else {
                continue;
            };
            let mut light = InstanceLight {
                lamp_illuminance,
                is_highlighted: node
                    .part
                    .is_some_and(|part| Some(self.usable_part(part)) == highlighted_part),
                ..Default::default()
            };
            if let Some(part_index) = node.part {
                let part = &self.parts[part_index];
                match part.function.kind() {
                    PartKind::Lamp => {
                        let half_period = 0.5 / FLASHES_PER_SECOND;
                        let is_dark_now = part.function.is_flashing(train)
                            && simulation.displayed_seconds() / half_period % 2.0 >= 1.0;
                        let luminance = if part.function.is_on(train) && !is_dark_now {
                            LAMP_LUMINANCE * dimming
                        } else {
                            0.0
                        };
                        light.lamps = node
                            .lamp_materials
                            .iter()
                            .map(|material| (*material, luminance))
                            .collect();
                    }
                    PartKind::Screen if part.node == index => {
                        light.screen = Some((part_index, SCREEN_LUMINANCE * dimming));
                    }
                    _ => {}
                }
            }
            instances.push(ModelInstance {
                instance_id: simulation.cab_instance_id(index),
                model: self.model,
                node: Some(drawn_node),
                position: placed.pose.position,
                orientation: placed.pose.orientation.as_quat(),
                scale: placed.scale,
                light,
            });
        }
    }

    /// The one that is held, or under the pointer.
    fn pointed_part(&self) -> Option<usize> {
        self.held_part
            .map(|held| held.part)
            .or(self.part_hovered_by_script)
            .or(self.hovered_part)
    }
}

impl CabPart {
    fn new(
        settings: PartSettings,
        declaration: &VehicleDeclaration,
        model: &mut ModelData,
        eye_point: Vec3,
    ) -> anyhow::Result<Self> {
        let function = BoundFunction::new(
            settings.represents,
            declaration,
            !matches!(settings.movement, Movement::None),
            settings.value_range.is_some(),
        )?;
        let nodes = &model.summary.nodes;
        let node = nodes
            .iter()
            .position(|node| node.name == settings.node)
            .with_context(|| {
                let names: Vec<&str> = nodes.iter().map(|node| node.name.as_str()).collect();
                format!("node: not in cab.glb, which has {}", names.join(", "))
            })?;
        let image_size = if function.kind() == PartKind::Screen {
            let drawn_node = nodes[node]
                .drawn_node
                .context("node: a screen needs a mesh of its own")?;
            spread_image(model, drawn_node, eye_point)
        } else {
            [0; 2]
        };
        Ok(Self {
            node_name: settings.node,
            node,
            function,
            movement: settings.movement,
            value_range: settings.value_range,
            shown_position: 0.0,
            image_size,
        })
    }

    /// Where the train puts it.
    pub fn position(&self, train: &Train, is_held: bool) -> f64 {
        match self.value_range {
            Some((start, end)) => {
                ((self.function.value(train) - start) / (end - start)).clamp(0.0, 1.0)
            }
            None => self.function.position(train, is_held),
        }
    }
}

fn build_nodes(model: &ModelData, parts: &[CabPart]) -> anyhow::Result<Vec<CabNode>> {
    let mut nodes: Vec<CabNode> = Vec::with_capacity(model.summary.nodes.len());
    for (index, summary) in model.summary.nodes.iter().enumerate() {
        ensure!(
            summary.scale.abs_diff_eq(Vec3::ONE, 1e-3),
            "node {}: expected a scale of 1, got {}: apply it before exporting",
            summary.name,
            summary.scale
        );
        let part = parts
            .iter()
            .position(|part| part.node == index)
            .or(summary.parent_index.and_then(|parent| nodes[parent].part));
        let is_lamp = part.is_some_and(|part| parts[part].function.kind() == PartKind::Lamp);
        nodes.push(CabNode {
            drawn_node: summary.drawn_node,
            parent: summary.parent_index,
            translation: summary.translation.as_dvec3(),
            rotation: summary.rotation,
            part,
            shape: summary
                .drawn_node
                .map(|drawn_node| NodeShape::new(model, drawn_node)),
            lamp_materials: match summary.drawn_node {
                Some(drawn_node) if is_lamp => lamp_materials(model, drawn_node),
                _ => Vec::new(),
            },
        });
    }
    Ok(nodes)
}

/// Those that emit light in the model file, or all of them when none does.
fn lamp_materials(model: &ModelData, drawn_node: usize) -> Vec<usize> {
    let mut materials: Vec<usize> = model.drawn_nodes[drawn_node]
        .detail_levels
        .iter()
        .flat_map(|level| &level.primitives)
        .map(|primitive| primitive.material)
        .collect();
    materials.sort_unstable();
    materials.dedup();
    let is_emissive = |index: &usize| model.materials[*index].material.emitted_luminance > 0.0;
    if materials.iter().any(is_emissive) {
        materials.retain(is_emissive);
    }
    materials
}

impl CabNode {
    fn placed(&self, parent: TrackPose, movement: &Movement, position: f64) -> PlacedNode {
        let rest = child_pose(parent, self.translation, self.rotation.as_dquat());
        let between = |start: f32, end: f32| start + (end - start) * position as f32;
        let mut scale = Vec3::ONE;
        let pose = match *movement {
            Movement::None => rest,
            Movement::Rotation {
                axis,
                start_degrees,
                end_degrees,
            } => {
                let angle = between(start_degrees, end_degrees).to_radians();
                let turn = Quat::from_axis_angle(axis.normalize(), angle);
                child_pose(rest, DVec3::ZERO, turn.as_dquat())
            }
            Movement::Translation {
                axis,
                start_metres,
                end_metres,
            } => {
                let offset = axis.normalize() * between(start_metres, end_metres);
                TrackPose {
                    position: rest.position + rest.orientation * offset.as_dvec3(),
                    ..rest
                }
            }
            Movement::Scale { axis, start, end } => {
                let factor = between(start, end).max(SMALLEST_SCALE);
                scale = Vec3::ONE + axis.normalize().abs() * (factor - 1.0);
                rest
            }
        };
        PlacedNode { pose, scale }
    }
}

pub fn one_decimal(value: f64) -> String {
    without_negative_zero(value, 1)
}

/// A small negative number would otherwise be written `-0`.
pub fn without_negative_zero(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    match text.strip_prefix('-') {
        Some(digits) if digits.bytes().all(|byte| matches!(byte, b'0' | b'.')) => digits.to_owned(),
        _ => text,
    }
}
