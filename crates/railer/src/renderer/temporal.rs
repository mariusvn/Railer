//! Temporal anti-aliasing, which can also enlarge the image, and the average of the images of a
//! screenshot.

use bytemuck::{Pod, Zeroable};

use super::fullscreen_pass::{FullscreenPass, create_bind_group};
use super::pipelines::{BindGroupLayouts, Pipelines};
use super::texture_pool::TexturePool;
use super::timings::PassTimer;

/// Share of each new image shown in the window. About the last twenty images count. Greater when the
/// image is enlarged: each pixel shown then has a sample near it in fewer images.
const WINDOW_WEIGHT: f32 = 0.1;

/// Must match shaders/temporal.wgsl. The uniform buffer sizes are multiples of 16 bytes.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct TemporalUniforms {
    current_weight: f32,
    history_scale: f32,
    output_size: [f32; 2],
}

/// What the previous images leave to the next one. Its textures belong to the pool.
pub struct TemporalHistory {
    /// As large as the image shown.
    pub color: wgpu::TextureView,
    /// Of the same size: the average light, which bloom spreads.
    pub light: wgpu::TextureView,
    /// As large as the image drawn.
    pub depth: wgpu::TextureView,
    /// Already applied to the colour.
    pub exposure: f32,
}

impl TemporalHistory {
    pub fn release(self, texture_pool: &mut TexturePool) {
        texture_pool.release(&self.color);
        texture_pool.release(&self.light);
        texture_pool.release(&self.depth);
    }
}

pub struct TemporalAntiAliasing {
    uniform_buffer: wgpu::Buffer,
    sampler: wgpu::Sampler,
}

pub struct TemporalPass<'a> {
    pub layouts: &'a BindGroupLayouts,
    pub pipelines: &'a Pipelines,
    pub frame_bind_group: &'a wgpu::BindGroup,
    pub color: &'a wgpu::TextureView,
    pub depth: &'a wgpu::TextureView,
    pub motion: &'a wgpu::TextureView,
    /// Without it, the new image is kept as it is.
    pub history: Option<&'a TemporalHistory>,
    /// For a screenshot, the number of images already averaged in the history.
    pub accumulated_images: Option<u32>,
    pub exposure: f32,
    pub output: &'a wgpu::TextureView,
    /// Receives the same image as the output.
    pub new_history: &'a wgpu::TextureView,
    pub new_light: &'a wgpu::TextureView,
    pub timer: Option<PassTimer<'a>>,
}

impl TemporalAntiAliasing {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            uniform_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("temporal anti-aliasing"),
                size: size_of::<TemporalUniforms>() as wgpu::BufferAddress,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("history"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
        }
    }

    pub fn encode(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        pass: TemporalPass<'_>,
    ) {
        let output_size = pass.output.texture().size();
        let resolution_share = pass.depth.texture().height() as f32 / output_size.height as f32;
        let (pipeline, weight) = match pass.accumulated_images {
            Some(image_count) => (&pass.pipelines.accumulation, 1.0 / (image_count + 1) as f32),
            None => (&pass.pipelines.temporal, WINDOW_WEIGHT / resolution_share),
        };
        let uniforms = TemporalUniforms {
            current_weight: if pass.history.is_some() { weight } else { 1.0 },
            history_scale: pass
                .history
                .map_or(1.0, |history| pass.exposure / history.exposure),
            output_size: [output_size.width as f32, output_size.height as f32],
        };
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));

        // Without a history, something must still be bound: the shader does not use it.
        let (history_color, history_light, history_depth) = match pass.history {
            Some(history) => (&history.color, &history.light, &history.depth),
            None => (pass.color, pass.color, pass.depth),
        };
        let bind_group = create_bind_group(
            device,
            "temporal anti-aliasing",
            &pass.layouts.temporal,
            &[
                wgpu::BindingResource::TextureView(pass.color),
                wgpu::BindingResource::TextureView(pass.depth),
                wgpu::BindingResource::TextureView(pass.motion),
                wgpu::BindingResource::TextureView(history_color),
                wgpu::BindingResource::TextureView(history_depth),
                wgpu::BindingResource::Sampler(&self.sampler),
                self.uniform_buffer.as_entire_binding(),
                wgpu::BindingResource::TextureView(history_light),
            ],
        );
        FullscreenPass {
            label: "temporal anti-aliasing",
            pipeline,
            bind_groups: &[pass.frame_bind_group, &bind_group],
            outputs: &[pass.output, pass.new_history, pass.new_light],
            timestamp_writes: pass.timer.and_then(|timer| timer.render(true, true)),
        }
        .encode(encoder);
    }
}
