//! Colour mood of the profile, deliberately light. See shaders/color_grading.wgsl.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use super::fullscreen_pass::{FullscreenPass, create_bind_group};
use super::timings::PassTimer;

/// Stops between red and blue at full warmth.
const WARMTH_STOPS: f32 = 1.0;
const LUMINANCE_WEIGHTS: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);

#[derive(Clone, Copy, PartialEq)]
pub struct ColorGrade {
    /// From -1, bluish, to 1, reddish.
    pub warmth: f32,
    /// 1 changes nothing, like the next one.
    pub contrast: f32,
    pub saturation: f32,
}

impl ColorGrade {
    pub const NEUTRAL: Self = Self {
        warmth: 0.0,
        contrast: 1.0,
        saturation: 1.0,
    };

    /// A white surface changes colour, but not luminance.
    fn balance(self) -> Vec3 {
        let half_stops = self.warmth * WARMTH_STOPS * 0.5;
        let gains = Vec3::new(half_stops.exp2(), 1.0, (-half_stops).exp2());
        gains / gains.dot(LUMINANCE_WEIGHTS)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ColorGradingUniforms {
    balance: Vec3,
    contrast: f32,
    saturation: f32,
    padding: Vec3,
}

pub struct ColorGrading {
    uniform_buffer: wgpu::Buffer,
}

impl ColorGrading {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            uniform_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("color grading"),
                size: size_of::<ColorGradingUniforms>() as wgpu::BufferAddress,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "each one comes from a different place"
    )]
    pub fn encode(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        layout: &wgpu::BindGroupLayout,
        pipeline: &wgpu::RenderPipeline,
        color: &wgpu::TextureView,
        grade: ColorGrade,
        output: &wgpu::TextureView,
        timer: Option<PassTimer<'_>>,
    ) {
        let uniforms = ColorGradingUniforms {
            balance: grade.balance(),
            contrast: grade.contrast,
            saturation: grade.saturation,
            padding: Vec3::ZERO,
        };
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
        let bind_group = create_bind_group(
            device,
            "color grading",
            layout,
            &[
                wgpu::BindingResource::TextureView(color),
                self.uniform_buffer.as_entire_binding(),
            ],
        );
        FullscreenPass {
            label: "color grading",
            pipeline,
            bind_groups: &[&bind_group],
            outputs: &[output],
            timestamp_writes: timer.and_then(|timer| timer.render(true, true)),
        }
        .encode(encoder);
    }
}
