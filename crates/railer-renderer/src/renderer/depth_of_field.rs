//! Depth of field: what is not at the focus distance is blurred, as much as by a real lens. See
//! shaders/depth_of_field.wgsl.

use bytemuck::{Pod, Zeroable};
use glam::Vec2;

use super::fullscreen_pass::{FullscreenPass, create_bind_group};
use super::passes::{COLOR_FORMAT, MOTION_FORMAT};
use super::pipelines::{BindGroupLayouts, DepthOfFieldPipelines};
use super::texture_pool::{TextureKey, TexturePool};
use super::timings::PassTimer;

/// Metres. Of a full-frame camera.
const SENSOR_HEIGHT: f32 = 0.024;
/// Of the discs, as a share of the height of the image. Real ones have no limit, for something that
/// touches the lens.
const LARGEST_RADIUS: f32 = 0.05;
// shortcut: a light of a single pixel can leave a grainy disc when it is very blurred, sample smaller
// versions of the image if it shows.
const WINDOW_SAMPLE_COUNT: u32 = 64;
const SCREENSHOT_SAMPLE_COUNT: u32 = 256;
pub const DISTANCE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;

/// How the lens is set. Its focal length comes from the field of view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DepthOfField {
    /// Metres, along the camera axis.
    pub focus_distance: f32,
    /// 2.8 for f/2.8: the focal length divided by the diameter of the opening.
    pub aperture: f32,
}

/// Must match shaders/depth_of_field.wgsl. The uniform buffer sizes are multiples of 16 bytes.
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct DepthOfFieldUniforms {
    focus_distance: f32,
    radius_at_infinity: f32,
    largest_radius: f32,
    tile_size: u32,
    measured_place: Vec2,
    sample_count: u32,
    padding: u32,
}

pub struct DepthOfFieldEffect {
    uniform_buffer: wgpu::Buffer,
}

/// What every step reads.
pub struct LensImages<'a> {
    pub layouts: &'a BindGroupLayouts,
    pub pipelines: &'a DepthOfFieldPipelines,
    pub frame_bind_group: &'a wgpu::BindGroup,
    pub color: &'a wgpu::TextureView,
    pub depth: &'a wgpu::TextureView,
}

pub struct DepthOfFieldPass<'a> {
    pub images: LensImages<'a>,
    pub lens: DepthOfField,
    /// Radians.
    pub vertical_field_of_view: f32,
    pub is_window: bool,
    pub output: &'a wgpu::TextureView,
    pub timer: Option<PassTimer<'a>>,
}

impl DepthOfField {
    /// Of the disc that a point infinitely far leaves on the sensor, as a share of the height of the
    /// image. At a distance d, it is multiplied by 1 - focus_distance / d.
    fn radius_at_infinity(&self, vertical_field_of_view: f32) -> f32 {
        let focal_length = SENSOR_HEIGHT * 0.5 / (vertical_field_of_view * 0.5).tan();
        // A lens cannot focus nearer than its focal length.
        let distance_beyond = (self.focus_distance - focal_length).max(focal_length * 0.1);
        let diameter = focal_length * focal_length / (self.aperture * distance_beyond);
        diameter * 0.5 / SENSOR_HEIGHT
    }
}

impl DepthOfFieldEffect {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            uniform_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("depth of field"),
                size: size_of::<DepthOfFieldUniforms>() as wgpu::BufferAddress,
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
        pass: DepthOfFieldPass<'_>,
    ) {
        let image_size = pass.images.color.texture().size();
        let image_height = image_size.height as f32;
        let largest_radius = LARGEST_RADIUS * image_height;
        // In texels twice as large as a pixel, with the soft edge of the discs.
        let tile_size = (largest_radius * 0.5).ceil() as u32 + 1;
        let uniforms = DepthOfFieldUniforms {
            focus_distance: pass.lens.focus_distance,
            radius_at_infinity: pass.lens.radius_at_infinity(pass.vertical_field_of_view)
                * image_height,
            largest_radius,
            tile_size,
            sample_count: if pass.is_window {
                WINDOW_SAMPLE_COUNT
            } else {
                SCREENSHOT_SAMPLE_COUNT
            },
            ..Default::default()
        };
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));

        let (width, height) = (image_size.width.div_ceil(2), image_size.height.div_ceil(2));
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
        let circles = acquire(image_size.width, image_size.height, MOTION_FORMAT);
        let background = acquire(width, height, COLOR_FORMAT);
        let near = acquire(width, height, COLOR_FORMAT);
        let near_radius = acquire(width, height, MOTION_FORMAT);
        let tiles = acquire(
            width.div_ceil(tile_size),
            height.div_ceil(tile_size),
            MOTION_FORMAT,
        );
        let blurred_background = acquire(width, height, COLOR_FORMAT);
        let blurred_near = acquire(width, height, COLOR_FORMAT);

        // An image that a step does not read is replaced by the colour, since none can be missing.
        let unused = pass.images.color;
        let pipelines = pass.images.pipelines;
        // Inputs: circles, background, near, near radius, tiles.
        let steps: [(_, [&wgpu::TextureView; 5], &[&wgpu::TextureView]); 6] = [
            (&pipelines.circles, [unused; 5], &[&circles]),
            (
                &pipelines.split,
                [&circles, unused, unused, unused, unused],
                &[&background, &near, &near_radius],
            ),
            (
                &pipelines.tiles,
                [unused, unused, unused, &near_radius, unused],
                &[&tiles],
            ),
            (
                &pipelines.gather,
                [unused, &background, &near, &near_radius, &tiles],
                &[&blurred_background, &blurred_near],
            ),
            (
                &pipelines.fill_gaps,
                [unused, &blurred_background, &blurred_near, unused, &tiles],
                &[&background, &near],
            ),
            (
                &pipelines.composite,
                [&circles, &background, &near, unused, unused],
                &[pass.output],
            ),
        ];
        let last = steps.len() - 1;
        for (index, (pipeline, inputs, outputs)) in steps.into_iter().enumerate() {
            let timestamp_writes = pass
                .timer
                .and_then(|timer| timer.render(index == 0, index == last));
            self.encode_step(
                device,
                encoder,
                &pass.images,
                pipeline,
                inputs,
                outputs,
                timestamp_writes,
            );
        }

        for view in [
            &circles,
            &background,
            &near,
            &near_radius,
            &tiles,
            &blurred_background,
            &blurred_near,
        ] {
            texture_pool.release(view);
        }
    }

    /// Writes how far the surface at this place of the image is. `output` has a single pixel, of
    /// `DISTANCE_FORMAT`.
    pub fn encode_distance(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        images: &LensImages<'_>,
        place: Vec2,
        output: &wgpu::TextureView,
    ) {
        let uniforms = DepthOfFieldUniforms {
            measured_place: place,
            ..Default::default()
        };
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
        self.encode_step(
            device,
            encoder,
            images,
            &images.pipelines.distance,
            [images.color; 5],
            &[output],
            None,
        );
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "each one comes from a different place"
    )]
    fn encode_step(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        images: &LensImages<'_>,
        pipeline: &wgpu::RenderPipeline,
        inputs: [&wgpu::TextureView; 5],
        outputs: &[&wgpu::TextureView],
        timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) {
        let mut resources = vec![
            self.uniform_buffer.as_entire_binding(),
            wgpu::BindingResource::TextureView(images.color),
            wgpu::BindingResource::TextureView(images.depth),
        ];
        resources.extend(inputs.map(wgpu::BindingResource::TextureView));
        let bind_group = create_bind_group(
            device,
            "depth of field",
            &images.layouts.depth_of_field,
            &resources,
        );
        FullscreenPass {
            label: "depth of field",
            pipeline,
            bind_groups: &[images.frame_bind_group, &bind_group],
            outputs,
            timestamp_writes,
        }
        .encode(encoder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blur_is_that_of_a_real_lens() {
        // A 50 mm at f/1.8, focused at 2 m: 0.712 mm for a point infinitely far.
        let field_of_view = 2.0 * 0.24_f32.atan();
        let lens = DepthOfField {
            focus_distance: 2.0,
            aperture: 1.8,
        };
        let radius_at_infinity = lens.radius_at_infinity(field_of_view);
        let millimetres = radius_at_infinity * 2.0 * 24.0;
        assert!((millimetres - 0.712).abs() < 0.001, "{millimetres}");

        // The shader uses a shorter formula than where the lens makes each image, behind it.
        let (focal_length, opening) = (0.05, 0.05 / 1.8);
        let image_distance = |distance: f32| focal_length * distance / (distance - focal_length);
        for distance in [0.5, 1.0, 2.0, 3.0, 100.0] {
            let behind = image_distance(distance);
            let expected = opening * (image_distance(2.0) - behind) / behind * 0.5 / SENSOR_HEIGHT;
            let found = radius_at_infinity * (1.0 - lens.focus_distance / distance);
            assert!((found - expected).abs() < 1e-4, "{distance}: {found}");
        }
        assert!(
            DepthOfField {
                focus_distance: 0.1,
                aperture: 1.4
            }
            .radius_at_infinity(0.05)
            .is_finite()
        );
    }
}
