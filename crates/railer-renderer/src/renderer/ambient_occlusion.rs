//! Ambient occlusion: how much of the sky each pixel sees, computed at half resolution, then
//! smoothed at full resolution. See shaders/ambient_occlusion.wgsl.

use super::fullscreen_pass::{FullscreenPass, create_bind_group};
use super::pipelines::{BindGroupLayouts, HORIZON_FORMAT, Pipelines};
use super::texture_pool::{TextureKey, TexturePool};
use super::timings::PassTimer;

pub struct AmbientOcclusionPass<'a> {
    pub layouts: &'a BindGroupLayouts,
    pub pipelines: &'a Pipelines,
    pub frame_bind_group: &'a wgpu::BindGroup,
    pub depth: &'a wgpu::TextureView,
    pub normal: &'a wgpu::TextureView,
    pub output: &'a wgpu::TextureView,
    pub timer: Option<PassTimer<'a>>,
}

impl AmbientOcclusionPass<'_> {
    pub fn encode(
        self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        texture_pool: &mut TexturePool,
    ) {
        let image_size = self.output.texture().size();
        let half_size_key = TextureKey {
            width: image_size.width.div_ceil(2),
            height: image_size.height.div_ceil(2),
            format: HORIZON_FORMAT,
        };
        let horizons = texture_pool.acquire(device, half_size_key);
        let bind_inputs = |image| {
            create_bind_group(
                device,
                "ambient occlusion",
                &self.layouts.ambient_occlusion,
                &[
                    wgpu::BindingResource::TextureView(self.depth),
                    wgpu::BindingResource::TextureView(image),
                ],
            )
        };
        FullscreenPass {
            label: "horizons",
            pipeline: &self.pipelines.horizons,
            bind_groups: &[self.frame_bind_group, &bind_inputs(self.normal)],
            outputs: &[&horizons],
            timestamp_writes: self.timer.and_then(|timer| timer.render(true, false)),
        }
        .encode(encoder);
        FullscreenPass {
            label: "ambient occlusion filter",
            pipeline: &self.pipelines.ambient_occlusion_filter,
            bind_groups: &[self.frame_bind_group, &bind_inputs(&horizons)],
            outputs: &[self.output],
            timestamp_writes: self.timer.and_then(|timer| timer.render(false, true)),
        }
        .encode(encoder);
        texture_pool.release(&horizons);
    }
}
