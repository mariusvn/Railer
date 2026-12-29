//! The scene: models, static meshes and the ground, for the geometry, transparent and shadow passes.
//!
//! Every mesh is in the geometry store, and every drawn primitive has a record in one of the draw
//! groups, which are only written when something in them changes. For each frame, `prepare_frame`
//! updates the groups, then a pass that shows a view encodes its culling before drawing it.
//!
//! A drawer of its own, such as the terrain, can draw into the same passes. The bind group 0 of the
//! geometry pass is the frame, see frame_uniforms.rs, and that of the shadow maps is given by
//! `Shadows::projection_layout`. `Frustum`, in static_mesh.rs, tells what is in the volume of a
//! shadow map.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use glam::{DVec3, Mat4, Quat, Vec2, Vec3};
use railer_sim::format::track::NodeId;

use super::culling::{
    CAMERA_VIEW, CullView, Culling, CullingPipelines, IN_CAMERA, IN_EVERY_VIEW, ViewBatch,
};
use super::detail_focus::DetailMetric;
use super::draw_group::{BucketKey, DrawGroup, DrawKind, DrawRecord};
use super::frame_uniforms::GridPosition;
use super::fullscreen_pass::create_bind_group;
use super::geometry_store::{GeometryStore, StoredGeometry};
use super::map_lines::ContourLines;
use super::material_test::{build_sphere, place_spheres};
use super::material_textures::{MaterialTextures, ScreenTexture, TexturePlaces, WHITE_TEXTURE};
use super::model::{DetailLevel, DrawnNode, Material, ModelData, ModelSummary};
use super::model_surfaces::{IS_HIGHLIGHTED, SurfaceTable};
use super::pipelines::{BindGroupLayouts, GeometryPipelines, Pipelines, TransparentPipelines};
use super::static_mesh::{
    BatchKey, Frustum, STATIC_MESH_GROUP_COUNT, StaticMeshGroup, UploadedStaticMesh,
};
use crate::scene::{InstanceLight, ModelId, ModelInstance, Scene};
use railer_scenery::mesh::{PreparedMesh, TrackPart};
use railer_scenery::track_mesh::SwitchBlade;

/// Metres.
const GROUND_TILE_SIZE: f64 = 1000.0;
/// Far enough for the edge to be lost in the haze.
const GROUND_TILES_PER_SIDE: u32 = 41;
/// Metres. Leaves room above it for the ballast and the rails.
const GROUND_HEIGHT: f64 = -0.75;

/// Size on screen, in pixels, below which each reduced level of detail is used, at the distance given
/// by the detail focus. The levels lose details smaller than 3 % and 12 % of the size of the part.
const DETAIL_LEVEL_SIZES: [f32; 2] = [140.0, 35.0];
/// A part must grow this much beyond the limit before it gets its details back, so that it does not
/// change at every frame.
const DETAIL_LEVEL_MARGIN: f32 = 1.2;
/// What is inside a car is only seen through its windows: it loses its details as if it were this much
/// smaller.
const INTERIOR_SIZE_SHARE: f32 = 0.35;
/// The next cascades draw the first reduced level instead of the full detail: their texels are too large
/// to show it.
const DETAILED_CASCADES: u32 = 2;
const DETAILED_INTERIOR_CASCADES: u32 = 1;
/// Metres from the camera. The parts of the cab are nearer to the eyes than to the front of the train,
/// from which the detail focus counts.
const CAB_LENGTH: f32 = 5.0;

/// Metres in one frame. Beyond, an instance did not move but was placed somewhere else.
const LARGEST_MOVEMENT: f64 = 30.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GroundUniforms {
    first_corner: [f32; 3],
    grid_strength: f32,
    tile_size: f32,
    tiles_per_side: u32,
    padding: [u32; 2],
}

// Places in the list of draw groups.
/// Written at every frame.
const MOVING_INSTANCES: usize = 0;
/// Written when one of them starts or stops moving, or changes its level of detail.
const RESTING_INSTANCES: usize = 1;
/// Written while one of them moves.
const SWITCH_BLADES: usize = 2;
/// The next ones are those of `StaticDraws`, in the same order.
const FIRST_STATIC_MESHES: usize = 3;

/// A tile that arrives or leaves writes again every record of the draw groups that its meshes are in. A
/// route has a hundred thousand of them.
const RECORDS_PER_STATIC_GROUP: usize = 4096;

struct Model {
    summary: Arc<ModelSummary>,
    geometry: StoredGeometry,
    drawn_nodes: Vec<DrawnNode>,
    materials: Vec<Material>,
    /// One per material, like the textures.
    surface_colors: Vec<[f32; 4]>,
    textures: Vec<TexturePlaces>,
}

/// What the instances are made of.
struct ModelLibrary {
    /// `ModelId` is a place in this list.
    models: Vec<Model>,
    screens: BTreeMap<usize, ScreenTexture>,
    textures: MaterialTextures,
    surfaces: SurfaceTable,
}

#[derive(Clone, Copy, PartialEq)]
struct Placement {
    position: DVec3,
    orientation: Quat,
    scale: Vec3,
}

/// An instance of the last image shown in the window.
#[derive(Clone)]
struct KnownInstance {
    model: ModelId,
    node: Option<usize>,
    placement: Placement,
    light: InstanceLight,
    /// One per drawn node. Never empty.
    detail_levels: Vec<usize>,
    /// In the group of the resting instances.
    is_resting: bool,
    /// To find those that left the scene.
    last_frame: u32,
}

#[derive(Default)]
struct StaticMeshes {
    meshes: Vec<GroupedMesh>,
    hidden_batches: BTreeSet<BatchKey>,
}

struct GroupedMesh {
    mesh: UploadedStaticMesh,
    /// Among the `StaticDraws`.
    draws: usize,
}

/// A draw group shared by static meshes of any kind.
#[derive(Default)]
struct StaticDraws {
    /// Hidden ones included.
    record_count: usize,
    are_outdated: bool,
}

struct Blade {
    part: TrackPart,
    mesh: UploadedStaticMesh,
    node: NodeId,
    is_diverging: bool,
    axis: Vec3,
    largest_turn: f32,
    /// Radians, in the previous image and in the next one.
    turns: [f32; 2],
}

pub struct FrameContent<'a> {
    pub scene: &'a Scene,
    pub resolution: Vec2,
    pub is_ground_grid_shown: bool,
    /// Only in the editor.
    pub contours: Option<ContourLines>,
    /// Replaces the scene.
    pub is_material_test: bool,
    /// Replaces the flat ground.
    pub has_terrain: bool,
    /// The next frame will look for what moved since this one.
    pub is_remembered: bool,
    /// Chooses the levels of detail.
    pub detail_metric: DetailMetric,
}

pub struct SceneDrawer {
    ground_uniform_buffer: wgpu::Buffer,
    ground_bind_group: wgpu::BindGroup,
    is_ground_drawn: bool,
    geometry_store: GeometryStore,
    library: ModelLibrary,
    known_instances: HashMap<u64, KnownInstance>,
    are_resting_draws_outdated: bool,
    frame_number: u32,
    static_meshes: [StaticMeshes; STATIC_MESH_GROUP_COUNT],
    static_draws: Vec<StaticDraws>,
    blades: Vec<Blade>,
    are_blades_outdated: bool,
    material_test_sphere: Option<UploadedStaticMesh>,
    is_material_test: bool,
    groups: Vec<DrawGroup>,
    culling: Culling,
    /// Of the frame.
    camera_view: CullView,
}

impl SceneDrawer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, layouts: &BindGroupLayouts) -> Self {
        let ground_uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ground"),
            size: size_of::<GroundUniforms>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut geometry_store = GeometryStore::default();
        Self {
            ground_bind_group: create_bind_group(
                device,
                "ground",
                &layouts.ground,
                &[ground_uniform_buffer.as_entire_binding()],
            ),
            ground_uniform_buffer,
            is_ground_drawn: false,
            material_test_sphere: PreparedMesh::new(build_sphere()).map(|sphere| {
                UploadedStaticMesh::new(
                    device,
                    queue,
                    &mut geometry_store,
                    sphere,
                    WHITE_TEXTURE,
                    None,
                )
            }),
            is_material_test: false,
            geometry_store,
            library: ModelLibrary {
                models: Vec::new(),
                screens: BTreeMap::new(),
                textures: MaterialTextures::new(device, queue),
                surfaces: SurfaceTable::load(),
            },
            known_instances: HashMap::new(),
            are_resting_draws_outdated: false,
            frame_number: 0,
            static_meshes: Default::default(),
            static_draws: Vec::new(),
            blades: Vec::new(),
            are_blades_outdated: false,
            groups: (0..FIRST_STATIC_MESHES)
                .map(|_| DrawGroup::new(device, &layouts.draw_group))
                .collect(),
            culling: Culling::new(device, layouts),
            camera_view: CullView::zeroed(),
        }
    }

    /// Replaces the model already added under this identifier, if any.
    pub fn add_model(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layouts: &BindGroupLayouts,
        pipelines: &Pipelines,
        mut model_data: ModelData,
    ) -> anyhow::Result<ModelId> {
        let library = &mut self.library;
        let mut textures = Vec::with_capacity(model_data.materials.len());
        for (index, material) in model_data.materials.iter_mut().enumerate() {
            let mut places = TexturePlaces::default();
            if let Some(painted) = &material.painted {
                match library.textures.upload_painted(device, queue, painted) {
                    Ok(painted_places) => {
                        places = painted_places;
                        material.become_painted();
                    }
                    Err(error) => {
                        let summary = &model_data.summary;
                        log::error!(
                            "{}: material {} is not painted: {error:#}",
                            summary.identifier,
                            summary.materials.get(index).map_or("", String::as_str)
                        );
                    }
                }
            }
            let is_painted = places.details != WHITE_TEXTURE;
            if let Some(image) = &material.base_color_image
                && (!is_painted || material.has_replaced_color)
            {
                match library
                    .textures
                    .upload(device, queue, layouts, pipelines, image)
                {
                    Ok(place) => places.color = place,
                    Err(error) => {
                        for places in textures.into_iter().chain([places]) {
                            library.textures.remove_all(places);
                        }
                        return Err(error);
                    }
                }
            }
            textures.push(places);
        }
        log::info!(
            "loaded {}: {} triangles, size {:?} m",
            model_data.summary.identifier,
            model_data.summary.triangle_count,
            model_data.summary.size_metres
        );
        let materials = &model_data.materials;
        let mut model = Model {
            materials: materials.iter().map(|data| data.material).collect(),
            surface_colors: materials.iter().map(|data| data.surface_color).collect(),
            summary: model_data.summary,
            geometry: self.geometry_store.add(
                device,
                queue,
                &model_data.vertices,
                &model_data.indices,
            ),
            drawn_nodes: model_data.drawn_nodes,
            textures,
        };
        model.find_surfaces(&library.surfaces);
        let known_index = library
            .models
            .iter()
            .position(|known| known.summary.identifier == model.summary.identifier);
        let Some(index) = known_index else {
            library.models.push(model);
            return Ok(ModelId(library.models.len() - 1));
        };
        let replaced = std::mem::replace(&mut library.models[index], model);
        self.geometry_store.remove(replaced.geometry);
        for places in replaced.textures {
            library.textures.remove_all(places);
        }
        // Their levels of detail were those of the previous version.
        self.known_instances
            .retain(|_, known| known.model != ModelId(index));
        self.are_resting_draws_outdated = true;
        Ok(ModelId(index))
    }

    /// Reads the surfaces of the models again when their file changed.
    pub fn reload_surfaces(&mut self) {
        let library = &mut self.library;
        if library.surfaces.reload_if_changed() {
            for model in &mut library.models {
                model.find_surfaces(&library.surfaces);
            }
            self.are_resting_draws_outdated = true;
        }
    }

    pub fn surface_error(&self) -> Option<&str> {
        self.library.surfaces.error.as_deref()
    }

    /// In the order of their `ModelId`.
    pub fn models(&self) -> impl Iterator<Item = &ModelSummary> {
        self.library.models.iter().map(|model| &*model.summary)
    }

    /// The texture to draw on for this screen, which every image then shows.
    pub fn screen_texture(
        &mut self,
        device: &wgpu::Device,
        screen: usize,
        size: [u32; 2],
    ) -> &wgpu::Texture {
        let ModelLibrary {
            screens, textures, ..
        } = &mut self.library;
        let is_reusable = screens
            .get(&screen)
            .is_some_and(|known| known.size() == size);
        if !is_reusable {
            if let Some(previous) = screens.remove(&screen) {
                textures.remove(previous.place);
            }
            screens.insert(screen, textures.create_screen(device, size));
            self.are_resting_draws_outdated = true;
        }
        &screens[&screen].texture
    }

    pub fn clear_static_meshes(&mut self, group: StaticMeshGroup) {
        let static_meshes = &mut self.static_meshes[group as usize];
        for GroupedMesh { mesh, draws } in static_meshes.meshes.drain(..) {
            self.static_draws[draws].forget(&mesh);
            self.geometry_store.remove(mesh.geometry);
        }
        static_meshes.hidden_batches.clear();
    }

    /// Before the meshes of a route arrive one by one.
    pub fn reserve_geometry(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        vertex_count: u32,
        index_count: u32,
    ) {
        self.geometry_store
            .reserve(device, queue, vertex_count, index_count);
    }

    pub fn clear_blades(&mut self) {
        for blade in self.blades.drain(..) {
            self.geometry_store.remove(blade.mesh.geometry);
        }
        self.are_blades_outdated = true;
    }

    pub fn remove_blades(&mut self, part: TrackPart) {
        for blade in self.blades.extract_if(.., |blade| blade.part == part) {
            self.geometry_store.remove(blade.mesh.geometry);
            self.are_blades_outdated = true;
        }
    }

    pub fn add_blade(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        part: TrackPart,
        blade: SwitchBlade,
        texture: u32,
    ) {
        let Some(mesh) = PreparedMesh::new(blade.mesh) else {
            return;
        };
        let store = &mut self.geometry_store;
        self.blades.push(Blade {
            part,
            mesh: UploadedStaticMesh::new(device, queue, store, mesh, texture, None),
            node: blade.node,
            is_diverging: blade.is_diverging,
            axis: blade.axis,
            largest_turn: blade.largest_turn,
            turns: [0.0; 2],
        });
        self.are_blades_outdated = true;
    }

    /// Before each image. A position goes from 0, set for the main track, to 1, for the diverging one.
    pub fn move_blades(&mut self, position_of: impl Fn(NodeId) -> f64) {
        for blade in &mut self.blades {
            let position = position_of(blade.node) as f32;
            let opening = if blade.is_diverging {
                1.0 - position
            } else {
                position
            };
            let [before, now] = blade.turns;
            blade.turns = [now, opening * blade.largest_turn];
            // Once more after it has stopped: its last movement must not be seen again.
            self.are_blades_outdated |= blade.turns != [before, now];
        }
    }

    /// Its place is given to `add_static_mesh`.
    pub fn add_texture(&mut self, view: wgpu::TextureView) -> u32 {
        self.library.textures.add_view(view)
    }

    /// Appears at once, unless its batch is hidden.
    pub fn add_static_mesh(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        group: StaticMeshGroup,
        mesh: PreparedMesh,
        texture: u32,
        batch: Option<BatchKey>,
    ) {
        let store = &mut self.geometry_store;
        let mesh = UploadedStaticMesh::new(device, queue, store, mesh, texture, batch);
        let has_room = |draws: &StaticDraws| {
            draws.record_count == 0
                || draws.record_count + mesh.parts.len() <= RECORDS_PER_STATIC_GROUP
        };
        let place = self.static_draws.iter().position(has_room);
        let place = place.unwrap_or_else(|| {
            self.static_draws.push(StaticDraws::default());
            self.static_draws.len() - 1
        });
        let static_meshes = &mut self.static_meshes[group as usize];
        let draws = &mut self.static_draws[place];
        draws.record_count += mesh.parts.len();
        draws.are_outdated |= static_meshes.shows(batch);
        static_meshes
            .meshes
            .push(GroupedMesh { mesh, draws: place });
    }

    /// Also for a batch that has no mesh yet.
    pub fn show_mesh_batch(&mut self, group: StaticMeshGroup, batch: BatchKey, is_shown: bool) {
        let static_meshes = &mut self.static_meshes[group as usize];
        let has_changed = if is_shown {
            static_meshes.hidden_batches.remove(&batch)
        } else {
            static_meshes.hidden_batches.insert(batch)
        };
        if has_changed {
            for grouped in &static_meshes.meshes {
                if grouped.mesh.batch == Some(batch) {
                    self.static_draws[grouped.draws].are_outdated = true;
                }
            }
        }
    }

    pub fn remove_mesh_batch(&mut self, group: StaticMeshGroup, batch: BatchKey) {
        let static_meshes = &mut self.static_meshes[group as usize];
        static_meshes.hidden_batches.remove(&batch);
        for GroupedMesh { mesh, draws } in static_meshes
            .meshes
            .extract_if(.., |grouped| grouped.mesh.batch == Some(batch))
        {
            self.static_draws[draws].forget(&mesh);
            self.geometry_store.remove(mesh.geometry);
        }
    }

    /// Lists what the passes of the frame will draw. Returns true when no instance continues
    /// the last remembered frame, which happens when the train is replaced or moved at once.
    pub fn prepare_frame(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layouts: &BindGroupLayouts,
        content: &FrameContent<'_>,
    ) -> bool {
        let camera = &content.scene.camera;
        let frustum = Frustum::new(
            camera.orientation(),
            camera.vertical_field_of_view,
            content.resolution.x / content.resolution.y,
        );
        self.camera_view = CullView::camera(
            &frustum,
            &GridPosition::new(camera.position),
            camera.vertical_field_of_view,
            content.resolution,
        );
        self.is_material_test = content.is_material_test;
        self.groups[MOVING_INSTANCES].clear();
        let are_instances_new = if content.is_material_test {
            self.known_instances.clear();
            self.are_resting_draws_outdated = true;
            self.collect_material_test(content.scene);
            false
        } else {
            // An image that is not remembered must not change what the next one starts from.
            let remembered_instances =
                (!content.is_remembered).then(|| self.known_instances.clone());
            let are_instances_new = self.follow_instances(content);
            if std::mem::take(&mut self.are_resting_draws_outdated) {
                self.collect_resting_instances(content.scene);
                self.groups[RESTING_INSTANCES].upload(device, queue, &layouts.draw_group);
            }
            if let Some(known_instances) = remembered_instances {
                self.known_instances = known_instances;
                self.are_resting_draws_outdated = true;
            }
            for index in 0..self.static_draws.len() {
                if self.groups.len() == FIRST_STATIC_MESHES + index {
                    self.groups
                        .push(DrawGroup::new(device, &layouts.draw_group));
                }
                if std::mem::take(&mut self.static_draws[index].are_outdated) {
                    self.collect_static_meshes(index);
                    self.groups[FIRST_STATIC_MESHES + index].upload(
                        device,
                        queue,
                        &layouts.draw_group,
                    );
                }
            }
            if std::mem::take(&mut self.are_blades_outdated) {
                self.collect_blades();
                self.groups[SWITCH_BLADES].upload(device, queue, &layouts.draw_group);
            }
            are_instances_new
        };
        self.groups[MOVING_INSTANCES].upload(device, queue, &layouts.draw_group);
        self.library
            .textures
            .update_bind_groups(device, &layouts.material);

        self.is_ground_drawn = !content.is_material_test && !content.has_terrain;
        if self.is_ground_drawn {
            let ground_uniforms = ground_uniforms(camera.position, content.is_ground_grid_shown);
            queue.write_buffer(
                &self.ground_uniform_buffer,
                0,
                bytemuck::bytes_of(&ground_uniforms),
            );
        }
        are_instances_new
    }

    /// Finds which instances moved, and collects their draws. Returns true when there are instances
    /// and all of them are new.
    fn follow_instances(&mut self, content: &FrameContent<'_>) -> bool {
        let camera = &content.scene.camera;
        let pixels_per_metre_at_one_metre =
            content.resolution.y / (2.0 * (camera.vertical_field_of_view * 0.5).tan());
        self.frame_number = self.frame_number.wrapping_add(1);
        let mut has_instances = false;
        let mut is_any_continued = false;
        for instance in &content.scene.instances {
            let nodes = self.library.drawn_nodes(instance);
            if nodes.is_empty() {
                continue;
            }
            has_instances = true;
            let placement = Placement::of(instance);
            let known = self
                .known_instances
                .entry(instance.instance_id)
                .or_insert_with(|| KnownInstance {
                    model: instance.model,
                    node: instance.node,
                    placement,
                    light: instance.light.clone(),
                    detail_levels: Vec::with_capacity(nodes.len()),
                    is_resting: false,
                    last_frame: 0,
                });
            let is_continued = !known.detail_levels.is_empty()
                && (known.model, known.node) == (instance.model, instance.node)
                && known.placement.position.distance(placement.position) < LARGEST_MOVEMENT;
            is_any_continued |= is_continued;
            if !is_continued {
                known.detail_levels.clear();
            }

            let instance_transform = placement.transform_from(camera.position);
            let mut has_level_changed = false;
            for (index, node) in nodes.iter().enumerate() {
                let transform = instance_transform * node_transform(instance, node);
                let (sphere_center, sphere_radius) = node_sphere(node, transform);
                let mut distance = content.detail_metric.distance(sphere_center);
                let real_distance = sphere_center.length();
                if real_distance < CAB_LENGTH {
                    distance = distance.min(real_distance);
                }
                let distance = distance.max(sphere_radius);
                let mut size_in_pixels =
                    2.0 * sphere_radius * pixels_per_metre_at_one_metre / distance;
                if node.is_interior {
                    size_in_pixels *= INTERIOR_SIZE_SHARE;
                }
                let previous_level = known.detail_levels.get(index).copied();
                let level =
                    choose_detail_level(previous_level, size_in_pixels, node.detail_levels.len());
                match known.detail_levels.get_mut(index) {
                    Some(known_level) => *known_level = level,
                    None => known.detail_levels.push(level),
                }
                has_level_changed |= previous_level != Some(level);
            }

            let is_resting =
                is_continued && known.placement == placement && known.light == instance.light;
            if is_resting != known.is_resting || (is_resting && has_level_changed) {
                self.are_resting_draws_outdated = true;
            }
            if !is_resting {
                let previous_placement = if is_continued {
                    known.placement
                } else {
                    placement
                };
                self.library.collect_instance(
                    instance,
                    nodes,
                    &known.detail_levels,
                    &previous_placement,
                    &mut self.groups[MOVING_INSTANCES],
                );
                known.model = instance.model;
                known.node = instance.node;
                known.placement = placement;
                if known.light != instance.light {
                    known.light.clone_from(&instance.light);
                }
            }
            known.is_resting = is_resting;
            known.last_frame = self.frame_number;
        }
        self.known_instances.retain(|_, known| {
            let is_in_scene = known.last_frame == self.frame_number;
            self.are_resting_draws_outdated |= !is_in_scene && known.is_resting;
            is_in_scene
        });
        has_instances && !is_any_continued
    }

    fn collect_resting_instances(&mut self, scene: &Scene) {
        let group = &mut self.groups[RESTING_INSTANCES];
        group.clear();
        for instance in &scene.instances {
            if let Some(known) = self
                .known_instances
                .get(&instance.instance_id)
                .filter(|known| known.is_resting)
            {
                self.library.collect_instance(
                    instance,
                    self.library.drawn_nodes(instance),
                    &known.detail_levels,
                    &known.placement,
                    group,
                );
            }
        }
    }

    fn collect_static_meshes(&mut self, index: usize) {
        let group = &mut self.groups[FIRST_STATIC_MESHES + index];
        group.clear();
        for static_meshes in &self.static_meshes {
            for GroupedMesh { mesh, draws } in &static_meshes.meshes {
                if *draws == index && static_meshes.shows(mesh.batch) {
                    self.library.collect_mesh(mesh, [Mat4::IDENTITY; 2], group);
                }
            }
        }
    }

    fn collect_blades(&mut self) {
        let group = &mut self.groups[SWITCH_BLADES];
        group.clear();
        for blade in &self.blades {
            let turns = blade
                .turns
                .map(|turn| Mat4::from_axis_angle(blade.axis, turn));
            self.library.collect_mesh(&blade.mesh, turns, group);
        }
    }

    fn collect_material_test(&mut self, scene: &Scene) {
        let Some(sphere) = &self.material_test_sphere else {
            return;
        };
        let camera = GridPosition::new(scene.camera.position);
        for (transform, material) in place_spheres(&scene.camera) {
            let transform = Mat4::from_translation(camera.offset) * transform;
            let key = BucketKey {
                kind: DrawKind::SingleSided,
                geometry_block: sphere.geometry.block,
                texture_bucket: self.library.textures.bucket(WHITE_TEXTURE),
            };
            self.groups[MOVING_INSTANCES].push(
                key,
                DrawRecord {
                    texture: WHITE_TEXTURE,
                    sphere_center: transform.w_axis.truncate().to_array(),
                    sphere_radius: sphere.sphere_radius,
                    first_index: sphere.geometry.indices.start,
                    index_count: sphere.geometry.indices.len() as u32,
                    base_vertex: sphere.geometry.vertices.start as i32,
                    views: IN_CAMERA,
                    ..DrawRecord::new(camera.cell, transform, transform, &material, 0.0)
                },
            );
        }
    }

    /// Without the scene during the material test.
    fn drawn_group_count(&self) -> usize {
        if self.is_material_test {
            MOVING_INSTANCES + 1
        } else {
            self.groups.len()
        }
    }

    fn drawn_groups(&self) -> &[DrawGroup] {
        &self.groups[..self.drawn_group_count()]
    }

    /// To be encoded before the geometry pass. The transparent pass shows the same view.
    pub fn cull_camera(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        pipelines: &CullingPipelines,
        timestamp_writes: Option<wgpu::ComputePassTimestampWrites<'_>>,
    ) {
        let group_count = self.drawn_group_count();
        self.culling.encode(
            queue,
            encoder,
            pipelines,
            &mut self.groups[..group_count],
            ViewBatch::Camera,
            &[self.camera_view],
            timestamp_writes,
        );
    }

    /// To be encoded before the shadow maps of these views.
    pub fn cull_shadow_maps(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        pipelines: &CullingPipelines,
        views: &[CullView],
        timestamp_writes: Option<wgpu::ComputePassTimestampWrites<'_>>,
    ) {
        let group_count = self.drawn_group_count();
        self.culling.encode(
            queue,
            encoder,
            pipelines,
            &mut self.groups[..group_count],
            ViewBatch::ShadowMaps,
            views,
            timestamp_writes,
        );
    }

    /// The caller sets the frame in group 0.
    pub fn draw_geometry(
        &self,
        render_pass: &mut wgpu::RenderPass<'_>,
        pipelines: &GeometryPipelines,
    ) {
        self.draw_buckets(render_pass, CAMERA_VIEW, |render_pass, key| {
            render_pass.set_pipeline(match key.kind {
                DrawKind::SingleSided => &pipelines.single_sided_mesh,
                DrawKind::DoubleSided => &pipelines.double_sided_mesh,
                DrawKind::Thin => &pipelines.thin_mesh,
                DrawKind::SingleSidedGlass | DrawKind::DoubleSidedGlass => return false,
            });
            render_pass.set_bind_group(
                3,
                self.library.textures.bind_group(key.texture_bucket),
                &[],
            );
            true
        });
        if self.is_ground_drawn {
            render_pass.set_pipeline(&pipelines.ground);
            render_pass.set_bind_group(1, &self.ground_bind_group, &[]);
            render_pass.draw(0..6, 0..GROUND_TILES_PER_SIDE * GROUND_TILES_PER_SIDE);
        }
    }

    /// The caller sets the frame, the atmosphere and the shadows in groups 0 to 2.
    pub fn draw_transparent(
        &self,
        render_pass: &mut wgpu::RenderPass<'_>,
        pipelines: &TransparentPipelines,
    ) {
        let textures = &self.library.textures;
        self.draw_buckets(render_pass, CAMERA_VIEW, |render_pass, key| {
            if key.kind != DrawKind::Thin {
                return false;
            }
            render_pass.set_pipeline(&pipelines.thin_mesh);
            render_pass.set_bind_group(3, textures.bind_group(key.texture_bucket), &[]);
            true
        });

        // From the farthest to the nearest.
        let mut glass: Vec<_> = self
            .drawn_groups()
            .iter()
            .flat_map(|group| {
                group
                    .visible_glass(&self.camera_view)
                    .map(move |glass| (group, glass))
            })
            .collect();
        glass.sort_by(|(_, (.., first)), (_, (.., second))| second.total_cmp(first));
        for (group, (key, slot, _)) in glass {
            render_pass.set_pipeline(if key.kind == DrawKind::DoubleSidedGlass {
                &pipelines.double_sided_glass
            } else {
                &pipelines.single_sided_glass
            });
            render_pass.set_bind_group(3, textures.bind_group(key.texture_bucket), &[]);
            self.geometry_store.bind(render_pass, key.geometry_block);
            group.bind_records(render_pass);
            group.draw_slot(render_pass, slot);
        }
    }

    /// The caller sets the pipeline and the bind groups. `view` is the index of a culled view.
    pub fn draw_depth_only(&self, render_pass: &mut wgpu::RenderPass<'_>, view: usize) {
        self.draw_buckets(render_pass, view, |_, key| !key.kind.is_glass());
    }

    /// `set_up` sets the pipeline and the bind groups of a bucket, or returns false to skip it.
    fn draw_buckets(
        &self,
        render_pass: &mut wgpu::RenderPass<'_>,
        view: usize,
        set_up: impl Fn(&mut wgpu::RenderPass<'_>, &BucketKey) -> bool,
    ) {
        for group in self.drawn_groups() {
            for (index, bucket) in group.buckets() {
                if set_up(render_pass, &bucket.key) {
                    self.geometry_store
                        .bind(render_pass, bucket.key.geometry_block);
                    group.bind_records(render_pass);
                    group.draw_bucket(render_pass, view, index, self.culling.is_on_gpu);
                }
            }
        }
    }
}

impl Model {
    /// A material without a name, the last one, is not in the summary.
    fn find_surfaces(&mut self, table: &SurfaceTable) {
        for (material, name) in self.materials.iter_mut().zip(&self.summary.materials) {
            material.surface = table.surface_of(name);
        }
    }
}

impl StaticDraws {
    fn forget(&mut self, mesh: &UploadedStaticMesh) {
        self.record_count -= mesh.parts.len();
        self.are_outdated = true;
    }
}

impl StaticMeshes {
    fn shows(&self, batch: Option<BatchKey>) -> bool {
        batch.is_none_or(|batch| !self.hidden_batches.contains(&batch))
    }
}

impl ModelLibrary {
    /// Those that the instance draws, if any.
    fn drawn_nodes(&self, instance: &ModelInstance) -> &[DrawnNode] {
        let Some(model) = self.models.get(instance.model.0) else {
            return &[];
        };
        match instance.node {
            Some(index) => model.drawn_nodes.get(index..=index).unwrap_or_default(),
            None => &model.drawn_nodes,
        }
    }

    /// Adds the draws of an instance at the chosen levels of detail, one per node.
    fn collect_instance(
        &self,
        instance: &ModelInstance,
        nodes: &[DrawnNode],
        detail_levels: &[usize],
        previous_placement: &Placement,
        group: &mut DrawGroup,
    ) {
        let model = &self.models[instance.model.0];
        let cell = GridPosition::new(instance.position).cell;
        let instance_transform = Placement::of(instance).transform_from(cell.as_dvec3());
        let previous_instance_transform = previous_placement.transform_from(cell.as_dvec3());
        for (node, detail_level) in nodes.iter().zip(detail_levels) {
            let transform = instance_transform * node_transform(instance, node);
            let (sphere_center, sphere_radius) = node_sphere(node, transform);
            let previous_transform = previous_instance_transform * node_transform(instance, node);
            let drawn_primitives =
                drawn_levels(node, *detail_level)
                    .into_iter()
                    .flat_map(|(level, views)| {
                        level
                            .primitives
                            .iter()
                            .map(move |primitive| (primitive, views))
                    });
            for (primitive, views) in drawn_primitives {
                let (material, places) = self.shining_material(model, primitive.material, instance);
                let views = if material.is_glass {
                    views & IN_CAMERA
                } else {
                    views
                };
                if views == 0 {
                    continue;
                }
                let key = BucketKey {
                    kind: match (material.is_glass, material.double_sided) {
                        (false, false) => DrawKind::SingleSided,
                        (false, true) => DrawKind::DoubleSided,
                        (true, false) => DrawKind::SingleSidedGlass,
                        (true, true) => DrawKind::DoubleSidedGlass,
                    },
                    geometry_block: model.geometry.block,
                    texture_bucket: self.textures.bucket(places.color),
                };
                let range = &primitive.index_range;
                let mut record = DrawRecord::new(
                    cell,
                    transform,
                    previous_transform,
                    &material,
                    instance.light.illuminance_of(primitive.material),
                );
                if instance.light.is_highlighted {
                    record.surface[0] |= IS_HIGHLIGHTED;
                }
                group.push(
                    key,
                    DrawRecord {
                        texture: self.textures.record(places),
                        sphere_center: sphere_center.to_array(),
                        sphere_radius,
                        first_index: model.geometry.indices.start + range.start,
                        index_count: range.end - range.start,
                        base_vertex: model.geometry.vertices.start as i32 + primitive.base_vertex,
                        views,
                        ..record
                    },
                );
            }
        }
    }

    /// Adds the draws of a mesh that is not a model. `turns` are around its origin, in the previous image
    /// then in this one.
    fn collect_mesh(&self, mesh: &UploadedStaticMesh, turns: [Mat4; 2], group: &mut DrawGroup) {
        let origin = GridPosition::new(mesh.origin);
        let [previous_transform, transform] =
            turns.map(|turn| Mat4::from_translation(origin.offset) * turn);
        for part in &mesh.parts {
            let description = &part.description;
            let [red, green, blue] = description.base_color;
            let material = Material {
                base_color: [red, green, blue, 1.0],
                metallic: description.metallic,
                roughness: description.roughness,
                // The shader only shows it at night.
                emitted_luminance: -description.night_luminance,
                double_sided: false,
                is_glass: false,
                surface: None,
            };
            let key = BucketKey {
                kind: if part.is_thin {
                    DrawKind::Thin
                } else {
                    DrawKind::SingleSided
                },
                geometry_block: mesh.geometry.block,
                texture_bucket: self.textures.bucket(mesh.texture),
            };
            let range = &description.index_range;
            group.push(
                key,
                DrawRecord {
                    texture: mesh.texture,
                    sphere_center: transform.transform_point3(mesh.sphere_center).to_array(),
                    sphere_radius: mesh.sphere_radius,
                    first_index: mesh.geometry.indices.start + range.start,
                    index_count: range.end - range.start,
                    base_vertex: mesh.geometry.vertices.start as i32,
                    views: if description.casts_shadow {
                        IN_EVERY_VIEW
                    } else {
                        IN_CAMERA
                    },
                    surface: description
                        .surface
                        .map_or([0; 3], |surface| surface.record(true)),
                    ..DrawRecord::new(origin.cell, transform, previous_transform, &material, 0.0)
                },
            );
        }
    }

    /// A material of the model and its textures, with what the light of the instance changes.
    fn shining_material(
        &self,
        model: &Model,
        material_index: usize,
        instance: &ModelInstance,
    ) -> (Material, TexturePlaces) {
        let light = &instance.light;
        let mut material = model.materials[material_index];
        let mut places = model.textures[material_index];
        if let Some((screen, luminance)) = light.screen
            && let Some(image) = self.screens.get(&screen)
        {
            material.base_color = [1.0; 4];
            material.emitted_luminance = luminance;
            places.color = image.place;
        }
        let lamp = light
            .lamps
            .iter()
            .find(|(index, _)| *index == material_index);
        if let Some((_, luminance)) = lamp {
            material = material.as_lamp(model.surface_colors[material_index], *luminance);
        }
        (material, places)
    }
}

impl Placement {
    fn of(instance: &ModelInstance) -> Self {
        Self {
            position: instance.position,
            orientation: instance.orientation,
            scale: instance.scale,
        }
    }

    /// To axes parallel to the world, centred on `origin`.
    fn transform_from(&self, origin: DVec3) -> Mat4 {
        Mat4::from_scale_rotation_translation(
            self.scale,
            self.orientation,
            (self.position - origin).as_vec3(),
        )
    }
}

/// From a node to the axes of the instance. An instance of a single node takes its place.
fn node_transform(instance: &ModelInstance, node: &DrawnNode) -> Mat4 {
    if instance.node.is_some() {
        Mat4::IDENTITY
    } else {
        node.transform
    }
}

/// Center and radius of the sphere around a node, once transformed.
fn node_sphere(node: &DrawnNode, transform: Mat4) -> (Vec3, f32) {
    let scale = transform.to_scale_rotation_translation().0.abs();
    (
        transform.transform_point3(node.sphere_center),
        node.sphere_radius * scale.max_element(),
    )
}

/// The chosen level and the one of the distant shadows, with the views that show each one.
fn drawn_levels(node: &DrawnNode, level: usize) -> [(&DetailLevel, u32); 2] {
    let shown = &node.detail_levels[level];
    let Some(reduced) = node.detail_levels.get(1).filter(|_| level == 0) else {
        return [(shown, IN_EVERY_VIEW), (shown, 0)];
    };
    let detailed_cascades = if node.is_interior {
        DETAILED_INTERIOR_CASCADES
    } else {
        DETAILED_CASCADES
    };
    // The camera, then the first cascades.
    let detailed_views = (1 << (1 + detailed_cascades)) - 1;
    [
        (shown, detailed_views),
        (reduced, IN_EVERY_VIEW & !detailed_views),
    ]
}

fn choose_detail_level(
    previous_level: Option<usize>,
    size_in_pixels: f32,
    level_count: usize,
) -> usize {
    let level_for = |margin: f32| {
        DETAIL_LEVEL_SIZES
            .iter()
            .filter(|limit| size_in_pixels < **limit * margin)
            .count()
            .min(level_count - 1)
    };
    let finest = level_for(1.0);
    previous_level.map_or(finest, |level| {
        level.clamp(finest, level_for(DETAIL_LEVEL_MARGIN))
    })
}

fn ground_uniforms(camera_position: DVec3, is_grid_shown: bool) -> GroundUniforms {
    let half_side = f64::from(GROUND_TILES_PER_SIDE / 2);
    let first_corner =
        ((camera_position / GROUND_TILE_SIZE).floor() - half_side) * GROUND_TILE_SIZE;
    GroundUniforms {
        first_corner: (first_corner.with_y(GROUND_HEIGHT) - camera_position)
            .as_vec3()
            .to_array(),
        grid_strength: f32::from(is_grid_shown),
        tile_size: GROUND_TILE_SIZE as f32,
        tiles_per_side: GROUND_TILES_PER_SIDE,
        padding: [0; 2],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detail_levels_do_not_flicker_around_a_limit() {
        assert_eq!(choose_detail_level(None, 500.0, 3), 0);
        assert_eq!(choose_detail_level(None, 100.0, 3), 1);
        assert_eq!(choose_detail_level(None, 10.0, 3), 2);
        assert_eq!(choose_detail_level(None, 10.0, 1), 0);
        // Just above the limit, the previous level is kept.
        assert_eq!(choose_detail_level(Some(1), 150.0, 3), 1);
        assert_eq!(choose_detail_level(Some(0), 150.0, 3), 0);
        assert_eq!(choose_detail_level(Some(1), 170.0, 3), 0);
        assert_eq!(choose_detail_level(Some(2), 500.0, 3), 0);
    }
}
