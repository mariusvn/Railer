//! All GPU access. Positions reach the shaders relative to the camera, never absolute.

mod fullscreen_pass;
mod interface_painter;
mod model;
mod passes;
mod pipelines;
mod profile;
mod scene_drawer;
mod shaders;
mod static_mesh;
mod texture_pool;
mod timings;
mod watched_file;

use std::path::Path;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use anyhow::{Context, bail, ensure};
use winit::window::Window;

use crate::scene::Scene;
use fullscreen_pass::FullscreenPass;
pub use interface_painter::InterfaceFrame;
use interface_painter::InterfacePainter;
pub use model::{ModelSummary, Vertex};
use passes::{FrameImages, PASS_COUNT};
pub use passes::{GPU_BUDGET_MILLISECONDS, PASSES, Pass, PassDescription, WhenOff};
use pipelines::{BindGroupLayouts, Pipelines};
use profile::DEFAULT_PROFILE;
pub use profile::{ActiveProfile, PROFILE_VALUES, list_profiles};
use scene_drawer::{SCENE_UNIFORMS_SIZE, SceneDrawer, SceneView};
use shaders::ShaderSources;
pub use static_mesh::{StaticMesh, StaticMeshPart};
use texture_pool::TexturePool;
use timings::PassTimings;

const RELOAD_CHECK_INTERVAL: Duration = Duration::from_millis(500);

/// sRGB pixels, 4 bytes each, without padding, from the top left corner.
pub struct Screenshot {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// A pass as shown by the control API and the debug panel.
pub struct PassStatus {
    pub description: &'static PassDescription,
    pub is_on: bool,
    /// Smoothed. Missing when the pass did not run or cannot be measured.
    pub gpu_milliseconds: Option<f64>,
}

pub struct Renderer {
    pub profile: ActiveProfile,
    pub is_ground_grid_shown: bool,
    are_passes_on: [bool; PASS_COUNT],
    surface: wgpu::Surface<'static>,
    /// Holds the window size, zero when minimised.
    surface_configuration: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    adapter_name: String,
    shader_sources: ShaderSources,
    shader_error: Option<String>,
    last_reload_check: Instant,
    layouts: BindGroupLayouts,
    pipelines: Pipelines,
    texture_pool: TexturePool,
    timings: Option<PassTimings>,
    scene_drawer: SceneDrawer,
    interface_painter: InterfacePainter,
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
            required_features: adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
            required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .context("cannot open the graphics device")?;

        let mut surface_configuration = surface
            .get_default_config(&adapter, window_size.width, window_size.height)
            .context("the graphics card cannot draw to the window")?;
        // The tone mapping pass encodes sRGB itself: dithering has to come after the encoding.
        surface_configuration.format = surface
            .get_capabilities(&adapter)
            .formats
            .into_iter()
            .find(|format| {
                matches!(
                    format,
                    wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
                )
            })
            .context("the window has no 8-bit format")?;
        surface_configuration.present_mode = wgpu::PresentMode::AutoVsync;

        let shader_sources = ShaderSources::embedded();
        let layouts = BindGroupLayouts::new(&device, SCENE_UNIFORMS_SIZE);
        let pipelines = Pipelines::compile(
            &device,
            &layouts,
            surface_configuration.format,
            &shader_sources,
        )
        .context("cannot compile the shaders")?;
        let timings = PassTimings::new(&device, &queue);
        if timings.is_none() {
            log::warn!("this graphics card cannot measure the time of each pass");
        }

        let mut renderer = Self {
            profile: ActiveProfile::load(DEFAULT_PROFILE)?,
            is_ground_grid_shown: false,
            are_passes_on: [true; PASS_COUNT],
            scene_drawer: SceneDrawer::new(&device, &layouts.scene),
            interface_painter: InterfacePainter::new(&device, surface_configuration.format),
            surface,
            surface_configuration,
            device,
            queue,
            adapter_name: adapter_info.name,
            shader_sources,
            shader_error: None,
            last_reload_check: Instant::now(),
            layouts,
            pipelines,
            texture_pool: TexturePool::default(),
            timings,
        };
        renderer.resize(window_size.width, window_size.height);
        Ok(renderer)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.surface_configuration.width = width;
        self.surface_configuration.height = height;
        self.texture_pool.free_other_sizes(width, height);
        if width > 0 && height > 0 {
            self.configure_surface();
        }
    }

    fn configure_surface(&self) {
        self.surface
            .configure(&self.device, &self.surface_configuration);
    }

    /// Replaces the model already loaded under this identifier, if any.
    pub fn load_model(&mut self, identifier: &str, path: &Path) -> anyhow::Result<()> {
        self.scene_drawer.load_model(&self.device, identifier, path)
    }

    /// Sorted by identifier.
    pub fn models(&self) -> impl Iterator<Item = &ModelSummary> {
        self.scene_drawer.models()
    }

    pub fn add_static_mesh(&mut self, mesh: StaticMesh) {
        self.scene_drawer.add_static_mesh(&self.device, mesh);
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

    /// In the order they run.
    pub fn passes(&self) -> impl Iterator<Item = PassStatus> {
        PASSES.iter().map(|description| PassStatus {
            description,
            is_on: self.are_passes_on[description.pass as usize],
            gpu_milliseconds: self
                .timings
                .as_ref()
                .and_then(|timings| timings.milliseconds(description.pass)),
        })
    }

    pub fn can_measure_passes(&self) -> bool {
        self.timings.is_some()
    }

    /// Has no effect on a pass that cannot be switched off.
    pub fn switch_pass(&mut self, description: &PassDescription, is_on: bool) {
        if description.when_off != WhenOff::Unavailable {
            self.are_passes_on[description.pass as usize] = is_on;
        }
    }

    /// Files that could not be reloaded. Their previous version is still in use.
    pub fn reload_errors(&self) -> impl Iterator<Item = &str> {
        [self.shader_error.as_deref(), self.profile.error.as_deref()]
            .into_iter()
            .flatten()
    }

    /// Reads the shaders and the profile again when they changed, in development builds.
    pub fn reload_changed_files(&mut self) {
        if !cfg!(debug_assertions) || self.last_reload_check.elapsed() < RELOAD_CHECK_INTERVAL {
            return;
        }
        self.last_reload_check = Instant::now();
        self.profile.reload_if_changed();
        if !self.shader_sources.reload() {
            return;
        }
        match Pipelines::compile(
            &self.device,
            &self.layouts,
            self.surface_configuration.format,
            &self.shader_sources,
        ) {
            Ok(pipelines) => {
                log::info!("reloaded the shaders");
                self.pipelines = pipelines;
                self.shader_error = None;
            }
            Err(error) => {
                log::error!("previous shaders kept: {error}");
                self.shader_error = Some(error.to_string());
            }
        }
    }

    /// Returns false when nothing was shown, for example in a minimised window.
    pub fn render_to_window(
        &mut self,
        scene: &Scene,
        mut interface: InterfaceFrame,
    ) -> anyhow::Result<bool> {
        self.interface_painter
            .update_textures(&self.device, &self.queue, &mut interface.textures);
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
        let encoder = self.encode_frame(scene, color_view, Some(&interface), true);
        self.queue.submit([encoder.finish()]);
        if let Some(timings) = &mut self.timings {
            timings.request_results();
        }
        self.queue.present(surface_texture);
        if is_suboptimal {
            self.configure_surface();
        }
        Ok(true)
    }

    /// Independent of the window, which can be minimised. Goes through the same passes.
    pub fn take_screenshot(
        &mut self,
        scene: &Scene,
        width: u32,
        height: u32,
        mut interface: Option<InterfaceFrame>,
    ) -> anyhow::Result<Screenshot> {
        if let Some(interface) = &mut interface {
            self.interface_painter.update_textures(
                &self.device,
                &self.queue,
                &mut interface.textures,
            );
        }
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
        let read_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("screenshot"),
            size: buffer_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = self.encode_frame(scene, color_view, interface.as_ref(), false);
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
        let (window_width, window_height) = self.window_size();
        self.texture_pool
            .free_other_sizes(window_width, window_height);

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
        if format == wgpu::TextureFormat::Bgra8Unorm {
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

    fn encode_frame(
        &mut self,
        scene: &Scene,
        display: wgpu::TextureView,
        interface: Option<&InterfaceFrame>,
        is_measured: bool,
    ) -> wgpu::CommandEncoder {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        let mut images = FrameImages::new(display);
        let interface = interface.filter(|frame| !frame.primitives.is_empty());
        let mut timings = self.timings.as_mut().filter(|_| is_measured);
        if let Some(timings) = &mut timings {
            timings.begin_frame();
        }

        for description in &PASSES {
            let is_on = self.are_passes_on[description.pass as usize];
            if (!is_on && description.when_off == WhenOff::Skipped)
                || (description.pass == Pass::Interface && interface.is_none())
            {
                continue;
            }
            let outputs: Vec<wgpu::TextureView> = description
                .outputs
                .iter()
                .map(|image| images.begin_write(*image, &self.device, &mut self.texture_pool))
                .collect();
            let timestamp_writes = timings
                .as_deref_mut()
                .and_then(|timings| timings.measure(description.pass));

            match description.pass {
                Pass::Scene => self.scene_drawer.encode(
                    &self.device,
                    &self.queue,
                    &mut encoder,
                    &self.pipelines,
                    SceneView {
                        scene,
                        profile: &self.profile.values,
                        is_ground_grid_shown: self.is_ground_grid_shown,
                        width: images.width,
                        height: images.height,
                        color_view: &outputs[0],
                        depth_view: &outputs[1],
                        timestamp_writes,
                    },
                ),
                Pass::SafetyNet | Pass::ToneMapping => {
                    let pipeline = match description.pass {
                        Pass::SafetyNet => &self.pipelines.safety_net,
                        _ if is_on => &self.pipelines.agx_tone_mapping,
                        _ => &self.pipelines.clamp_tone_mapping,
                    };
                    let pass = FullscreenPass {
                        label: description.name,
                        pipeline,
                        input: images.read(description.inputs[0]),
                        output: &outputs[0],
                        timestamp_writes,
                    };
                    pass.encode(&self.device, &mut encoder, &self.layouts.input_image);
                }
                Pass::Interface => {
                    if let Some(frame) = interface {
                        self.interface_painter.encode(
                            &self.device,
                            &self.queue,
                            &mut encoder,
                            frame,
                            &outputs[0],
                            timestamp_writes,
                        );
                    }
                }
            }

            for (image, view) in description.outputs.iter().zip(outputs) {
                images.finish_write(*image, view, &mut self.texture_pool);
            }
        }

        images.release_all(&mut self.texture_pool);
        if let Some(timings) = timings {
            timings.finish_encoding(&mut encoder);
        }
        encoder
    }
}
