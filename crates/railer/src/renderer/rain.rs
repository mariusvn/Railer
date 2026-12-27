//! The passes of the rain: water on the surfaces, falling drops, and drops on the windows of the cab.
//! None of them runs in dry weather. What changes with time is in rain.rs, at the root of the crate.

use bytemuck::{Pod, Zeroable};
use glam::{DVec2, DVec3, Vec2, Vec3, Vec4};
use railer_sim::train::WIPER_PLACE_COUNT;

use super::fullscreen_pass::{FullscreenPass, create_bind_group, update_attachment};
use super::passes::{FrameImage, FrameImages, Pass, PassDescription};
use super::pipelines::{RainLayouts, RainPipelines};
use crate::rain::{WetCab, rain_velocity};
use crate::scene::Scene;
use crate::weather::WeatherConditions;

/// Metres. Must match shaders/falling_rain.wgsl.
const RAIN_BOX: DVec3 = DVec3::new(30.0, 20.0, 30.0);
/// In the box, under the heaviest rain.
const MOST_DROPS: f32 = 16_384.0;
const VERTICES_PER_DROP: u32 = 6;
/// Without motion blur, a drop still leaves a streak.
const SHORTEST_SHUTTER_SECONDS: f64 = 1.0 / 250.0;
/// For the places where the wiper never went.
const LONGEST_SECONDS_SINCE_WIPED: f64 = 1e6;

/// Must match `WindowPane` in shaders/rain_common.wgsl and `CabWindow` in shaders/cab_light.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct PaneUniforms {
    corner: Vec3,
    width: f32,
    across: Vec3,
    height: f32,
    up: Vec3,
    padding: f32,
}

impl PaneUniforms {
    pub fn of_cab(cab: &WetCab, camera: DVec3) -> [Self; 3] {
        let body = &cab.body;
        cab.glass.panes.map(|pane| Self {
            corner: (body.position + body.orientation * pane.corner - camera).as_vec3(),
            width: pane.across.length() as f32,
            across: (body.orientation * pane.across.normalize()).as_vec3(),
            height: pane.up.length() as f32,
            up: (body.orientation * pane.up.normalize()).as_vec3(),
            padding: 0.0,
        })
    }
}

/// From positions relative to the camera to the axes of the leading body: X left, Y up, Z forward.
pub fn body_axes(cab: &WetCab, camera: DVec3) -> [Vec4; 3] {
    let body = &cab.body;
    [DVec3::X, DVec3::Y, DVec3::Z].map(|body_axis| {
        let axis = body.orientation * body_axis;
        axis.extend(axis.dot(camera - body.position)).as_vec4()
    })
}

/// Must match shaders/rain_common.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RainUniforms {
    body_axes: [Vec4; 3],
    panes: [PaneUniforms; 3],
    drop_offset: Vec3,
    amount: f32,
    streak: Vec3,
    wetness: f32,
    wiper_corner: Vec2,
    wiper_across: Vec2,
    wiper_up: Vec2,
    blade: [Vec2; 2],
    wiper_sweep: f32,
    seconds: f32,
    climb_speed: f32,
    climb_distance: f32,
    side_distance: f32,
    is_in_cab: u32,
    side_directions: [Vec2; 2],
    seconds_since_wiped: [f32; WIPER_PLACE_COUNT],
}

impl RainUniforms {
    fn new(scene: &Scene, weather: &WeatherConditions, seconds: f64, shutter_seconds: f64) -> Self {
        let camera = scene.camera.position;
        let velocity = rain_velocity(weather);
        let uniforms = Self {
            drop_offset: ((velocity * seconds - camera) / RAIN_BOX)
                .rem_euclid(DVec3::ONE)
                .as_vec3(),
            amount: weather.rain,
            streak: ((velocity - scene.camera_velocity)
                * shutter_seconds.max(SHORTEST_SHUTTER_SECONDS))
            .as_vec3(),
            wetness: weather.wetness,
            seconds: seconds as f32,
            ..Self::zeroed()
        };
        match &scene.wet_cab {
            Some(cab) => uniforms.in_cab(cab, camera),
            None => uniforms,
        }
    }

    fn in_cab(self, cab: &WetCab, camera: DVec3) -> Self {
        let WetCab {
            glass,
            running_water: water,
            ..
        } = cab;
        let wiper = &glass.wiper;
        // Towards `across` and `up` of a side window.
        let drift = -DVec3::Z * water.drift_speed - DVec3::Y * water.fall_speed;
        let side_direction = |index: usize| {
            let pane = &glass.panes[index];
            DVec2::new(
                drift.dot(pane.across.normalize()),
                drift.dot(pane.up.normalize()),
            )
            .normalize_or(DVec2::NEG_Y)
            .as_vec2()
        };
        Self {
            body_axes: body_axes(cab, camera),
            panes: PaneUniforms::of_cab(cab, camera),
            wiper_corner: wiper.corner,
            wiper_across: wiper.across,
            wiper_up: wiper.up,
            blade: wiper.blade,
            wiper_sweep: wiper.sweep,
            climb_speed: water.climb_speed as f32,
            climb_distance: water.climb_distance as f32,
            side_distance: water.side_distance as f32,
            is_in_cab: 1,
            side_directions: [side_direction(1), side_direction(2)],
            seconds_since_wiped: cab
                .seconds_since_wiped
                .map(|seconds| seconds.min(LONGEST_SECONDS_SINCE_WIPED) as f32),
            ..self
        }
    }
}

pub struct Rain {
    uniform_buffer: wgpu::Buffer,
    drop_count: u32,
}

pub struct RainPass<'a> {
    pub description: &'static PassDescription,
    pub layouts: &'a RainLayouts,
    pub pipelines: &'a RainPipelines,
    pub frame_bind_group: &'a wgpu::BindGroup,
    pub atmosphere_bind_group: &'a wgpu::BindGroup,
    pub images: &'a FrameImages,
    pub outputs: &'a [wgpu::TextureView],
    pub timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'a>>,
}

impl Rain {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            uniform_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("rain"),
                size: size_of::<RainUniforms>() as wgpu::BufferAddress,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            drop_count: 0,
        }
    }

    pub fn prepare_frame(
        &mut self,
        queue: &wgpu::Queue,
        scene: &Scene,
        weather: &WeatherConditions,
        seconds: f64,
        shutter_seconds: f64,
    ) {
        if weather.rain <= 0.0 && weather.wetness <= 0.0 {
            return;
        }
        self.drop_count = (weather.rain * MOST_DROPS).ceil() as u32;
        let uniforms = RainUniforms::new(scene, weather, seconds, shutter_seconds);
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
    }

    pub fn encode(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        pass: RainPass<'_>,
    ) {
        let RainPass {
            description,
            layouts,
            pipelines,
            images,
            ..
        } = pass;
        let (layout, pipeline) = match description.pass {
            Pass::WetSurfaces => (&layouts.wet_surfaces, &pipelines.wet_surfaces),
            Pass::Windscreen => (&layouts.windscreen, &pipelines.windscreen),
            _ => (&layouts.falling, &pipelines.falling),
        };
        // The shaders number the images in the order of the pass list, after the uniforms.
        let resources: Vec<_> = std::iter::once(self.uniform_buffer.as_entire_binding())
            .chain(
                description
                    .inputs
                    .iter()
                    .map(|image| wgpu::BindingResource::TextureView(images.read(*image))),
            )
            .collect();
        let bind_group = create_bind_group(device, description.name, layout, &resources);
        let bind_groups = [
            pass.frame_bind_group,
            pass.atmosphere_bind_group,
            &bind_group,
        ];
        if description.pass != Pass::Rain {
            FullscreenPass {
                label: description.name,
                pipeline,
                bind_groups: &bind_groups,
                outputs: &pass.outputs.iter().collect::<Vec<_>>(),
                timestamp_writes: pass.timestamp_writes,
            }
            .encode(encoder);
            return;
        }

        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(description.name),
            color_attachments: &[Some(update_attachment(images.read(FrameImage::Color)))],
            timestamp_writes: pass.timestamp_writes,
            ..Default::default()
        });
        render_pass.set_pipeline(pipeline);
        for (index, bind_group) in (0..).zip(bind_groups) {
            render_pass.set_bind_group(index, bind_group, &[]);
        }
        render_pass.draw(0..VERTICES_PER_DROP, 0..self.drop_count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniforms_have_the_layout_of_the_shader() {
        assert_eq!(std::mem::offset_of!(RainUniforms, panes), 48);
        assert_eq!(std::mem::offset_of!(RainUniforms, drop_offset), 192);
        assert_eq!(std::mem::offset_of!(RainUniforms, wiper_corner), 224);
        assert_eq!(std::mem::offset_of!(RainUniforms, climb_speed), 272);
        assert_eq!(std::mem::offset_of!(RainUniforms, side_directions), 288);
        assert_eq!(size_of::<RainUniforms>(), 560);
    }
}
