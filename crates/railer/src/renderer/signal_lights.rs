//! The lit lenses of the signals, drawn over the image so that they are seen from as far as real ones.
//! See shaders/signal_lights.wgsl.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use super::fullscreen_pass::{create_bind_group, update_attachment};
use crate::scene::{Scene, SignalLight};

/// Drawn at the same time, the nearest ones first. Must match the shader.
const LARGEST_LIGHT_COUNT: usize = 64;
const VERTICES_PER_LIGHT: u32 = 6;
/// Sine of the angle behind its lens from which a wide light is still seen. Must match the shader.
const SEEN_BEHIND: f32 = 0.3;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SignalLightUniforms {
    /// Relative to the camera.
    position: Vec3,
    radius: f32,
    direction: Vec3,
    level: f32,
    color: Vec3,
    /// 0 for a narrow beam, 1 for a light seen from its sides too.
    wideness: f32,
}

pub struct SignalLights {
    uniform_buffer: wgpu::Buffer,
    count: u32,
}

pub struct SignalLightPass<'a> {
    pub label: &'a str,
    pub layout: &'a wgpu::BindGroupLayout,
    pub pipeline: &'a wgpu::RenderPipeline,
    pub frame_bind_group: &'a wgpu::BindGroup,
    pub atmosphere_bind_group: &'a wgpu::BindGroup,
    pub depth: &'a wgpu::TextureView,
    /// Drawn over.
    pub color: &'a wgpu::TextureView,
    pub timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'a>>,
}

impl SignalLights {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            uniform_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("signal lights"),
                size: size_of::<[SignalLightUniforms; LARGEST_LIGHT_COUNT]>()
                    as wgpu::BufferAddress,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            count: 0,
        }
    }

    /// Before each image. Returns whether one of them can be seen.
    pub fn prepare_frame(&mut self, queue: &wgpu::Queue, scene: &Scene) -> bool {
        let camera = &scene.camera;
        let forward = camera.forward();
        let from_camera = |light: &SignalLight| (light.position - camera.position).as_vec3();
        let mut lights: Vec<(f32, SignalLightUniforms)> = scene
            .signal_lights
            .iter()
            .map(|light| {
                let position = from_camera(light);
                let uniforms = SignalLightUniforms {
                    position,
                    radius: light.radius,
                    direction: light.direction,
                    level: light.level,
                    color: light.color,
                    wideness: f32::from(light.is_wide),
                };
                (position.length_squared(), uniforms)
            })
            .filter(|(_, light)| {
                let ahead = light.position.dot(light.direction) / light.position.length();
                light.position.dot(forward) > 0.0 && ahead < SEEN_BEHIND * light.wideness
            })
            .collect();
        lights.sort_by(|(first, _), (second, _)| first.total_cmp(second));
        lights.truncate(LARGEST_LIGHT_COUNT);
        self.count = lights.len() as u32;
        if lights.is_empty() {
            return false;
        }
        let uniforms: Vec<SignalLightUniforms> =
            lights.into_iter().map(|(_, uniforms)| uniforms).collect();
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::cast_slice(&uniforms));
        true
    }

    pub fn encode(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        pass: SignalLightPass<'_>,
    ) {
        let bind_group = create_bind_group(
            device,
            pass.label,
            pass.layout,
            &[
                self.uniform_buffer.as_entire_binding(),
                wgpu::BindingResource::TextureView(pass.depth),
            ],
        );
        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(pass.label),
            color_attachments: &[Some(update_attachment(pass.color))],
            timestamp_writes: pass.timestamp_writes,
            ..Default::default()
        });
        render_pass.set_pipeline(pass.pipeline);
        render_pass.set_bind_group(0, pass.frame_bind_group, &[]);
        render_pass.set_bind_group(1, pass.atmosphere_bind_group, &[]);
        render_pass.set_bind_group(2, &bind_group, &[]);
        render_pass.draw(0..VERTICES_PER_LIGHT, 0..self.count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniforms_have_the_layout_of_the_shader() {
        assert_eq!(std::mem::offset_of!(SignalLightUniforms, direction), 16);
        assert_eq!(std::mem::offset_of!(SignalLightUniforms, color), 32);
        assert_eq!(std::mem::offset_of!(SignalLightUniforms, wideness), 44);
        assert_eq!(size_of::<SignalLightUniforms>(), 48);
    }
}
