//! The scene pass: draws the models, the static meshes and the ground.

use std::collections::BTreeMap;
use std::num::NonZeroU64;
use std::ops::Range;
use std::path::Path;

use bytemuck::{Pod, Zeroable};
use glam::camera::rh::proj::directx::perspective_infinite_reverse;
use glam::{DVec3, Mat4, Vec3, Vec4};
use wgpu::util::{BufferInitDescriptor, DeviceExt};

use super::model::{self, DrawnNode, ModelSummary};
use super::pipelines::{DrawInstance, Pipelines};
use super::profile::RenderingProfile;
use super::static_mesh::{Frustum, StaticMesh, UploadedStaticMesh};
use crate::scene::{ModelInstance, Scene};

const NEAR_PLANE_DISTANCE: f32 = 0.05;
/// Linear colour of the visible sky, with a luminance of 1.
const SKY_TINT: Vec3 = Vec3::new(0.684, 1.045, 1.482);

// The tile size and count must match scene.wgsl.
const GROUND_TILE_SIZE: f64 = 1000.0;
const GROUND_TILE_COUNT: usize = GROUND_TILES_PER_SIDE * GROUND_TILES_PER_SIDE;
const GROUND_TILES_PER_SIDE: usize = 5;
/// Metres. Leaves room above it for the ballast and the rails.
const GROUND_HEIGHT: f64 = -0.75;

const INITIAL_DRAW_CAPACITY: u64 = 256;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SceneUniforms {
    view_projection: Mat4,
    direction_to_sun: Vec4,
    sky_color: Vec4,
    exposure: f32,
    sun_illuminance: f32,
    sky_illuminance: f32,
    grid_strength: f32,
    ground_tile_offsets: [Vec4; GROUND_TILE_COUNT],
}

pub const SCENE_UNIFORMS_SIZE: wgpu::BufferSize =
    NonZeroU64::new(size_of::<SceneUniforms>() as u64).expect("the structure is not empty");

struct Model {
    summary: ModelSummary,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    drawn_nodes: Vec<DrawnNode>,
}

struct Draw<'a> {
    vertex_buffer: &'a wgpu::Buffer,
    index_buffer: &'a wgpu::Buffer,
    index_range: Range<u32>,
    base_vertex: i32,
    double_sided: bool,
}

/// What changes from one image to the next.
pub struct SceneView<'a> {
    pub scene: &'a Scene,
    pub profile: &'a RenderingProfile,
    pub is_ground_grid_shown: bool,
    pub width: u32,
    pub height: u32,
    pub color_view: &'a wgpu::TextureView,
    pub depth_view: &'a wgpu::TextureView,
    pub timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'a>>,
}

pub struct SceneDrawer {
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    draw_instance_buffer: wgpu::Buffer,
    models: BTreeMap<String, Model>,
    static_meshes: Vec<UploadedStaticMesh>,
}

impl SceneDrawer {
    pub fn new(device: &wgpu::Device, bind_group_layout: &wgpu::BindGroupLayout) -> Self {
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene uniforms"),
            size: SCENE_UNIFORMS_SIZE.get(),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene"),
            layout: bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });
        Self {
            uniform_buffer,
            bind_group,
            draw_instance_buffer: create_draw_instance_buffer(
                device,
                INITIAL_DRAW_CAPACITY * size_of::<DrawInstance>() as wgpu::BufferAddress,
            ),
            models: BTreeMap::new(),
            static_meshes: Vec::new(),
        }
    }

    /// Replaces the model already loaded under this identifier, if any.
    pub fn load_model(
        &mut self,
        device: &wgpu::Device,
        identifier: &str,
        path: &Path,
    ) -> anyhow::Result<()> {
        let model_data = model::read_model_file(identifier, path)?;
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
        self.models.insert(
            identifier.to_owned(),
            Model {
                summary: model_data.summary,
                vertex_buffer,
                index_buffer,
                drawn_nodes: model_data.drawn_nodes,
            },
        );
        Ok(())
    }

    /// Sorted by identifier.
    pub fn models(&self) -> impl Iterator<Item = &ModelSummary> {
        self.models.values().map(|model| &model.summary)
    }

    pub fn add_static_mesh(&mut self, device: &wgpu::Device, mesh: StaticMesh) {
        self.static_meshes
            .extend(UploadedStaticMesh::new(device, mesh));
    }

    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        pipelines: &Pipelines,
        view: SceneView<'_>,
    ) {
        let uniforms = scene_uniforms(&view);
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));

        let mut draw_instances = Vec::new();
        let mut draws = Vec::new();
        for instance in &view.scene.instances {
            if let Some(model) = self.models.get(&instance.model) {
                let camera_position = view.scene.camera.position;
                collect_model(
                    model,
                    instance,
                    camera_position,
                    &mut draw_instances,
                    &mut draws,
                );
            }
        }
        collect_static_meshes(&self.static_meshes, &view, &mut draw_instances, &mut draws);

        let draw_instance_bytes: &[u8] = bytemuck::cast_slice(&draw_instances);
        let required_size = draw_instance_bytes.len() as wgpu::BufferAddress;
        if required_size > self.draw_instance_buffer.size() {
            self.draw_instance_buffer =
                create_draw_instance_buffer(device, required_size.next_power_of_two());
        }
        queue.write_buffer(&self.draw_instance_buffer, 0, draw_instance_bytes);

        let sky_color = uniforms.sky_color.as_dvec4();
        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: view.color_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: sky_color.x,
                        g: sky_color.y,
                        b: sky_color.z,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: view.depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: view.timestamp_writes,
            ..Default::default()
        });
        render_pass.set_bind_group(0, &self.bind_group, &[]);
        render_pass.set_vertex_buffer(1, self.draw_instance_buffer.slice(..));
        for (draw_index, draw) in (0..).zip(draws) {
            render_pass.set_pipeline(if draw.double_sided {
                &pipelines.double_sided_mesh
            } else {
                &pipelines.single_sided_mesh
            });
            render_pass.set_vertex_buffer(0, draw.vertex_buffer.slice(..));
            render_pass.set_index_buffer(draw.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            render_pass.draw_indexed(
                draw.index_range,
                draw.base_vertex,
                draw_index..draw_index + 1,
            );
        }
        render_pass.set_pipeline(&pipelines.ground);
        render_pass.draw(0..6, 0..GROUND_TILE_COUNT as u32);
    }
}

fn scene_uniforms(view: &SceneView<'_>) -> SceneUniforms {
    let camera = &view.scene.camera;
    let projection = perspective_infinite_reverse(
        camera.vertical_field_of_view,
        view.width as f32 / view.height as f32,
        NEAR_PLANE_DISTANCE,
    );
    let world_to_view_rotation = Mat4::from_quat(camera.orientation().conjugate());
    let exposure = view.profile.exposure();
    let sky_illuminance = view.profile.sky_illuminance();
    let sky_luminance = sky_illuminance / std::f32::consts::PI;
    SceneUniforms {
        view_projection: projection * world_to_view_rotation,
        direction_to_sun: view.scene.direction_to_sun.extend(0.0),
        sky_color: (SKY_TINT * sky_luminance * exposure).extend(1.0),
        exposure,
        sun_illuminance: view.profile.sun_illuminance(),
        sky_illuminance,
        grid_strength: f32::from(view.is_ground_grid_shown),
        ground_tile_offsets: ground_tile_offsets(camera.position),
    }
}

fn collect_model<'a>(
    model: &'a Model,
    instance: &ModelInstance,
    camera_position: DVec3,
    draw_instances: &mut Vec<DrawInstance>,
    draws: &mut Vec<Draw<'a>>,
) {
    let instance_transform = Mat4::from_rotation_translation(
        instance.orientation,
        (instance.position - camera_position).as_vec3(),
    );
    for node in &model.drawn_nodes {
        let transform = match &instance.node {
            None => instance_transform * node.transform,
            Some(name) if *name == node.name => instance_transform,
            Some(_) => continue,
        }
        .to_cols_array_2d();
        for primitive in &node.primitives {
            draw_instances.push(DrawInstance {
                transform,
                base_color: primitive.base_color,
                metallic: primitive.metallic,
                roughness: primitive.roughness,
            });
            draws.push(Draw {
                vertex_buffer: &model.vertex_buffer,
                index_buffer: &model.index_buffer,
                index_range: primitive.index_range.clone(),
                base_vertex: primitive.base_vertex,
                double_sided: primitive.double_sided,
            });
        }
    }
}

fn collect_static_meshes<'a>(
    static_meshes: &'a [UploadedStaticMesh],
    view: &SceneView<'_>,
    draw_instances: &mut Vec<DrawInstance>,
    draws: &mut Vec<Draw<'a>>,
) {
    let camera = &view.scene.camera;
    let frustum = Frustum::new(
        camera.orientation(),
        camera.vertical_field_of_view,
        view.width as f32 / view.height as f32,
    );
    for mesh in static_meshes {
        let camera_relative_origin = (mesh.origin - camera.position).as_vec3();
        if !mesh.is_visible(&frustum, camera_relative_origin) {
            continue;
        }
        let transform = Mat4::from_translation(camera_relative_origin).to_cols_array_2d();
        for part in &mesh.parts {
            draw_instances.push(DrawInstance {
                transform,
                base_color: part.base_color,
                metallic: part.metallic,
                roughness: part.roughness,
            });
            draws.push(Draw {
                vertex_buffer: &mesh.vertex_buffer,
                index_buffer: &mesh.index_buffer,
                index_range: part.index_range.clone(),
                base_vertex: 0,
                double_sided: false,
            });
        }
    }
}

/// Tile corners relative to the camera, for the tile under the camera and those around it.
fn ground_tile_offsets(camera_position: DVec3) -> [Vec4; GROUND_TILE_COUNT] {
    let half_side = (GROUND_TILES_PER_SIDE / 2) as f64;
    let first_tile = (camera_position / GROUND_TILE_SIZE).floor() - half_side;
    std::array::from_fn(|index| {
        let column = (index % GROUND_TILES_PER_SIDE) as f64;
        let row = (index / GROUND_TILES_PER_SIDE) as f64;
        let tile_corner = DVec3::new(
            (first_tile.x + column) * GROUND_TILE_SIZE,
            GROUND_HEIGHT,
            (first_tile.z + row) * GROUND_TILE_SIZE,
        );
        (tile_corner - camera_position).as_vec3().extend(0.0)
    })
}

fn create_draw_instance_buffer(device: &wgpu::Device, size: wgpu::BufferAddress) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("draw instances"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
