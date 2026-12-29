//! Soft halo around bright lights, as in a real lens. Every pixel gives a small share of its light to
//! its surroundings, without a threshold, so the total light does not change.
//!
//! Shader module: bloom.wgsl alone.

use super::passes::COLOR_FORMAT;
use super::timings::PassTimer;

const LARGEST_LEVEL_COUNT: u32 = 6;
/// Share of each level that comes from the smaller ones: how wide the halo spreads.
const SPREAD: f64 = 0.7;

/// To be created again when the shader changes.
pub struct BloomPipelines {
    first_halving: wgpu::RenderPipeline,
    halving: wgpu::RenderPipeline,
    enlarging: wgpu::RenderPipeline,
}

/// One texture whose levels go from half the size of the image to the smallest.
struct Levels {
    image_size: wgpu::Extent3d,
    views: Vec<wgpu::TextureView>,
}

pub struct Bloom {
    sampler: wgpu::Sampler,
    bind_group_layout: wgpu::BindGroupLayout,
    levels: Option<Levels>,
}

struct Step<'a> {
    pipeline: &'a wgpu::RenderPipeline,
    source: &'a wgpu::TextureView,
    output: &'a wgpu::TextureView,
    /// Share of the result in the output. The rest stays as it was.
    share: f64,
}

impl Bloom {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("bloom"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            bind_group_layout: device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("bloom"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                ],
            }),
            levels: None,
        }
    }

    /// `module` holds bloom.wgsl.
    pub fn create_pipelines(
        &self,
        device: &wgpu::Device,
        module: &wgpu::ShaderModule,
    ) -> BloomPipelines {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("bloom"),
            bind_group_layouts: &[Some(&self.bind_group_layout)],
            immediate_size: 0,
        });
        let create_pipeline = |fragment_entry_point: &str, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fragment_entry_point),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("vertex_bloom"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(fragment_entry_point),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COLOR_FORMAT,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let mix_by_constant = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Constant,
            dst_factor: wgpu::BlendFactor::OneMinusConstant,
            operation: wgpu::BlendOperation::Add,
        };
        BloomPipelines {
            first_halving: create_pipeline("fragment_first_halving", None),
            halving: create_pipeline("fragment_halving", None),
            enlarging: create_pipeline(
                "fragment_enlarging",
                Some(wgpu::BlendState {
                    color: mix_by_constant,
                    alpha: mix_by_constant,
                }),
            ),
        }
    }

    /// Adds the halo to the image in place. `intensity` is the share of the light that goes to it.
    /// The halo is that of `steady_light`, as large as the image, or of the image without it.
    #[allow(clippy::too_many_arguments)]
    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        pipelines: &BloomPipelines,
        steady_light: Option<&wgpu::TextureView>,
        color_view: &wgpu::TextureView,
        intensity: f64,
        timer: Option<PassTimer<'_>>,
    ) {
        let image_size = color_view.texture().size();
        let levels = match self.levels.take() {
            Some(levels) if levels.image_size == image_size => levels,
            _ => Levels::new(device, image_size),
        };
        let views = &levels.views;

        let mut steps = vec![Step {
            pipeline: &pipelines.first_halving,
            source: steady_light.unwrap_or(color_view),
            output: &views[0],
            share: 1.0,
        }];
        steps.extend(views.windows(2).map(|pair| Step {
            pipeline: &pipelines.halving,
            source: &pair[0],
            output: &pair[1],
            share: 1.0,
        }));
        steps.extend(views.windows(2).rev().map(|pair| Step {
            pipeline: &pipelines.enlarging,
            source: &pair[1],
            output: &pair[0],
            share: SPREAD,
        }));
        steps.push(Step {
            pipeline: &pipelines.enlarging,
            source: &views[0],
            output: color_view,
            share: intensity,
        });

        let last = steps.len() - 1;
        for (index, step) in steps.iter().enumerate() {
            let timestamp_writes = timer.and_then(|timer| timer.render(index == 0, index == last));
            self.encode_step(device, encoder, step, timestamp_writes);
        }
        self.levels = Some(levels);
    }

    fn encode_step(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        step: &Step<'_>,
        timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) {
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bloom"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(step.source),
                },
            ],
        });
        let load = if step.share < 1.0 {
            wgpu::LoadOp::Load
        } else {
            wgpu::LoadOp::Clear(wgpu::Color::BLACK)
        };
        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("bloom"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: step.output,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            timestamp_writes,
            ..Default::default()
        });
        render_pass.set_pipeline(step.pipeline);
        render_pass.set_bind_group(0, &bind_group, &[]);
        render_pass.set_blend_constant(wgpu::Color {
            r: step.share,
            g: step.share,
            b: step.share,
            a: step.share,
        });
        render_pass.draw(0..3, 0..1);
    }
}

impl Levels {
    fn new(device: &wgpu::Device, image_size: wgpu::Extent3d) -> Self {
        let width = (image_size.width / 2).max(1);
        let height = (image_size.height / 2).max(1);
        let level_count = width.min(height).ilog2().clamp(1, LARGEST_LEVEL_COUNT);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("bloom"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: level_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COLOR_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        Self {
            image_size,
            views: (0..level_count)
                .map(|level| {
                    texture.create_view(&wgpu::TextureViewDescriptor {
                        label: Some("bloom level"),
                        base_mip_level: level,
                        mip_level_count: Some(1),
                        ..Default::default()
                    })
                })
                .collect(),
        }
    }
}
