//! All GPU access. Positions reach the shaders relative to the camera, never absolute.

mod model;
mod pipelines;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, mpsc};

use anyhow::{Context, bail, ensure};
use bytemuck::{Pod, Zeroable};
use glam::camera::rh::proj::directx::perspective_infinite_reverse;
use glam::{DVec3, Mat4, Vec4};
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use winit::window::Window;

use crate::scene::Scene;
use model::DrawnNode;
pub use model::ModelSummary;
use pipelines::{DrawInstance, Pipelines};

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const NEAR_PLANE_DISTANCE: f32 = 0.05;
/// Linear colour as displayed: the tone curve does not apply to it.
const SKY_COLOR: Vec4 = Vec4::new(0.36, 0.55, 0.78, 1.0);

// The tile size and count must match scene.wgsl.
const GROUND_TILE_SIZE: f64 = 1000.0;
const GROUND_TILE_COUNT: usize = GROUND_TILES_PER_SIDE * GROUND_TILES_PER_SIDE;
const GROUND_TILES_PER_SIDE: usize = 5;

const INITIAL_DRAW_CAPACITY: u64 = 256;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameUniforms {
    view_projection: Mat4,
    direction_to_sun: Vec4,
    sky_color: Vec4,
    ground_tile_offsets: [Vec4; GROUND_TILE_COUNT],
}

struct Model {
    summary: ModelSummary,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    drawn_nodes: Vec<DrawnNode>,
}

/// sRGB pixels, 4 bytes each, without padding, from the top left corner.
pub struct Screenshot {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub struct Renderer {
    surface: wgpu::Surface<'static>,
    /// Holds the window size, zero when minimised.
    surface_configuration: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    adapter_name: String,
    pipelines: Pipelines,
    frame_uniform_buffer: wgpu::Buffer,
    frame_bind_group: wgpu::BindGroup,
    draw_instance_buffer: wgpu::Buffer,
    window_depth_view: wgpu::TextureView,
    models: BTreeMap<String, Model>,
}

impl Renderer {
    pub fn new(window: Arc<Window>) -> anyhow::Result<Self> {
        let window_size = window.inner_size();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let surface = instance
            .create_surface(window)
            .context("cannot create the window surface")?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .context("no graphics card supports Vulkan")?;
        let adapter_info = adapter.get_info();
        log::info!(
            "rendering on {} ({} {})",
            adapter_info.name,
            adapter_info.driver,
            adapter_info.driver_info
        );
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("Railer"),
            required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .context("cannot open the graphics device")?;

        let mut surface_configuration = surface
            .get_default_config(&adapter, window_size.width, window_size.height)
            .context("the graphics card cannot draw to the window")?;
        surface_configuration.format = surface
            .get_capabilities(&adapter)
            .formats
            .into_iter()
            .find(|format| {
                matches!(
                    format,
                    wgpu::TextureFormat::Bgra8UnormSrgb | wgpu::TextureFormat::Rgba8UnormSrgb
                )
            })
            .context("the window has no 8-bit sRGB format")?;
        surface_configuration.present_mode = wgpu::PresentMode::AutoVsync;

        let frame_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("frame"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });
        let frame_uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame uniforms"),
            size: size_of::<FrameUniforms>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame"),
            layout: &frame_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: frame_uniform_buffer.as_entire_binding(),
            }],
        });
        let pipelines = Pipelines::new(
            &device,
            &frame_bind_group_layout,
            surface_configuration.format,
        );
        let draw_instance_buffer = create_draw_instance_buffer(
            &device,
            INITIAL_DRAW_CAPACITY * size_of::<DrawInstance>() as wgpu::BufferAddress,
        );
        let window_depth_view = create_depth_view(&device, 1, 1);

        let mut renderer = Self {
            surface,
            surface_configuration,
            device,
            queue,
            adapter_name: adapter_info.name,
            pipelines,
            frame_uniform_buffer,
            frame_bind_group,
            draw_instance_buffer,
            window_depth_view,
            models: BTreeMap::new(),
        };
        renderer.resize(window_size.width, window_size.height);
        Ok(renderer)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.surface_configuration.width = width;
        self.surface_configuration.height = height;
        if width > 0 && height > 0 {
            self.configure_surface();
            self.window_depth_view = create_depth_view(&self.device, width, height);
        }
    }

    fn configure_surface(&self) {
        self.surface
            .configure(&self.device, &self.surface_configuration);
    }

    /// Replaces the model already loaded under this identifier, if any.
    pub fn load_model(&mut self, identifier: &str, path: &Path) -> anyhow::Result<()> {
        let model_data = model::read_model_file(identifier, path)?;
        let vertex_buffer = self.device.create_buffer_init(&BufferInitDescriptor {
            label: Some(identifier),
            contents: bytemuck::cast_slice(&model_data.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = self.device.create_buffer_init(&BufferInitDescriptor {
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

    pub fn window_size(&self) -> (u32, u32) {
        (
            self.surface_configuration.width,
            self.surface_configuration.height,
        )
    }

    pub fn adapter_name(&self) -> &str {
        &self.adapter_name
    }

    /// Returns false when nothing was shown, for example in a minimised window.
    pub fn render_to_window(&mut self, scene: &Scene) -> anyhow::Result<bool> {
        let (width, height) = self.window_size();
        if width == 0 || height == 0 {
            return Ok(false);
        }
        let (surface_texture, is_suboptimal) = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) => (texture, false),
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => (texture, true),
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.configure_surface();
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                bail!("the window surface was used incorrectly")
            }
        };
        let color_view = surface_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let depth_view = self.window_depth_view.clone();
        let encoder = self.encode_scene(scene, &color_view, &depth_view, width, height);
        self.queue.submit([encoder.finish()]);
        self.queue.present(surface_texture);
        if is_suboptimal {
            self.configure_surface();
        }
        Ok(true)
    }

    /// Independent of the window, which can be minimised.
    pub fn take_screenshot(
        &mut self,
        scene: &Scene,
        width: u32,
        height: u32,
    ) -> anyhow::Result<Screenshot> {
        let limits = self.device.limits();
        let valid_sizes = 1..=limits.max_texture_dimension_2d;
        ensure!(
            valid_sizes.contains(&width) && valid_sizes.contains(&height),
            "invalid screenshot size {width}x{height}: each side must be between 1 and {}",
            limits.max_texture_dimension_2d
        );
        let padded_bytes_per_row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer_size = u64::from(padded_bytes_per_row) * u64::from(height);
        ensure!(
            buffer_size <= limits.max_buffer_size,
            "invalid screenshot size {width}x{height}: too many pixels"
        );

        let format = self.surface_configuration.format;
        let extent = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let color_texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("screenshot"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let color_view = color_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let depth_view = create_depth_view(&self.device, width, height);
        let read_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("screenshot"),
            size: buffer_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = self.encode_scene(scene, &color_view, &depth_view, width, height);
        encoder.copy_texture_to_buffer(
            color_texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &read_buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bytes_per_row),
                    rows_per_image: None,
                },
            },
            extent,
        );
        self.queue.submit([encoder.finish()]);

        let (sender, receiver) = mpsc::channel();
        read_buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            // The receiver only disappears when waiting for the GPU failed, which is reported.
            let _ = sender.send(result);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .context("the graphics card did not finish the screenshot")?;
        receiver
            .recv()
            .context("the screenshot was never read back")?
            .context("cannot read the screenshot back")?;

        let mapped_bytes = read_buffer.get_mapped_range(..)?;
        let bytes_per_row = width as usize * 4;
        let mut rgba = Vec::with_capacity(bytes_per_row * height as usize);
        for padded_row in mapped_bytes.chunks_exact(padded_bytes_per_row as usize) {
            rgba.extend_from_slice(&padded_row[..bytes_per_row]);
        }
        if format == wgpu::TextureFormat::Bgra8UnormSrgb {
            for pixel in rgba.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
        }
        Ok(Screenshot {
            width,
            height,
            rgba,
        })
    }

    fn encode_scene(
        &mut self,
        scene: &Scene,
        color_view: &wgpu::TextureView,
        depth_view: &wgpu::TextureView,
        width: u32,
        height: u32,
    ) -> wgpu::CommandEncoder {
        let camera = &scene.camera;
        let projection = perspective_infinite_reverse(
            camera.vertical_field_of_view,
            width as f32 / height as f32,
            NEAR_PLANE_DISTANCE,
        );
        let world_to_view_rotation = Mat4::from_quat(camera.orientation().conjugate());
        let frame_uniforms = FrameUniforms {
            view_projection: projection * world_to_view_rotation,
            direction_to_sun: scene.direction_to_sun.extend(0.0),
            sky_color: SKY_COLOR,
            ground_tile_offsets: ground_tile_offsets(camera.position),
        };
        self.queue.write_buffer(
            &self.frame_uniform_buffer,
            0,
            bytemuck::bytes_of(&frame_uniforms),
        );

        let mut draw_instances = Vec::new();
        let mut draws = Vec::new();
        for instance in &scene.instances {
            let Some(model) = self.models.get(&instance.model) else {
                continue;
            };
            let camera_relative_position = (instance.position - camera.position).as_vec3();
            let instance_transform =
                Mat4::from_rotation_translation(instance.orientation, camera_relative_position);
            for node in &model.drawn_nodes {
                let transform = (instance_transform * node.transform).to_cols_array_2d();
                for primitive in &node.primitives {
                    draw_instances.push(DrawInstance {
                        transform,
                        base_color: primitive.base_color,
                        metallic: primitive.metallic,
                        roughness: primitive.roughness,
                    });
                    draws.push((model, primitive));
                }
            }
        }
        let draw_instance_bytes: &[u8] = bytemuck::cast_slice(&draw_instances);
        let required_size = draw_instance_bytes.len() as wgpu::BufferAddress;
        if required_size > self.draw_instance_buffer.size() {
            self.draw_instance_buffer =
                create_draw_instance_buffer(&self.device, required_size.next_power_of_two());
        }
        self.queue
            .write_buffer(&self.draw_instance_buffer, 0, draw_instance_bytes);

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("scene"),
            });
        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: f64::from(SKY_COLOR.x),
                            g: f64::from(SKY_COLOR.y),
                            b: f64::from(SKY_COLOR.z),
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            render_pass.set_bind_group(0, &self.frame_bind_group, &[]);
            render_pass.set_vertex_buffer(1, self.draw_instance_buffer.slice(..));
            for (draw_index, (model, primitive)) in (0..).zip(draws) {
                render_pass.set_pipeline(if primitive.double_sided {
                    &self.pipelines.double_sided_mesh
                } else {
                    &self.pipelines.single_sided_mesh
                });
                render_pass.set_vertex_buffer(0, model.vertex_buffer.slice(..));
                render_pass
                    .set_index_buffer(model.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                render_pass.draw_indexed(
                    primitive.index_range.clone(),
                    primitive.base_vertex,
                    draw_index..draw_index + 1,
                );
            }
            render_pass.set_pipeline(&self.pipelines.ground);
            render_pass.draw(0..6, 0..GROUND_TILE_COUNT as u32);
        }
        encoder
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
            0.0,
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

fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("depth"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}
