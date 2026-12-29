//! Models placed along a route, such as stations.

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::{DVec2, DVec3, Quat, Vec3};
use railer_sim::format::scenery::{ObjectHeight, PlacedObject, SceneryFile};

use crate::simulation::model_path;
use railer_renderer::level_crossings::CrossingRig;
use railer_renderer::night::NightLamps;
use railer_renderer::scene::{InstanceLight, ModelId, ModelInstance};
use railer_renderer::{ModelData, ModelSink, read_model_file};
use railer_scenery::processor_cores::map_in_parallel;
use railer_scenery::terrain::Terrain;

/// Apart from the instances of trains.
const OBJECT_INSTANCES: u64 = 0xFFFF << 48;
/// Name of the material of the lamps in the models.
const LAMP_MATERIAL: &str = "lamp_glass";
/// Of lamps that never see the day.
const COVERED_LAMP_MATERIAL: &str = "covered_lamp";

/// An object whose model is loaded.
#[derive(Clone)]
pub struct LoadedObject {
    pub object: Arc<PlacedObject>,
    pub shape: Arc<ObjectShape>,
}

/// Shared by the objects that have the same model.
pub struct ObjectShape {
    pub model: ModelId,
    /// Those that hide the sky, in the axes of the model. Without its smallest details.
    pub triangles: Vec<[Vec3; 3]>,
    /// Metres from the origin of the model to its farthest corner, seen from above.
    pub radius: f64,
    pub minimum: [f32; 3],
    pub maximum: [f32; 3],
    pub night_lamps: Option<Arc<NightLamps>>,
    level_crossing: Option<Arc<CrossingRig>>,
}

/// The models read so far. Nothing for those that cannot be read: their objects stay invisible.
#[derive(Clone, Default)]
pub struct ObjectShapes(BTreeMap<String, Option<Arc<ObjectShape>>>);

impl ObjectShapes {
    /// Reads the model the first time.
    pub fn load(&mut self, model: &str, models: &mut impl ModelSink) -> Option<Arc<ObjectShape>> {
        if !self.0.contains_key(model) {
            let shape = load_shape(model, models)
                .inspect_err(|error| log::warn!("objects without their model {model}: {error:#}"))
                .ok()
                .map(Arc::new);
            self.0.insert(model.to_owned(), shape);
        }
        self.get(model).cloned()
    }

    /// Reads several models at the same time. This thread waits for them.
    pub fn load_all<Models: ModelSink + Clone + Sync>(&mut self, names: &[&str], models: &Models) {
        let mut missing: Vec<&str> = names.to_vec();
        missing.sort_unstable();
        missing.dedup();
        missing.retain(|name| !self.contains(name));
        let shapes = map_in_parallel(&missing, |name| {
            let mut one = Self::default();
            one.load(name, &mut models.clone());
            one
        });
        self.0.extend(shapes.into_iter().flat_map(|one| one.0));
    }

    pub fn contains(&self, model: &str) -> bool {
        self.0.contains_key(model)
    }

    pub fn get(&self, model: &str) -> Option<&Arc<ObjectShape>> {
        self.0.get(model)?.as_ref()
    }
}

/// `ground_height` is the one under the object.
pub fn object_instance(
    object: &PlacedObject,
    shape: &ObjectShape,
    ground_height: impl FnOnce(DVec2) -> f64,
) -> ModelInstance {
    let position = DVec2::from_array(object.position);
    let height = match object.height {
        ObjectHeight::AboveGround { metres } => ground_height(position) + metres,
        ObjectHeight::Absolute { metres } => metres,
    };
    // Models look towards Z, which is south.
    let turn = std::f64::consts::PI - object.heading_degrees.to_radians();
    ModelInstance {
        instance_id: OBJECT_INSTANCES | u64::from(object.id.0),
        model: shape.model,
        node: None,
        position: DVec3::new(position.x, height, -position.y),
        orientation: Quat::from_rotation_y(turn as f32),
        scale: Vec3::ONE,
        light: InstanceLight {
            night_lamps: shape.night_lamps.clone(),
            level_crossing: shape.level_crossing.clone(),
            ..InstanceLight::default()
        },
    }
}

pub fn load_objects(
    scenery: &SceneryFile,
    shapes: &mut ObjectShapes,
    models: &mut impl ModelSink,
) -> Vec<LoadedObject> {
    scenery
        .objects
        .iter()
        .filter_map(|object| {
            Some(LoadedObject {
                object: Arc::clone(object),
                shape: shapes.load(&object.model, models)?,
            })
        })
        .collect()
}

fn load_shape(model: &str, models: &mut impl ModelSink) -> anyhow::Result<ObjectShape> {
    let data = read_model_file(model, &model_path(model))?;
    let summary = Arc::clone(&data.summary);
    let radius = [summary.minimum, summary.maximum]
        .map(|[x, _, z]| [f64::from(x).abs(), f64::from(z).abs()])
        .into_iter()
        .reduce(|[x, z], [other_x, other_z]| [x.max(other_x), z.max(other_z)])
        .map_or(0.0, |[x, z]| x.hypot(z));
    Ok(ObjectShape {
        triangles: opaque_triangles(&data),
        night_lamps: find_night_lamps(&data).map(Arc::new),
        level_crossing: CrossingRig::of(model, &data).map(Arc::new),
        radius,
        minimum: summary.minimum,
        maximum: summary.maximum,
        model: models.add(data)?,
    })
}

// shortcut: one lamp in the middle of all those that a node draws, tell them apart once a model has
// several in the same node.
fn find_night_lamps(model: &ModelData) -> Option<NightLamps> {
    let find_material = |wanted: &str| {
        let mut names = model.summary.materials.iter();
        names.position(|name| name == wanted)
    };
    let covered_material = find_material(COVERED_LAMP_MATERIAL);
    let material = covered_material.or_else(|| find_material(LAMP_MATERIAL))?;
    let positions: Vec<Vec3> = model
        .drawn_nodes
        .iter()
        .flat_map(|node| {
            let level = &node.detail_levels[0];
            let transform = node.transform;
            level
                .primitives
                .iter()
                .filter(move |primitive| primitive.material == material)
                .map(move |primitive| {
                    let range = &primitive.index_range;
                    let indices = &model.indices[range.start as usize..range.end as usize];
                    let sum: Vec3 = indices
                        .iter()
                        .map(|index| {
                            let vertex = *index as usize + primitive.base_vertex as usize;
                            Vec3::from(model.vertices[vertex].position)
                        })
                        .sum();
                    transform.transform_point3(sum / indices.len().max(1) as f32)
                })
        })
        .collect();
    (!positions.is_empty()).then(|| NightLamps {
        materials: vec![material],
        positions,
        are_always_lit: covered_material.is_some(),
    })
}

fn opaque_triangles(model: &ModelData) -> Vec<[Vec3; 3]> {
    let mut triangles = Vec::new();
    for node in &model.drawn_nodes {
        let levels = &node.detail_levels;
        let level = levels.get(1).unwrap_or(&levels[0]);
        let transform = node.transform;
        for primitive in &level.primitives {
            if model.materials[primitive.material].material.is_glass {
                continue;
            }
            let indices = primitive.index_range.start as usize..primitive.index_range.end as usize;
            triangles.extend(
                model.indices[indices]
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|corners| {
                        corners.map(|index| {
                            let vertex =
                                &model.vertices[index as usize + primitive.base_vertex as usize];
                            transform.transform_point3(Vec3::from(vertex.position))
                        })
                    }),
            );
        }
    }
    triangles
}

/// Again after each change of the ground under them.
pub fn place_objects(objects: &[LoadedObject], terrain: &Terrain) -> Vec<ModelInstance> {
    objects
        .iter()
        .map(|LoadedObject { object, shape }| {
            object_instance(object, shape, |position| {
                terrain
                    .ground_height(position.x, position.y)
                    .unwrap_or_default()
            })
        })
        .collect()
}
