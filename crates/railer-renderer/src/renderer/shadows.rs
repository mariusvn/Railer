//! Shadows of the sun: four cascades of increasing size around the view, and contact shadows found
//! in the depth image.
//!
//! Shader modules: shadows_depth.wgsl alone for the cascades, common.wgsl + fullscreen.wgsl +
//! contact_shadows.wgsl for the contact shadows, and common.wgsl + shadows.wgsl + ... for the shaders
//! that call `sun_visibility`.

use std::num::NonZeroU64;

use bytemuck::{Pod, Zeroable};
use glam::{DVec3, IVec3, Mat3, Mat4, Vec2, Vec3, Vec4};

use super::culling::{CullView, CullingPipelines};
use super::draw_group::DEPTH_ONLY_VERTEX_BUFFERS;
use super::frame_uniforms::GridPosition;
use super::people_drawer::{PeopleDrawer, PeoplePipelines};
use super::scene_drawer::SceneDrawer;
use super::static_mesh::Frustum;
use super::terrain_drawer::{TerrainDrawer, TerrainPipelines};
use super::timings::PassTimer;
use super::vegetation_drawer::{VegetationDrawer, VegetationPipelines};
use crate::scene::Camera;

/// The low quality level leaves out the last one. Must match shaders/shadows.wgsl.
pub const MOST_CASCADES: usize = 4;

const SHADOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// One channel: 1 is lit.
pub const CONTACT_SHADOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

/// Metres from the camera, along its axis, that each cascade covers.
const CASCADE_DISTANCES: [f32; MOST_CASCADES] = [15.0, 70.0, 325.0, 1500.0];
/// The same from the seat of the driver. The first cascade only holds the cab: on a desk so close to
/// the eyes, texels of more than a few millimetres show as teeth along the shadows.
const CAB_CASCADE_DISTANCES: [f32; MOST_CASCADES] = [3.0, 50.0, 300.0, 1500.0];
/// Each cascade starts before the end of the previous one, for the blending between them.
const CASCADE_OVERLAP: f32 = 0.8;
/// Metres towards the sun, beyond the cascade, where objects keep their true depth. Farther ones are
/// flattened.
const DEPTH_MARGIN: f32 = 200.0;
/// The first cascades are drawn in every image, the others in turns.
const CASCADES_IN_EVERY_IMAGE: usize = 2;
/// Share of its size that a distant cascade can be away from its place without being drawn at once.
const LARGEST_CASCADE_DELAY: f64 = 0.1;
/// Radians. Turning the grid of the shadow maps makes every edge crawl, so the direction only
/// changes in steps, each time the sun moved this much: 5 seconds at its real speed.
const SUN_MOVEMENT_BEFORE_UPDATE: f32 = 0.0004;
/// About the radius of the sun: below, all of it has set.
const LOWEST_SUN_HEIGHT: f32 = -0.005;

/// Room for one projection, at the alignment required for uniform buffers.
const PROJECTION_STRIDE: u64 = 256;

/// A square of the plane facing the sun, and the box behind it.
#[derive(Clone, Copy)]
struct Cascade {
    /// World position. On a grid fixed to the world, so that its texels do not slide.
    center: DVec3,
    /// Right, up, and the direction to the sun.
    axes: Mat3,
    half_size: f32,
}

/// Must match shaders/shadows_depth.wgsl. The matrix comes first: some shaders only read it.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CascadeProjection {
    view_projection: Mat4,
    camera_cell: IVec3,
    cell_padding: u32,
    camera_offset: Vec3,
    offset_padding: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CascadeUniforms {
    to_shadow: Mat4,
    right: Vec3,
    size_metres: f32,
    up: Vec3,
    depth_metres: f32,
    direction_to_sun: Vec3,
    padding: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ShadowUniforms {
    cascades: [CascadeUniforms; MOST_CASCADES],
    is_enabled: u32,
    padding: [u32; 3],
}

const UNIFORMS_SIZE: u64 = size_of::<ShadowUniforms>() as u64;

/// To be created again when the shaders change.
pub struct ShadowPipelines {
    depth: wgpu::RenderPipeline,
    contact: wgpu::RenderPipeline,
}

/// What the shadows are drawn for.
pub struct ShadowView<'a> {
    pub camera: &'a Camera,
    pub direction_to_sun: Vec3,
    pub aspect_ratio: f32,
    pub frame_index: u32,
    /// Draws all the cascades. For a screenshot, which must not depend on the previous images.
    pub is_complete: bool,
    pub is_enabled: bool,
    /// From the seat of the driver.
    pub is_in_cab: bool,
}

pub struct Shadows {
    uniform_buffer: wgpu::Buffer,
    projection_buffer: wgpu::Buffer,
    /// One for each cascade.
    layer_views: Vec<wgpu::TextureView>,
    /// Texels along one side.
    map_size: u32,
    projection_layout: wgpu::BindGroupLayout,
    projection_bind_group: wgpu::BindGroup,
    contact_layout: wgpu::BindGroupLayout,
    bind_group_layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    direction_to_sun: Vec3,
    /// As they were last drawn.
    cascades: Vec<Option<Cascade>>,
}

impl Shadows {
    pub fn new(device: &wgpu::Device, map_size: u32, cascade_count: usize) -> Self {
        let create_buffer = |label, size| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let uniform_buffer = create_buffer("shadows", UNIFORMS_SIZE);
        let projection_buffer = create_buffer(
            "cascade projections",
            PROJECTION_STRIDE * cascade_count as u64,
        );
        let shadow_map = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow map"),
            size: wgpu::Extent3d {
                width: map_size,
                height: map_size,
                depth_or_array_layers: cascade_count as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SHADOW_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_map_view = shadow_map.create_view(&wgpu::TextureViewDescriptor::default());
        let layer_views = (0..cascade_count as u32)
            .map(|layer| {
                shadow_map.create_view(&wgpu::TextureViewDescriptor {
                    label: Some("shadow cascade"),
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: layer,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow comparison"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            // Lit when nothing is nearer to the sun. The depth is reversed.
            compare: Some(wgpu::CompareFunction::GreaterEqual),
            ..Default::default()
        });

        let projection_size = NonZeroU64::new(size_of::<CascadeProjection>() as u64);
        let projection_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cascade projection"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: projection_size,
                },
                count: None,
            }],
        });
        let projection_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cascade projection"),
            layout: &projection_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &projection_buffer,
                    offset: 0,
                    size: projection_size,
                }),
            }],
        });
        let contact_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("contact shadows"),
            entries: &[fragment_entry(
                0,
                depth_texture_type(wgpu::TextureViewDimension::D2),
            )],
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadows"),
            entries: &[
                fragment_entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: NonZeroU64::new(UNIFORMS_SIZE),
                    },
                ),
                fragment_entry(1, depth_texture_type(wgpu::TextureViewDimension::D2Array)),
                fragment_entry(
                    2,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                ),
            ],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadows"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&shadow_map_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        Self {
            uniform_buffer,
            projection_buffer,
            layer_views,
            map_size,
            projection_layout,
            projection_bind_group,
            contact_layout,
            bind_group_layout,
            bind_group,
            direction_to_sun: Vec3::Y,
            cascades: vec![None; cascade_count],
        }
    }

    /// For the shaders that include shadows.wgsl, in group 2.
    pub fn bind_group_layout(&self) -> &wgpu::BindGroupLayout {
        &self.bind_group_layout
    }

    pub fn bind_group(&self) -> &wgpu::BindGroup {
        &self.bind_group
    }

    /// `depth_module` holds shadows_depth.wgsl, and `contact_module` holds fullscreen.wgsl and
    /// contact_shadows.wgsl.
    pub fn create_pipelines(
        &self,
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        depth_module: &wgpu::ShaderModule,
        contact_module: &wgpu::ShaderModule,
    ) -> ShadowPipelines {
        let create_layout = |label, bind_group_layouts: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts,
                immediate_size: 0,
            })
        };
        let depth_layout = create_layout("shadow cascade", &[Some(&self.projection_layout)]);
        let contact_layout = create_layout(
            "contact shadows",
            &[Some(frame_layout), Some(&self.contact_layout)],
        );
        ShadowPipelines {
            depth: create_depth_pipeline(
                device,
                "shadow cascade",
                &depth_layout,
                depth_module,
                "vertex_shadow",
                &DEPTH_ONLY_VERTEX_BUFFERS,
            ),
            contact: device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("contact shadows"),
                layout: Some(&contact_layout),
                vertex: wgpu::VertexState {
                    module: contact_module,
                    entry_point: Some("vertex_fullscreen"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: contact_module,
                    entry_point: Some("fragment_contact_shadows"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(CONTACT_SHADOW_FORMAT.into())],
                }),
                multiview_mask: None,
                cache: None,
            }),
        }
    }

    pub fn projection_layout(&self) -> &wgpu::BindGroupLayout {
        &self.projection_layout
    }

    /// Runs even when the shadows are off, to tell the shaders. The draws of the frame must be ready.
    #[expect(
        clippy::too_many_arguments,
        reason = "called once, from the list of passes"
    )]
    pub fn encode(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        pipelines: &ShadowPipelines,
        culling_pipelines: &CullingPipelines,
        scene_drawer: &mut SceneDrawer,
        terrain: &TerrainDrawer,
        terrain_pipelines: &TerrainPipelines,
        vegetation: &VegetationDrawer,
        vegetation_pipelines: &VegetationPipelines,
        people: &PeopleDrawer,
        people_pipelines: &PeoplePipelines,
        view: &ShadowView<'_>,
        timer: Option<PassTimer<'_>>,
    ) {
        let is_enabled = view.is_enabled && view.direction_to_sun.y > LOWEST_SUN_HEIGHT;
        let mut drawn_cascades = Vec::new();
        if is_enabled {
            if view.is_complete
                || self.direction_to_sun.distance(view.direction_to_sun)
                    > SUN_MOVEMENT_BEFORE_UPDATE
            {
                self.direction_to_sun = view.direction_to_sun;
            }
            for (index, drawn) in self.cascades.iter_mut().enumerate() {
                let wanted = Cascade::new(index, view, self.direction_to_sun, self.map_size);
                if view.is_complete
                    || is_drawn_now(index, view.frame_index, drawn.as_ref(), &wanted)
                {
                    *drawn = Some(wanted);
                    drawn_cascades.push(index);
                }
            }
        }

        let camera_position = view.camera.position;
        let mut uniforms = ShadowUniforms::zeroed();
        uniforms.is_enabled = u32::from(is_enabled);
        for (cascade, uniforms) in self.cascades.iter().zip(&mut uniforms.cascades) {
            if let Some(cascade) = cascade {
                *uniforms = cascade.uniforms(camera_position);
            }
        }
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));

        if drawn_cascades.is_empty() {
            // The timestamps are always read back, so they must be written.
            encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("no shadows"),
                timestamp_writes: timer.and_then(|timer| timer.compute(true, true)),
            });
            return;
        }
        let camera = GridPosition::new(camera_position);
        let mut volumes = Vec::new();
        let mut views = Vec::new();
        for index in drawn_cascades {
            let Some(cascade) = &self.cascades[index] else {
                continue;
            };
            let projection = CascadeProjection {
                view_projection: cascade.view_projection(camera_position),
                camera_cell: camera.cell,
                cell_padding: 0,
                camera_offset: camera.offset,
                offset_padding: 0.0,
            };
            queue.write_buffer(
                &self.projection_buffer,
                PROJECTION_STRIDE * index as u64,
                bytemuck::bytes_of(&projection),
            );
            let volume = Frustum::orthographic(
                cascade.axes,
                (cascade.center - camera_position).as_vec3(),
                Vec3::splat(cascade.half_size),
            );
            let texel_size = cascade.half_size * 2.0 / self.map_size as f32;
            views.push(CullView::cascade(index, &volume, &camera, texel_size));
            volumes.push((index, volume));
        }
        scene_drawer.cull_shadow_maps(
            queue,
            encoder,
            culling_pipelines,
            &views,
            timer.and_then(|timer| timer.compute(true, false)),
        );
        let last = volumes.len().saturating_sub(1);
        for (order, ((index, volume), culled_view)) in volumes.iter().zip(&views).enumerate() {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow cascade"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.layer_views[*index],
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: timer.and_then(|timer| timer.render(false, order == last)),
                ..Default::default()
            });
            render_pass.set_pipeline(&pipelines.depth);
            let projection_offset = PROJECTION_STRIDE as u32 * *index as u32;
            render_pass.set_bind_group(0, &self.projection_bind_group, &[projection_offset]);
            scene_drawer.draw_depth_only(&mut render_pass, culled_view.index());
            terrain.draw_depth_only(&mut render_pass, terrain_pipelines, volume);
            vegetation.draw_depth_only(&mut render_pass, vegetation_pipelines, *index, volume);
            people.draw_depth_only(&mut render_pass, people_pipelines, *index, volume);
        }
    }

    /// Writes an image in `CONTACT_SHADOW_FORMAT`, white when off.
    #[expect(
        clippy::too_many_arguments,
        reason = "each one comes from a different place"
    )]
    pub fn encode_contact(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        pipelines: &ShadowPipelines,
        frame_bind_group: &wgpu::BindGroup,
        depth_view: &wgpu::TextureView,
        output: &wgpu::TextureView,
        is_enabled: bool,
        timer: Option<PassTimer<'_>>,
    ) {
        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("contact shadows"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: output,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                    store: wgpu::StoreOp::Store,
                },
            })],
            timestamp_writes: timer.and_then(|timer| timer.render(true, true)),
            ..Default::default()
        });
        if !is_enabled {
            return;
        }
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("contact shadows"),
            layout: &self.contact_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(depth_view),
            }],
        });
        render_pass.set_pipeline(&pipelines.contact);
        render_pass.set_bind_group(0, frame_bind_group, &[]);
        render_pass.set_bind_group(1, &bind_group, &[]);
        render_pass.draw(0..3, 0..1);
    }
}

/// Draws in the cascades, whose projection is in group 0.
pub fn create_depth_pipeline(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    entry_point: &str,
    vertex_buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(entry_point),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: vertex_buffers,
        },
        // Nothing is culled: a thin or open object must block the light from both sides.
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: SHADOW_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Greater),
            stencil: wgpu::StencilState::default(),
            // The receiving shader corrects the depth itself, from the slope of the surface.
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: None,
        multiview_mask: None,
        cache: None,
    })
}

fn fragment_entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        // The fog reads the shadows in a compute shader.
        visibility: wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE,
        ty,
        count: None,
    }
}

fn depth_texture_type(view_dimension: wgpu::TextureViewDimension) -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Depth,
        view_dimension,
        multisampled: false,
    }
}

fn is_drawn_now(index: usize, frame_index: u32, drawn: Option<&Cascade>, wanted: &Cascade) -> bool {
    let Some(drawn) = drawn else {
        return true;
    };
    let largest_delay = f64::from(wanted.half_size) * LARGEST_CASCADE_DELAY;
    index < CASCADES_IN_EVERY_IMAGE
        || frame_index as usize % (MOST_CASCADES - CASCADES_IN_EVERY_IMAGE)
            == index - CASCADES_IN_EVERY_IMAGE
        || drawn.center.distance(wanted.center) > largest_delay
}

impl Cascade {
    /// Encloses a slice of the view in a sphere: its size does not change when the camera turns.
    fn new(index: usize, view: &ShadowView<'_>, direction_to_sun: Vec3, map_size: u32) -> Self {
        let half_height = (view.camera.vertical_field_of_view * 0.5).tan();
        let corner_slope_squared =
            half_height * half_height * (1.0 + view.aspect_ratio * view.aspect_ratio);
        let distances = if view.is_in_cab {
            CAB_CASCADE_DISTANCES
        } else {
            CASCADE_DISTANCES
        };
        let end = distances[index];
        let start = match index {
            0 => 0.0,
            _ => distances[index - 1] * CASCADE_OVERLAP,
        };
        let center_distance = ((start + end) * 0.5 * (1.0 + corner_slope_squared)).min(end);
        let half_size = ((end - center_distance).powi(2) + end * end * corner_slope_squared).sqrt();

        let right = direction_to_sun.any_orthonormal_vector();
        let axes = Mat3::from_cols(right, direction_to_sun.cross(right), direction_to_sun);
        let center = view.camera.position + (view.camera.forward() * center_distance).as_dvec3();
        Self {
            center: snap_to_texels(center, &axes, half_size, map_size),
            axes,
            half_size,
        }
    }

    fn depth_metres(&self) -> f32 {
        self.half_size * 2.0 + DEPTH_MARGIN
    }

    /// From positions relative to the camera to clip coordinates.
    fn view_projection(&self, camera_position: DVec3) -> Mat4 {
        // In double precision: a camera hundreds of kilometres from the origin moves by millimetres.
        let camera_offset = camera_position - self.center;
        let row = |axis: Vec3, scale: f32, shift: f32| {
            let offset = axis.as_dvec3().dot(camera_offset) as f32;
            (axis * scale).extend(offset * scale + shift)
        };
        let depth_scale = 1.0 / self.depth_metres();
        Mat4::from_cols(
            row(self.axes.x_axis, 1.0 / self.half_size, 0.0),
            row(self.axes.y_axis, 1.0 / self.half_size, 0.0),
            row(self.axes.z_axis, depth_scale, self.half_size * depth_scale),
            Vec4::W,
        )
        .transpose()
    }

    fn uniforms(&self, camera_position: DVec3) -> CascadeUniforms {
        let clip_to_texture = Mat4::from_translation(Vec2::splat(0.5).extend(0.0))
            * Mat4::from_scale(Vec3::new(0.5, -0.5, 1.0));
        CascadeUniforms {
            to_shadow: clip_to_texture * self.view_projection(camera_position),
            right: self.axes.x_axis,
            size_metres: self.half_size * 2.0,
            up: self.axes.y_axis,
            depth_metres: self.depth_metres(),
            direction_to_sun: self.axes.z_axis,
            padding: 0.0,
        }
    }
}

/// Moves a point by less than a texel, sideways, to a grid that starts at the origin of the world.
fn snap_to_texels(point: DVec3, axes: &Mat3, half_size: f32, map_size: u32) -> DVec3 {
    let texel_size = f64::from(half_size) * 2.0 / f64::from(map_size);
    [axes.x_axis, axes.y_axis]
        .into_iter()
        .map(Vec3::as_dvec3)
        .fold(point, |snapped, axis| {
            snapped - axis * axis.dot(point).rem_euclid(texel_size)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadows_do_not_slide_when_the_camera_moves_far_from_the_origin() {
        let direction_to_sun = Vec3::new(0.5, 0.3, 0.4).normalize();
        let mut camera = Camera {
            position: DVec3::new(748_000.0, 3.0, -6_260_000.0),
            yaw: 0.4,
            pitch: -0.1,
            vertical_field_of_view: 1.0,
        };
        let fixed_point = camera.position + DVec3::new(2.0, -3.0, -4.0);
        const MAP_SIZE: u32 = 1024;
        for index in 0..MOST_CASCADES {
            let position_in_texel = |camera: &Camera| {
                let view = ShadowView {
                    camera,
                    direction_to_sun,
                    aspect_ratio: 16.0 / 9.0,
                    frame_index: 0,
                    is_complete: false,
                    is_enabled: true,
                    is_in_cab: false,
                };
                let cascade = Cascade::new(index, &view, direction_to_sun, MAP_SIZE);
                let camera_relative_point = (fixed_point - camera.position).as_vec3();
                let position = cascade
                    .uniforms(camera.position)
                    .to_shadow
                    .transform_point3(camera_relative_point);
                assert!(position.min_element() > 0.0 && position.max_element() < 1.0);
                position.truncate() * MAP_SIZE as f32
            };
            let before = position_in_texel(&camera);
            camera.position += DVec3::new(0.137, 0.011, -0.733);
            camera.yaw += 0.07;
            let movement = position_in_texel(&camera) - before;
            let slide = (movement - movement.round()).abs().max_element();
            assert!(slide < 0.02, "cascade {index}: {slide} texel");
        }
    }
}
