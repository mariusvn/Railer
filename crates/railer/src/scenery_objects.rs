//! Models placed along a route, such as stations.

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::{DVec2, DVec3, Quat, Vec3};
use railer_sim::format::scenery::{ObjectHeight, PlacedObject, SceneryFile};

use crate::night::NightLamps;
use crate::renderer::{ModelData, Renderer, read_model_file};
use crate::scene::{InstanceLight, ModelId, ModelInstance};
use crate::simulation::model_path;
use crate::terrain::Terrain;

/// Apart from the instances of trains.
const OBJECT_INSTANCES: u64 = 0xFFFF << 48;
/// Name of the material of the lamps in the models.
const LAMP_MATERIAL: &str = "lamp_glass";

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
    pub night_lamps: Option<Arc<NightLamps>>,
}

/// `ground_height` is the one under the object.
pub fn object_instance(
    object: &PlacedObject,
    model: ModelId,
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
        model,
        node: None,
        position: DVec3::new(position.x, height, -position.y),
        orientation: Quat::from_rotation_y(turn as f32),
        scale: Vec3::ONE,
        light: InstanceLight::default(),
    }
}

/// Loads the models. Objects without theirs stay invisible.
pub fn load_objects(scenery: &SceneryFile, renderer: &mut Renderer) -> Vec<LoadedObject> {
    let mut shapes: BTreeMap<&str, Option<Arc<ObjectShape>>> = BTreeMap::new();
    scenery
        .objects
        .iter()
        .filter_map(|object| {
            let shape = shapes.entry(&object.model).or_insert_with(|| {
                load_shape(&object.model, renderer)
                    .inspect_err(|error| {
                        log::warn!("objects without their model {}: {error:#}", object.model);
                    })
                    .ok()
                    .map(Arc::new)
            });
            Some(LoadedObject {
                object: Arc::clone(object),
                shape: shape.clone()?,
            })
        })
        .collect()
}

fn load_shape(model: &str, renderer: &mut Renderer) -> anyhow::Result<ObjectShape> {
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
        radius,
        model: renderer.add_model(data)?,
    })
}

// shortcut: one lamp in the middle of all those that a node draws, tell them apart once a model has
// several in the same node.
fn find_night_lamps(model: &ModelData) -> Option<NightLamps> {
    let material = model
        .summary
        .materials
        .iter()
        .position(|name| name == LAMP_MATERIAL)?;
    let positions: Vec<Vec3> = model
        .drawn_nodes
        .iter()
        .flat_map(|node| {
            let level = &node.detail_levels[0];
            let transform = node.transform * level.transform;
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
    })
}

fn opaque_triangles(model: &ModelData) -> Vec<[Vec3; 3]> {
    let mut triangles = Vec::new();
    for node in &model.drawn_nodes {
        let levels = &node.detail_levels;
        let level = levels.get(1).unwrap_or(&levels[0]);
        let transform = node.transform * level.transform;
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
            let mut instance = object_instance(object, shape.model, |position| {
                terrain
                    .ground_height(position.x, position.y)
                    .unwrap_or_default()
            });
            instance.light.night_lamps.clone_from(&shape.night_lamps);
            instance
        })
        .collect()
}
