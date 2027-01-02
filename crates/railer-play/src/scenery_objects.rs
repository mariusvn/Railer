//! Models placed along a route, such as stations.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, mpsc};

use glam::{DVec2, DVec3, Quat, Vec3};
use railer_sim::format::scenery::{ObjectHeight, PlacedObject, SceneryFile};
use railer_sim::format::structure::Structure;

use crate::simulation::model_path;
use railer_renderer::level_crossings::CrossingRig;
use railer_renderer::night::NightLamps;
use railer_renderer::scene::{InstanceLight, ModelId, ModelInstance};
use railer_renderer::{
    ModelData, ModelSink, ModelUploader, Renderer, UploadedModel, read_model_file,
};
use railer_scenery::processor_cores::map_in_parallel;
use railer_scenery::structures;
use railer_scenery::terrain::Terrain;

/// Apart from the instances of trains.
const OBJECT_INSTANCES: u64 = 0xFFFF << 48;
/// Metres on each side of a cell of `FloorIndex`, and around a triangle, for the rounding of a place.
const FLOOR_CELL: f32 = 3.0;
const CELL_MARGIN: f32 = 0.02;
/// Upwards part of the normal of a floor, a little less than what `walking` asks for.
const FLOOR_NORMAL: f32 = 0.69;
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

/// The triangles that someone or something can stand on, by the cells that they touch seen from above, to
/// find those below a place among the many of a station.
struct FloorIndex(Vec<([i32; 2], u32)>);

impl FloorIndex {
    fn new(triangles: &[[Vec3; 3]]) -> Self {
        let mut cells = Vec::new();
        for (index, [first, second, third]) in triangles.iter().enumerate() {
            let normal = (second - first).cross(third - first);
            if normal.y.abs() < FLOOR_NORMAL * normal.length() {
                continue;
            }
            let [west, north] = floor_cell(first.min(*second).min(*third) - CELL_MARGIN);
            let [east, south] = floor_cell(first.max(*second).max(*third) + CELL_MARGIN);
            for x in west..=east {
                cells.extend((north..=south).map(|z| ([x, z], index as u32)));
            }
        }
        cells.sort_unstable();
        Self(cells)
    }

    /// In the order of the triangles.
    fn below(&self, places: impl Iterator<Item = Vec3>) -> BTreeSet<u32> {
        let cells: BTreeSet<[i32; 2]> = places.map(floor_cell).collect();
        let found = cells.into_iter().flat_map(|cell| {
            let start = self.0.partition_point(|(other, _)| *other < cell);
            self.0[start..]
                .iter()
                .take_while(move |(other, _)| *other == cell)
        });
        found.map(|(_, triangle)| *triangle).collect()
    }
}

fn floor_cell(place: Vec3) -> [i32; 2] {
    [place.x, place.z].map(|along| (along / FLOOR_CELL).floor() as i32)
}

/// Shared by the objects that have the same model.
pub struct ObjectShape {
    pub model: ModelId,
    /// Those that hide the sky, in the axes of the model. Without its smallest details.
    pub triangles: Vec<[Vec3; 3]>,
    floors: FloorIndex,
    /// Metres from the origin of the model to its farthest corner, seen from above.
    pub radius: f64,
    pub minimum: [f32; 3],
    pub maximum: [f32; 3],
    pub night_lamps: Option<Arc<NightLamps>>,
    pub(crate) level_crossing: Option<Arc<CrossingRig>>,
}

/// Uploads the models on the threads that read them, and gives them to the one of the renderer.
#[derive(Clone)]
struct UploadingModels {
    uploader: ModelUploader,
    uploaded: mpsc::Sender<UploadedModel>,
}

impl ModelSink for UploadingModels {
    fn add(&mut self, model: ModelData) -> anyhow::Result<ModelId> {
        let model = self.uploader.upload(model)?;
        let id = model.id;
        self.uploaded.send(model)?;
        Ok(id)
    }
}

/// The models read so far. Nothing for those that cannot be read: their objects stay invisible.
#[derive(Clone, Default)]
pub struct ObjectShapes(BTreeMap<String, KnownShape>);

#[derive(Clone)]
struct KnownShape {
    /// What it was built from, when it is not from a file.
    structure: Option<Arc<Structure>>,
    shape: Option<Arc<ObjectShape>>,
}

impl ObjectShapes {
    /// Reads the model the first time.
    pub fn load(&mut self, model: &str, models: &mut impl ModelSink) -> Option<Arc<ObjectShape>> {
        self.load_shape(model, None, models)
    }

    /// Reads the model of an object, or builds it, the first time and after each change of its
    /// structure.
    // shortcut: the renderer keeps the model of the structure as it was. Remove models from it if long
    // sessions in the editor ever fill the graphics memory.
    pub fn load_object(
        &mut self,
        object: &PlacedObject,
        models: &mut impl ModelSink,
    ) -> Option<Arc<ObjectShape>> {
        self.load_shape(&object.model, object.structure.as_ref(), models)
    }

    fn load_shape(
        &mut self,
        model: &str,
        structure: Option<&Arc<Structure>>,
        models: &mut impl ModelSink,
    ) -> Option<Arc<ObjectShape>> {
        if !self.is_known(model, structure) {
            let data = match structure {
                Some(structure) => Ok(ModelData::of_structure(
                    model,
                    &structures::build(structure),
                )),
                None => read_model_file(model, &model_path(model)),
            };
            let shape = data
                .and_then(|data| shape_of(model, data, models))
                .inspect_err(|error| log::warn!("objects without their model {model}: {error:#}"))
                .ok()
                .map(Arc::new);
            let structure = structure.cloned();
            self.0
                .insert(model.to_owned(), KnownShape { structure, shape });
        }
        self.get(model).cloned()
    }

    /// Reads the models of several objects at the same time. This thread waits for them.
    pub fn load_objects<Models: ModelSink + Clone + Sync>(
        &mut self,
        objects: &[&PlacedObject],
        models: &Models,
    ) {
        let mut missing: Vec<&PlacedObject> = objects.to_vec();
        missing.sort_unstable_by_key(|object| &object.model);
        missing.dedup_by_key(|object| &object.model);
        missing.retain(|object| !self.contains(object));
        let shapes = map_in_parallel(&missing, |object| {
            let mut one = Self::default();
            one.load_object(object, &mut models.clone());
            one
        });
        self.0.extend(shapes.into_iter().flat_map(|one| one.0));
    }

    /// The same, and shows them.
    pub fn show_objects(&mut self, objects: &[&PlacedObject], renderer: &mut Renderer) {
        let (sender, uploaded) = mpsc::channel();
        let models = UploadingModels {
            uploader: renderer.model_uploader(),
            uploaded: sender,
        };
        self.load_objects(objects, &models);
        for model in uploaded.try_iter() {
            renderer.show_model(model);
        }
    }

    /// Reads several models at the same time. This thread waits for them.
    pub fn load_all<Models: ModelSink + Clone + Sync>(&mut self, names: &[&str], models: &Models) {
        let mut missing: Vec<&str> = names.to_vec();
        missing.sort_unstable();
        missing.dedup();
        missing.retain(|name| !self.is_known(name, None));
        let shapes = map_in_parallel(&missing, |name| {
            let mut one = Self::default();
            one.load(name, &mut models.clone());
            one
        });
        self.0.extend(shapes.into_iter().flat_map(|one| one.0));
    }

    fn is_known(&self, model: &str, structure: Option<&Arc<Structure>>) -> bool {
        self.0.get(model).is_some_and(|known| {
            match (&known.structure, structure) {
                // Most of the time they are the same one.
                (Some(known), Some(wanted)) => Arc::ptr_eq(known, wanted) || known == wanted,
                (known, wanted) => known.is_none() && wanted.is_none(),
            }
        })
    }

    pub fn contains(&self, object: &PlacedObject) -> bool {
        self.is_known(&object.model, object.structure.as_ref())
    }

    pub fn get(&self, model: &str) -> Option<&Arc<ObjectShape>> {
        self.0.get(model)?.shape.as_ref()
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

/// Where a piece of road goes.
pub struct RoadPiece<'a> {
    pub middle: DVec3,
    /// Metres from the middle beyond which nothing matters.
    pub reach: f64,
    /// All along it, x and z in the world.
    pub places: &'a [DVec2],
}

/// Adds the floors of an object that may be above or below the places of a road, in the world.
pub fn add_floors_along(
    shape: &ObjectShape,
    instance: &ModelInstance,
    road: &RoadPiece<'_>,
    floors: &mut Vec<[DVec3; 3]>,
) {
    let offset = road.middle - instance.position;
    if offset.x.hypot(offset.z) > shape.radius + road.reach {
        return;
    }
    let to_local = instance.orientation.inverse();
    // Objects only turn around the vertical axis.
    let places = road.places.iter().map(|place| {
        to_local * (DVec3::new(place.x, road.middle.y, place.y) - instance.position).as_vec3()
    });
    let height = (to_local * offset.as_vec3()).y;
    let (low, high) = (height - road.reach as f32, height + road.reach as f32);
    let triangles = shape.floors.below(places).into_iter();
    let near = triangles
        .map(|triangle| &shape.triangles[triangle as usize])
        .filter(|[first, second, third]| {
            first.y.min(second.y).min(third.y) <= high && first.y.max(second.y).max(third.y) >= low
        });
    floors.extend(near.map(|corners| {
        corners.map(|corner| instance.position + (instance.orientation * corner).as_dvec3())
    }));
}

/// Adds the triangles of an object within `reach` metres of a place, in the world.
pub fn add_solids_near(
    shape: &ObjectShape,
    instance: &ModelInstance,
    place: DVec3,
    reach: f64,
    solids: &mut Vec<[DVec3; 3]>,
) {
    let offset = place - instance.position;
    if offset.x.hypot(offset.z) > shape.radius + reach {
        return;
    }
    let local = instance.orientation.inverse() * offset.as_vec3();
    let (low, high) = (local - reach as f32, local + reach as f32);
    let near = shape.triangles.iter().filter(|[first, second, third]| {
        first.min(*second).min(*third).cmple(high).all()
            && first.max(*second).max(*third).cmpge(low).all()
    });
    solids.extend(near.map(|corners| {
        corners.map(|corner| instance.position + (instance.orientation * corner).as_dvec3())
    }));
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
                shape: shapes.load_object(object, models)?,
            })
        })
        .collect()
}

fn shape_of(
    model: &str,
    data: ModelData,
    models: &mut impl ModelSink,
) -> anyhow::Result<ObjectShape> {
    let summary = Arc::clone(&data.summary);
    let radius = [summary.minimum, summary.maximum]
        .map(|[x, _, z]| [f64::from(x).abs(), f64::from(z).abs()])
        .into_iter()
        .reduce(|[x, z], [other_x, other_z]| [x.max(other_x), z.max(other_z)])
        .map_or(0.0, |[x, z]| x.hypot(z));
    let triangles = opaque_triangles(&data);
    Ok(ObjectShape {
        floors: FloorIndex::new(&triangles),
        triangles,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floors_are_found_from_every_place_above_them() {
        let corner = |x: f32, z: f32| Vec3::new(x, 1.0, z);
        let wall = [corner(0.0, 0.0), corner(9.0, 0.0), Vec3::new(9.0, 4.0, 0.0)];
        let large = [corner(-20.0, -20.0), corner(20.0, -20.0), corner(0.0, 20.0)];
        let small = [corner(5.9, 0.1), corner(6.1, 0.1), corner(6.0, 0.3)];
        let floors = FloorIndex::new(&[wall, large, small]);
        let below = |x, z| Vec::from_iter(floors.below([corner(x, z)].into_iter()));
        assert_eq!(below(5.95, 0.15), [1, 2]);
        assert_eq!(below(6.05, 0.15), [1, 2]);
        assert_eq!(below(-5.0, -10.0), [1]);
        assert!(below(40.0, 0.0).is_empty());
    }
}
