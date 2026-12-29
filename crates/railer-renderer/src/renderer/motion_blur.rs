//! Motion blur, per object and per camera: the light that reaches the film while the shutter is open.
//! See shaders/motion_blur.wgsl.

use std::time::Duration;

use bytemuck::{Pod, Zeroable};

use super::fullscreen_pass::{FullscreenPass, create_bind_group};
use super::passes::{COLOR_FORMAT, MOTION_FORMAT};
use super::pipelines::{BindGroupLayouts, MotionBlurPipelines};
use super::texture_pool::{TextureKey, TexturePool};
use super::timings::PassTimer;

/// How long the shutter stays open at full intensity. At 160 and 320 km/h, 80 % of it lets one and
/// two sleepers go by: each point of the track then shows the same average, and nothing flashes.
const LONGEST_SHUTTER_SECONDS: f64 = 1.0 / 60.0;
/// The motion of one frame is not extended further: above 240 images per second, the blur shortens.
const LARGEST_SHUTTER_SHARE: f64 = 4.0;
/// Height of the image in tiles. The blur goes at most one tile away on each side.
const TILE_ROWS: u32 = 20;

/// Must match shaders/motion_blur.wgsl. The uniform buffer sizes are multiples of 16 bytes.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MotionBlurUniforms {
    shutter_share: f32,
    tile_size: u32,
    padding: [f32; 2],
}

pub fn shutter_seconds(intensity: f64) -> f64 {
    intensity * LONGEST_SHUTTER_SECONDS
}

/// How long the shutter stays open, compared with the time since the previous image. This time is
/// fixed, so the blur is as long at 60 as at 144 images per second. Nothing without blur.
pub fn shutter_share(intensity: f64, elapsed: Duration) -> Option<f32> {
    let share = shutter_seconds(intensity) / elapsed.as_secs_f64();
    (intensity > 0.0).then_some(share.min(LARGEST_SHUTTER_SHARE) as f32)
}

pub struct MotionBlur {
    uniform_buffer: wgpu::Buffer,
}

pub struct MotionBlurPass<'a> {
    pub layouts: &'a BindGroupLayouts,
    pub pipelines: &'a MotionBlurPipelines,
    pub frame_bind_group: &'a wgpu::BindGroup,
    pub color: &'a wgpu::TextureView,
    pub depth: &'a wgpu::TextureView,
    pub motion: &'a wgpu::TextureView,
    pub shutter_share: f32,
    pub output: &'a wgpu::TextureView,
    pub timer: Option<PassTimer<'a>>,
}

impl MotionBlur {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            uniform_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("motion blur"),
                size: size_of::<MotionBlurUniforms>() as wgpu::BufferAddress,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        }
    }

    pub fn encode(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        texture_pool: &mut TexturePool,
        pass: MotionBlurPass<'_>,
    ) {
        let image_size = pass.color.texture().size();
        let tile_size = image_size.height.div_ceil(TILE_ROWS);
        let uniforms = MotionBlurUniforms {
            shutter_share: pass.shutter_share,
            tile_size,
            padding: [0.0; 2],
        };
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));

        let tile_columns = image_size.width.div_ceil(tile_size);
        let tile_rows = image_size.height.div_ceil(tile_size);
        let mut acquire = |width, height, format| {
            texture_pool.acquire(
                device,
                TextureKey {
                    width,
                    height,
                    format,
                },
            )
        };
        let velocity = acquire(image_size.width, image_size.height, COLOR_FORMAT);
        let row_tiles = acquire(tile_columns, image_size.height, MOTION_FORMAT);
        let tiles = acquire(tile_columns, tile_rows, MOTION_FORMAT);
        let neighbour_tiles = acquire(tile_columns, tile_rows, MOTION_FORMAT);

        // An image that a step does not read is replaced by the colour, since none can be missing.
        let unused = pass.color;
        let pipelines = pass.pipelines;
        let steps = [
            (&pipelines.velocity, unused, unused, &velocity),
            (&pipelines.row_tiles, &velocity, unused, &row_tiles),
            (&pipelines.tiles, unused, &row_tiles, &tiles),
            (&pipelines.neighbour_tiles, unused, &tiles, &neighbour_tiles),
            (&pipelines.blur, &velocity, &neighbour_tiles, pass.output),
        ];
        let last = steps.len() - 1;
        for (index, (pipeline, velocity_input, tile_input, output)) in steps.into_iter().enumerate()
        {
            let bind_group = create_bind_group(
                device,
                "motion blur",
                &pass.layouts.motion_blur,
                &[
                    self.uniform_buffer.as_entire_binding(),
                    wgpu::BindingResource::TextureView(pass.color),
                    wgpu::BindingResource::TextureView(pass.depth),
                    wgpu::BindingResource::TextureView(pass.motion),
                    wgpu::BindingResource::TextureView(velocity_input),
                    wgpu::BindingResource::TextureView(tile_input),
                ],
            );
            FullscreenPass {
                label: "motion blur",
                pipeline,
                bind_groups: &[pass.frame_bind_group, &bind_group],
                outputs: &[output],
                timestamp_writes: pass
                    .timer
                    .and_then(|timer| timer.render(index == 0, index == last)),
            }
            .encode(encoder);
        }

        for view in [&velocity, &row_tiles, &tiles, &neighbour_tiles] {
            texture_pool.release(view);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blur_is_as_long_at_any_frame_rate_and_absent_at_zero() {
        let speed = 160.0 / 3.6;
        let blurred_metres = |frame_rate: f64| {
            let elapsed = Duration::from_secs_f64(1.0 / frame_rate);
            let share = shutter_share(0.8, elapsed).unwrap();
            speed / frame_rate * f64::from(share)
        };
        for frame_rate in [30.0, 60.0, 144.0] {
            // The distance between two sleepers.
            assert!((blurred_metres(frame_rate) - 0.6).abs() < 0.01);
        }
        assert_eq!(shutter_share(0.0, Duration::from_millis(16)), None);
    }
}
