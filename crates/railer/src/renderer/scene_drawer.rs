//! The scene: models, static meshes and the ground, for the geometry, transparent and shadow
//! passes.
//!
//! Interface for the shadows. `prepare_frame` has already run when they are encoded.
//!
//! ```ignore
//! /// Vertex buffers of a depth-only pipeline. Use it without culling: parts can be two-sided.
//! /// WGSL: @location(0) position: vec3<f32>, @location(1) transform_x: vec4<f32>,
//! /// @location(2) transform_y: vec4<f32>, @location(3) transform_z: vec4<f32>.
//! /// camera_relative_position = vec4<f32>(position, 1.0) * mat3x4<f32>(transform_x, transform_y, transform_z)
//! pub const DEPTH_ONLY_VERTEX_BUFFERS: [Option<wgpu::VertexBufferLayout<'static>>; 2];
//!
//! /// The shadow casters inside a volume (glass and wires are left out).
//! pub fn depth_draws(&self, volume: &Frustum) -> DepthDraws;
//! /// Sets both vertex buffers and the index buffers. The caller sets the pipeline and bind groups.
//! pub fn draw_depth_only(&self, render_pass: &mut wgpu::RenderPass<'_>, casters: &DepthDraws);
//!
//! // In static_mesh.rs. Camera-relative. `axes` holds right, up and the direction to the sun, as unit
//! // columns. The volume has no limit towards the sun, so that nothing casting a shadow is missed.
//! pub fn Frustum::orthographic(axes: glam::Mat3, center: Vec3, half_extents: Vec3) -> Frustum;
//!
//! // In timings.rs. What an encode function receives to measure its GPU time, as `Option<PassTimer>`:
//! // timer.and_then(|timer| timer.render(is_first, is_last)) gives the timestamp_writes of a render
//! // pass, and timer.compute(is_first, is_last) those of a compute pass.
//! ```

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use glam::{DVec3, Mat4, Quat, Vec2, Vec3};
use wgpu::util::{BufferInitDescriptor, DeviceExt};

use super::fullscreen_pass::create_bind_group;
use super::material_test::{build_sphere, place_spheres};
use super::material_textures::{MaterialTextures, ScreenTexture};
use super::model::{DrawnNode, Material, ModelData, ModelSummary, Vertex};
use super::pipelines::{BindGroupLayouts, GeometryPipelines, Pipelines, TransparentPipelines};
use super::static_mesh::{Frustum, StaticMesh, UploadedStaticMesh};
use crate::scene::{ModelId, ModelInstance, Scene};

/// Metres.
const GROUND_TILE_SIZE: f64 = 1000.0;
/// Far enough for the edge to be lost in the haze.
const GROUND_TILES_PER_SIDE: u32 = 41;
/// Metres. Leaves room above it for the ballast and the rails.
const GROUND_HEIGHT: f64 = -0.75;

/// Size on screen, in pixels, below which each reduced level of detail is used. The levels lose
/// details smaller than 3 % and 12 % of the size of the part.
const DETAIL_LEVEL_SIZES: [f32; 2] = [140.0, 35.0];
/// A part must grow this much beyond the limit before it gets its details back, so that it does not
/// change at every frame.
const DETAIL_LEVEL_MARGIN: f32 = 1.2;

/// Metres in one frame. Beyond, an instance did not move but was placed somewhere else.
const LARGEST_MOVEMENT: f64 = 30.0;

const INITIAL_DRAW_CAPACITY: u64 = 256;

/// How much a highlighted colour goes towards white.
const HIGHLIGHT_STRENGTH: f32 = 0.12;

/// One drawn primitive. Read as per-instance vertex data. Transforms go to axes parallel to the
/// world, centred on the camera, and are stored by rows.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DrawInstance {
    transform: [[f32; 4]; 3],
    /// Where the object was in the previous image, relative to the current camera.
    previous_transform: [[f32; 4]; 3],
    base_color: [f32; 4],
    metallic: f32,
    roughness: f32,
    emitted_luminance: f32,
    lamp_illuminance: f32,
}

pub const DEPTH_ONLY_VERTEX_BUFFERS: [Option<wgpu::VertexBufferLayout<'static>>; 2] = [
    Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<Vertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32x3],
    }),
    Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<DrawInstance>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![1 => Float32x4, 2 => Float32x4, 3 => Float32x4],
    }),
];

pub const MESH_VERTEX_BUFFERS: [Option<wgpu::VertexBufferLayout<'static>>; 2] = [
    Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<Vertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x3,
            4 => Float32x3,
            5 => Float32x2,
            6 => Float32x3,
            7 => Float32,
        ],
    }),
    Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<DrawInstance>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![
            1 => Float32x4,
            2 => Float32x4,
            3 => Float32x4,
            8 => Float32x4,
            9 => Float32x4,
            10 => Float32x4,
            11 => Float32x4,
            12 => Float32x4,
        ],
    }),
];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GroundUniforms {
    first_corner: [f32; 3],
    grid_strength: f32,
    tile_size: f32,
    tiles_per_side: u32,
    padding: [u32; 2],
}

struct Model {
    summary: Arc<ModelSummary>,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    drawn_nodes: Vec<DrawnNode>,
    materials: Vec<Material>,
    /// One per material, like the textures.
    surface_colors: Vec<[f32; 4]>,
    textures: Vec<wgpu::BindGroup>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DrawKind {
    Solid,
    /// Wires and rails: solid where they are at least one pixel wide, blended elsewhere.
    Thin,
    Glass,
}

struct Draw {
    kind: DrawKind,
    double_sided: bool,
    is_in_view: bool,
    casts_shadow: bool,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    index_range: Range<u32>,
    base_vertex: i32,
    texture: wgpu::BindGroup,
    sphere_center: Vec3,
    sphere_radius: f32,
}

/// The draws of one shadow map, as indices in the draws of the frame.
pub struct DepthDraws {
    draw_indices: Vec<usize>,
}

/// Identifier of the instance, and number of the drawn node.
type DrawnPart = (u64, usize);

/// What a part looked like in the last image shown in the window.
struct PartHistory {
    /// Those of the instance.
    position: DVec3,
    orientation: Quat,
    scale: Vec3,
    detail_level: usize,
}

pub struct FrameContent<'a> {
    pub scene: &'a Scene,
    pub resolution: Vec2,
    pub is_ground_grid_shown: bool,
    /// Replaces the scene.
    pub is_material_test: bool,
    /// Replaces the flat ground.
    pub has_terrain: bool,
    /// The next frame will look for what moved since this one.
    pub is_remembered: bool,
}

pub struct SceneDrawer {
    draw_instance_buffer: wgpu::Buffer,
    ground_uniform_buffer: wgpu::Buffer,
    ground_bind_group: wgpu::BindGroup,
    material_textures: MaterialTextures,
    /// `ModelId` is a place in this list.
    models: Vec<Model>,
    screens: BTreeMap<usize, ScreenTexture>,
    static_meshes: Vec<UploadedStaticMesh>,
    material_test_sphere: Option<UploadedStaticMesh>,
    draws: Vec<Draw>,
    is_ground_drawn: bool,
    part_history: HashMap<DrawnPart, PartHistory>,
    /// Emptied, and kept for its memory.
    spare_part_history: HashMap<DrawnPart, PartHistory>,
}

impl SceneDrawer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, layouts: &BindGroupLayouts) -> Self {
        let ground_uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ground"),
            size: size_of::<GroundUniforms>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            draw_instance_buffer: create_draw_instance_buffer(
                device,
                INITIAL_DRAW_CAPACITY * size_of::<DrawInstance>() as wgpu::BufferAddress,
            ),
            ground_bind_group: create_bind_group(
                device,
                "ground",
                &layouts.ground,
                &[ground_uniform_buffer.as_entire_binding()],
            ),
            ground_uniform_buffer,
            material_textures: MaterialTextures::new(device, queue, &layouts.material),
            models: Vec::new(),
            screens: BTreeMap::new(),
            static_meshes: Vec::new(),
            material_test_sphere: UploadedStaticMesh::new(device, build_sphere()),
            draws: Vec::new(),
            is_ground_drawn: false,
            part_history: HashMap::new(),
            spare_part_history: HashMap::new(),
        }
    }

    /// Replaces the model already added under this identifier, if any.
    pub fn add_model(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layouts: &BindGroupLayouts,
        pipelines: &Pipelines,
        model_data: ModelData,
    ) -> anyhow::Result<ModelId> {
        let identifier = model_data.summary.identifier.as_str();
        let textures = model_data
            .materials
            .iter()
            .map(|material| match &material.base_color_image {
                Some(image) => self
                    .material_textures
                    .upload(device, queue, layouts, pipelines, image),
                None => Ok(self.material_textures.white.clone()),
            })
            .collect::<anyhow::Result<Vec<wgpu::BindGroup>>>()?;
        let vertex_buffer = device.create_buffer_init(&BufferInitDescriptor {
            label: Some(identifier),
            contents: bytemuck::cast_slice(&model_data.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = device.create_buffer_init(&BufferInitDescriptor {
            label: Some(identifier),
            contents: bytemuck::cast_slice(&model_data.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        log::info!(
            "loaded {identifier}: {} triangles, size {:?} m",
            model_data.summary.triangle_count,
            model_data.summary.size_metres
        );
        let materials = &model_data.materials;
        let model = Model {
            materials: materials.iter().map(|data| data.material).collect(),
            surface_colors: materials.iter().map(|data| data.surface_color).collect(),
            summary: model_data.summary,
            vertex_buffer,
            index_buffer,
            drawn_nodes: model_data.drawn_nodes,
            textures,
        };
        let known_index = self
            .models
            .iter()
            .position(|known| known.summary.identifier == model.summary.identifier);
        if let Some(index) = known_index {
            self.models[index] = model;
            return Ok(ModelId(index));
        }
        self.models.push(model);
        Ok(ModelId(self.models.len() - 1))
    }

    /// In the order of their `ModelId`.
    pub fn models(&self) -> impl Iterator<Item = &ModelSummary> {
        self.models.iter().map(|model| &*model.summary)
    }

    /// The texture to draw on for this screen, which every image then shows.
    pub fn screen_texture(
        &mut self,
        device: &wgpu::Device,
        layouts: &BindGroupLayouts,
        screen: usize,
        size: [u32; 2],
    ) -> &wgpu::Texture {
        let is_reusable = self
            .screens
            .get(&screen)
            .is_some_and(|known| known.size() == size);
        if !is_reusable {
            let texture = self.material_textures.create_screen(device, layouts, size);
            self.screens.insert(screen, texture);
        }
        &self.screens[&screen].texture
    }

    pub fn clear_static_meshes(&mut self) {
        self.static_meshes.clear();
    }

    pub fn add_static_mesh(&mut self, device: &wgpu::Device, mesh: StaticMesh) {
        self.static_meshes
            .extend(UploadedStaticMesh::new(device, mesh));
    }

    /// Lists what the passes of the frame will draw. Returns true when no instance continues
    /// the last remembered frame, which happens when the train is replaced or moved at once.
    pub fn prepare_frame(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        content: &FrameContent<'_>,
    ) -> bool {
        let camera = &content.scene.camera;
        let frustum = Frustum::new(
            camera.orientation(),
            camera.vertical_field_of_view,
            content.resolution.x / content.resolution.y,
        );
        // The draws are taken out while they are filled, because their content comes from `self`.
        let mut draws = std::mem::take(&mut self.draws);
        draws.clear();
        let mut draw_instances = Vec::new();
        let mut part_history = std::mem::take(&mut self.spare_part_history);
        part_history.clear();
        let mut is_any_part_known = false;
        if content.is_material_test {
            self.collect_material_test(content, &mut draws, &mut draw_instances);
        } else {
            for instance in &content.scene.instances {
                is_any_part_known |= self.collect_instance(
                    instance,
                    content,
                    &frustum,
                    &mut draws,
                    &mut draw_instances,
                    &mut part_history,
                );
            }
            self.collect_static_meshes(content, &frustum, &mut draws, &mut draw_instances);
        }
        self.draws = draws;
        self.is_ground_drawn = !content.is_material_test && !content.has_terrain;

        let draw_instance_bytes: &[u8] = bytemuck::cast_slice(&draw_instances);
        let required_size = draw_instance_bytes.len() as wgpu::BufferAddress;
        if required_size > self.draw_instance_buffer.size() {
            self.draw_instance_buffer =
                create_draw_instance_buffer(device, required_size.next_power_of_two());
        }
        queue.write_buffer(&self.draw_instance_buffer, 0, draw_instance_bytes);
        let ground_uniforms = ground_uniforms(camera.position, content.is_ground_grid_shown);
        queue.write_buffer(
            &self.ground_uniform_buffer,
            0,
            bytemuck::bytes_of(&ground_uniforms),
        );

        let are_parts_new = !part_history.is_empty() && !is_any_part_known;
        if content.is_remembered {
            std::mem::swap(&mut self.part_history, &mut part_history);
        }
        self.spare_part_history = part_history;
        are_parts_new
    }

    fn last_seen(&self, part: DrawnPart, position: DVec3) -> Option<&PartHistory> {
        self.part_history
            .get(&part)
            .filter(|history| history.position.distance(position) < LARGEST_MOVEMENT)
    }

    /// Returns true when at least one of its parts was in the last remembered frame.
    fn collect_instance(
        &self,
        instance: &ModelInstance,
        content: &FrameContent<'_>,
        frustum: &Frustum,
        draws: &mut Vec<Draw>,
        draw_instances: &mut Vec<DrawInstance>,
        part_history: &mut HashMap<DrawnPart, PartHistory>,
    ) -> bool {
        let Some(model) = self.models.get(instance.model.0) else {
            return false;
        };
        let camera = &content.scene.camera;
        let place = |position: DVec3, orientation: Quat, scale: Vec3| {
            Mat4::from_scale_rotation_translation(
                scale,
                orientation,
                (position - camera.position).as_vec3(),
            )
        };
        let instance_transform = place(instance.position, instance.orientation, instance.scale);
        let node_indices = match instance.node {
            Some(node_index) => node_index..node_index + 1,
            None => 0..model.drawn_nodes.len(),
        };

        let mut is_any_part_known = false;
        for node_index in node_indices {
            let Some(node) = model.drawn_nodes.get(node_index) else {
                continue;
            };
            let part = (instance.instance_id, node_index);
            let history = self.last_seen(part, instance.position);
            is_any_part_known |= history.is_some();
            let previous_instance_transform = history.map_or(instance_transform, |history| {
                place(history.position, history.orientation, history.scale)
            });
            let node_transform = if instance.node.is_some() {
                Mat4::IDENTITY
            } else {
                node.transform
            };
            let transform = instance_transform * node_transform;
            let sphere_center = transform.transform_point3(node.sphere_center);
            let scale = transform.to_scale_rotation_translation().0.abs();
            let sphere_radius = node.sphere_radius * scale.max_element();

            let distance = sphere_center.length().max(sphere_radius);
            let pixels_per_metre = content.resolution.y
                / (2.0 * (camera.vertical_field_of_view * 0.5).tan() * distance);
            let detail_level = choose_detail_level(
                history.map(|history| history.detail_level),
                2.0 * sphere_radius * pixels_per_metre,
                node.detail_levels.len(),
            );
            part_history.insert(
                part,
                PartHistory {
                    position: instance.position,
                    orientation: instance.orientation,
                    scale: instance.scale,
                    detail_level,
                },
            );

            let level = &node.detail_levels[detail_level];
            let level_transform = transform * level.transform;
            let previous_level_transform =
                previous_instance_transform * node_transform * level.transform;
            let is_in_view = frustum.touches_sphere(sphere_center, sphere_radius);
            for primitive in &level.primitives {
                let (material, texture) =
                    self.shining_material(model, primitive.material, instance);
                draw_instances.push(DrawInstance {
                    lamp_illuminance: instance.light.lamp_illuminance,
                    ..DrawInstance::new(level_transform, previous_level_transform, &material)
                });
                draws.push(Draw {
                    kind: if material.is_glass {
                        DrawKind::Glass
                    } else {
                        DrawKind::Solid
                    },
                    double_sided: material.double_sided,
                    is_in_view,
                    casts_shadow: !material.is_glass,
                    vertex_buffer: model.vertex_buffer.clone(),
                    index_buffer: model.index_buffer.clone(),
                    index_range: primitive.index_range.clone(),
                    base_vertex: primitive.base_vertex,
                    texture: texture.clone(),
                    sphere_center,
                    sphere_radius,
                });
            }
        }
        is_any_part_known
    }

    /// A material of the model, with what the light of the instance changes.
    fn shining_material<'a>(
        &'a self,
        model: &'a Model,
        material_index: usize,
        instance: &ModelInstance,
    ) -> (Material, &'a wgpu::BindGroup) {
        let light = &instance.light;
        let mut material = model.materials[material_index];
        let mut texture = &model.textures[material_index];
        if let Some((screen, luminance)) = light.screen
            && let Some(image) = self.screens.get(&screen)
        {
            material.base_color = [1.0; 4];
            material.emitted_luminance = luminance;
            texture = &image.bind_group;
        }
        let lamp = light
            .lamps
            .iter()
            .find(|(index, _)| *index == material_index);
        if let Some((_, luminance)) = lamp {
            material = material.as_lamp(model.surface_colors[material_index], *luminance);
        }
        if light.is_highlighted {
            for channel in &mut material.base_color[..3] {
                *channel += (1.0 - *channel) * HIGHLIGHT_STRENGTH;
            }
        }
        (material, texture)
    }

    fn collect_static_meshes(
        &self,
        content: &FrameContent<'_>,
        frustum: &Frustum,
        draws: &mut Vec<Draw>,
        draw_instances: &mut Vec<DrawInstance>,
    ) {
        for mesh in &self.static_meshes {
            let origin = (mesh.origin - content.scene.camera.position).as_vec3();
            let transform = Mat4::from_translation(origin);
            let sphere_center = origin + mesh.sphere_center;
            let is_in_view = frustum.touches_sphere(sphere_center, mesh.sphere_radius);
            for part in &mesh.parts {
                let description = &part.description;
                let [red, green, blue] = description.base_color;
                let material = Material {
                    base_color: [red, green, blue, 1.0],
                    metallic: description.metallic,
                    roughness: description.roughness,
                    emitted_luminance: 0.0,
                    double_sided: false,
                    is_glass: false,
                };
                draw_instances.push(DrawInstance::new(transform, transform, &material));
                draws.push(Draw {
                    kind: if part.is_thin {
                        DrawKind::Thin
                    } else {
                        DrawKind::Solid
                    },
                    double_sided: false,
                    is_in_view,
                    casts_shadow: description.casts_shadow,
                    vertex_buffer: mesh.vertex_buffer.clone(),
                    index_buffer: mesh.index_buffer.clone(),
                    index_range: description.index_range.clone(),
                    base_vertex: 0,
                    texture: self.material_textures.white.clone(),
                    sphere_center,
                    sphere_radius: mesh.sphere_radius,
                });
            }
        }
    }

    fn collect_material_test(
        &self,
        content: &FrameContent<'_>,
        draws: &mut Vec<Draw>,
        draw_instances: &mut Vec<DrawInstance>,
    ) {
        let Some(sphere) = &self.material_test_sphere else {
            return;
        };
        for (transform, material) in place_spheres(&content.scene.camera) {
            draw_instances.push(DrawInstance::new(transform, transform, &material));
            draws.push(Draw {
                kind: DrawKind::Solid,
                double_sided: false,
                is_in_view: true,
                casts_shadow: false,
                vertex_buffer: sphere.vertex_buffer.clone(),
                index_buffer: sphere.index_buffer.clone(),
                index_range: sphere.parts[0].description.index_range.clone(),
                base_vertex: 0,
                texture: self.material_textures.white.clone(),
                sphere_center: transform.w_axis.truncate(),
                sphere_radius: sphere.sphere_radius,
            });
        }
    }

    /// The caller sets the frame in group 0.
    pub fn draw_geometry(
        &self,
        render_pass: &mut wgpu::RenderPass<'_>,
        pipelines: &GeometryPipelines,
    ) {
        render_pass.set_vertex_buffer(1, self.draw_instance_buffer.slice(..));
        for (index, draw) in self.draws.iter().enumerate() {
            if !draw.is_in_view || draw.kind == DrawKind::Glass {
                continue;
            }
            render_pass.set_pipeline(match (draw.kind, draw.double_sided) {
                (DrawKind::Thin, _) => &pipelines.thin_mesh,
                (_, false) => &pipelines.single_sided_mesh,
                (_, true) => &pipelines.double_sided_mesh,
            });
            render_pass.set_bind_group(1, &draw.texture, &[]);
            draw.encode(render_pass, index);
        }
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
        render_pass.set_vertex_buffer(1, self.draw_instance_buffer.slice(..));
        let draws_in_view = |kind: DrawKind| {
            self.draws
                .iter()
                .enumerate()
                .filter(move |(_, draw)| draw.is_in_view && draw.kind == kind)
        };
        render_pass.set_pipeline(&pipelines.thin_mesh);
        for (index, draw) in draws_in_view(DrawKind::Thin) {
            render_pass.set_bind_group(3, &draw.texture, &[]);
            draw.encode(render_pass, index);
        }

        // From the farthest to the nearest.
        let mut glass: Vec<(usize, &Draw)> = draws_in_view(DrawKind::Glass).collect();
        glass.sort_by(|(_, first), (_, second)| {
            let distance = |draw: &Draw| draw.sphere_center.length_squared();
            distance(second).total_cmp(&distance(first))
        });
        for (index, draw) in glass {
            render_pass.set_pipeline(if draw.double_sided {
                &pipelines.double_sided_glass
            } else {
                &pipelines.single_sided_glass
            });
            render_pass.set_bind_group(3, &draw.texture, &[]);
            draw.encode(render_pass, index);
        }
    }

    pub fn depth_draws(&self, volume: &Frustum) -> DepthDraws {
        let draw_indices = self
            .draws
            .iter()
            .enumerate()
            .filter(|(_, draw)| {
                draw.casts_shadow && volume.touches_sphere(draw.sphere_center, draw.sphere_radius)
            })
            .map(|(index, _)| index)
            .collect();
        DepthDraws { draw_indices }
    }

    pub fn draw_depth_only(&self, render_pass: &mut wgpu::RenderPass<'_>, casters: &DepthDraws) {
        render_pass.set_vertex_buffer(1, self.draw_instance_buffer.slice(..));
        for &index in &casters.draw_indices {
            self.draws[index].encode(render_pass, index);
        }
    }
}

impl Draw {
    /// `index` is the place of the draw in the frame, and of its instance in the buffer.
    fn encode(&self, render_pass: &mut wgpu::RenderPass<'_>, index: usize) {
        let instance = index as u32;
        render_pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        render_pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        render_pass.draw_indexed(
            self.index_range.clone(),
            self.base_vertex,
            instance..instance + 1,
        );
    }
}

impl DrawInstance {
    fn new(transform: Mat4, previous_transform: Mat4, material: &Material) -> Self {
        let rows = |matrix: Mat4| {
            let [x, y, z, _] = matrix.transpose().to_cols_array_2d();
            [x, y, z]
        };
        Self {
            transform: rows(transform),
            previous_transform: rows(previous_transform),
            base_color: material.base_color,
            metallic: material.metallic,
            roughness: material.roughness,
            emitted_luminance: material.emitted_luminance,
            lamp_illuminance: 0.0,
        }
    }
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

fn create_draw_instance_buffer(device: &wgpu::Device, size: wgpu::BufferAddress) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("draw instances"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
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
