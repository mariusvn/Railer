//! Models placed along a route, such as stations.

use std::collections::BTreeMap;

use glam::{DVec2, DVec3, Quat, Vec3};
use railer_sim::format::scenery::{ObjectHeight, PlacedObject, SceneryFile};

use crate::renderer::Renderer;
use crate::scene::{InstanceLight, ModelId, ModelInstance};
use crate::simulation::model_path;
use crate::terrain::Terrain;

/// Apart from the instances of trains.
const OBJECT_INSTANCES: u64 = 0xFFFF << 48;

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

/// Loads the models too. Objects without theirs stay invisible.
pub fn place_objects(
    scenery: &SceneryFile,
    terrain: &Terrain,
    renderer: &mut Renderer,
) -> Vec<ModelInstance> {
    let mut models: BTreeMap<&str, Option<ModelId>> = BTreeMap::new();
    scenery
        .objects
        .iter()
        .filter_map(|object| {
            let model = *models.entry(&object.model).or_insert_with(|| {
                renderer
                    .load_model(&object.model, &model_path(&object.model))
                    .inspect_err(|error| {
                        log::warn!("objects without their model {}: {error:#}", object.model);
                    })
                    .ok()
                    .map(|(model, _)| model)
            });
            Some(object_instance(object, model?, |position| {
                terrain
                    .ground_height(position.x, position.y)
                    .unwrap_or_default()
            }))
        })
        .collect()
}
