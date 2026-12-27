//! The windows of the driving cab, for the light that comes through them. See shaders/cab_space.wgsl and shaders/cab_light.wgsl.

use bytemuck::{Pod, Zeroable};
use glam::{DVec3, Vec2, Vec4};

use super::rain::{PaneUniforms, body_axes};
use crate::rain::WetCab;

/// Metres, in the axes of the body: a desk so low that it hides nothing.
const NO_DESK: Vec2 = Vec2::new(-100.0, 0.0);

/// Must match shaders/cab_space.wgsl and shaders/cab_light.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CabUniforms {
    body_axes: [Vec4; 3],
    windows: [PaneUniforms; 3],
    desk_edge: Vec2,
    is_shown: u32,
    padding: u32,
}

pub struct CabLight {
    pub uniform_buffer: wgpu::Buffer,
}

impl CabLight {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            uniform_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("cab light"),
                size: size_of::<CabUniforms>() as wgpu::BufferAddress,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        }
    }

    /// `cab` is missing in the views from outside.
    pub fn prepare_frame(&self, queue: &wgpu::Queue, cab: Option<&WetCab>, camera: DVec3) {
        let uniforms = cab.map_or_else(CabUniforms::zeroed, |cab| CabUniforms {
            body_axes: body_axes(cab, camera),
            windows: PaneUniforms::of_cab(cab, camera),
            desk_edge: cab
                .desk_edge
                .map_or(NO_DESK, |edge| Vec2::new(edge.y as f32, edge.z as f32)),
            is_shown: 1,
            padding: 0,
        });
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniforms_have_the_layout_of_the_shader() {
        assert_eq!(std::mem::offset_of!(CabUniforms, windows), 48);
        assert_eq!(std::mem::offset_of!(CabUniforms, desk_edge), 192);
        assert_eq!(size_of::<CabUniforms>(), 208);
    }
}
