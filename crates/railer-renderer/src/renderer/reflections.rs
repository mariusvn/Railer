//! Reflections of what is in the image, on smooth surfaces: water, polished rails, windows and
//! anything wet. A ray is followed in the depth image, for each pixel or at half
//! resolution, as the quality level says. Where it finds nothing,
//! the reflection of the sky that the lighting already gave stays.

use super::fullscreen_pass::{FullscreenPass, create_bind_group};
use super::passes::COLOR_FORMAT;
use super::pipelines::BindGroupLayouts;
use super::texture_pool::{TextureKey, TexturePool};
use super::timings::PassTimer;

pub struct ReflectionPipelines {
    pub trace: wgpu::RenderPipeline,
    pub apply: wgpu::RenderPipeline,
}

pub struct ReflectionPass<'a> {
    pub layouts: &'a BindGroupLayouts,
    pub pipelines: &'a ReflectionPipelines,
    pub frame_bind_group: &'a wgpu::BindGroup,
    pub atmosphere_bind_group: &'a wgpu::BindGroup,
    /// Read, then changed in place.
    pub color: &'a wgpu::TextureView,
    pub depth: &'a wgpu::TextureView,
    pub base_color: &'a wgpu::TextureView,
    pub normal: &'a wgpu::TextureView,
    pub material: &'a wgpu::TextureView,
    pub ambient_occlusion: &'a wgpu::TextureView,
    /// Of the quality level.
    pub pixel_size: u32,
    pub timer: Option<PassTimer<'a>>,
}

impl ReflectionPass<'_> {
    pub fn encode(
        self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        texture_pool: &mut TexturePool,
    ) {
        let image_size = self.color.texture().size();
        let reflections = texture_pool.acquire(
            device,
            TextureKey {
                width: image_size.width.div_ceil(self.pixel_size),
                height: image_size.height.div_ceil(self.pixel_size),
                format: COLOR_FORMAT,
            },
        );
        let bind = |layout, views: &[&wgpu::TextureView]| {
            let resources: Vec<_> = views
                .iter()
                .map(|view| wgpu::BindingResource::TextureView(view))
                .collect();
            create_bind_group(device, "reflections", layout, &resources)
        };
        FullscreenPass {
            label: "reflection rays",
            pipeline: &self.pipelines.trace,
            bind_groups: &[
                self.frame_bind_group,
                &bind(
                    &self.layouts.reflection_rays,
                    &[self.color, self.depth, self.normal, self.material],
                ),
            ],
            outputs: &[&reflections],
            timestamp_writes: self.timer.and_then(|timer| timer.render(true, false)),
        }
        .encode(encoder);
        FullscreenPass {
            label: "reflections",
            pipeline: &self.pipelines.apply,
            bind_groups: &[
                self.frame_bind_group,
                self.atmosphere_bind_group,
                &bind(
                    &self.layouts.lighting,
                    &[
                        self.base_color,
                        self.normal,
                        self.material,
                        self.depth,
                        self.ambient_occlusion,
                        &reflections,
                    ],
                ),
            ],
            outputs: &[self.color],
            timestamp_writes: self.timer.and_then(|timer| timer.render(false, true)),
        }
        .encode_over(encoder);
        texture_pool.release(&reflections);
    }
}
