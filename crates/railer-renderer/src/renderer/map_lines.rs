//! The lines of the route editor that are too many to be projected by the processor. They stay on the
//! graphics card in world axes: when the view moves, only the uniforms change. See
//! shaders/map_lines.wgsl.

use std::ops::Range;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use egui::{Color32, Pos2, Rect};
use egui_wgpu::ScreenDescriptor;
use glam::{DVec3, Vec2, Vec3, Vec4};
use wgpu::util::{BufferInitDescriptor, DeviceExt};

use super::fullscreen_pass::create_bind_group;

const VERTICES_PER_LINE: u32 = 6;
/// In the tilted view: the foot of a wall, its top, and its edge.
const LINES_PER_WALL: u32 = 3;
/// A buffer is only used again for segments when it is at most this many times too large.
const LARGEST_EXCESS: u64 = 4;

/// Must match shaders/map_lines.wgsl.
const SEGMENT_BUFFER: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: size_of::<MapSegment>() as wgpu::BufferAddress,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4],
};

/// A piece of an outline, relative to the origin of its layer.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct MapSegment {
    start: Vec3,
    /// Of the building.
    height: f32,
    end: Vec3,
    /// Largest side of the whole outline, in metres.
    pub size: f32,
}

impl MapSegment {
    pub fn new(origin: DVec3, [start, end]: [DVec3; 2], height: f64, size: f64) -> Self {
        Self {
            start: (start - origin).as_vec3(),
            height: height as f32,
            end: (end - origin).as_vec3(),
            size: size as f32,
        }
    }
}

#[derive(Clone)]
pub struct MapLineLayer {
    pub origin: DVec3,
    /// Uploaded once: other segments need another `Arc`.
    pub segments: Arc<Vec<MapSegment>>,
    /// Those that are drawn.
    pub ranges: Vec<Range<u32>>,
    /// In points.
    pub width: f32,
    pub colour: Color32,
}

/// The way from the world to the screen, in points.
#[derive(Clone, Copy)]
pub struct MapView {
    pub camera: DVec3,
    /// To the right, up, and towards the viewer.
    pub camera_axes: [Vec3; 3],
    /// Points on the screen for one metre, one metre away.
    pub focal_length: f32,
    /// Nothing closer to the camera is drawn, in metres.
    pub nearest_depth: f32,
    pub screen_centre: Pos2,
    /// The part of the screen that shows the lines.
    pub area: Rect,
    pub is_tilted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContourLines {
    /// Metres of height between two of them.
    pub step: f32,
    /// From 0 to 1.
    pub opacity: f32,
}

/// Drawn under the interface.
pub struct MapLines {
    /// Drawn with the ground itself, which hides those that are behind it.
    pub contours: Option<ContourLines>,
    pub view: MapView,
    /// Smaller outlines are left out, in points.
    pub least_outline_size: f32,
    /// The first ones are under the others.
    pub layers: Vec<MapLineLayer>,
}

/// Must match shaders/map_lines.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct StrokeUniforms {
    camera_right: Vec3,
    focal_length: f32,
    camera_up: Vec3,
    nearest_depth: f32,
    camera_back: Vec3,
    least_size: f32,
    /// Relative to the origin of the layer, in two parts to stay exact far from it.
    camera_high: Vec3,
    feather: f32,
    camera_low: Vec3,
    reach: f32,
    area_minimum: Vec2,
    area_maximum: Vec2,
    screen_centre: Vec2,
    screen_size: Vec2,
    colour: Vec4,
}

impl StrokeUniforms {
    fn new(map: &MapLines, layer: &MapLineLayer, screen: &ScreenDescriptor) -> Self {
        let view = &map.view;
        let [camera_right, camera_up, camera_back] = view.camera_axes;
        let camera = view.camera - layer.origin;
        let camera_high = camera.as_vec3();
        let feather = 1.0 / screen.pixels_per_point;
        let area = view.area.expand(layer.width);
        let vector = |place: Pos2| Vec2::new(place.x, place.y);
        let [width, height] = screen.size_in_pixels;
        let colour = Vec4::from(layer.colour.to_array().map(f32::from)) / 255.0;
        Self {
            camera_right,
            focal_length: view.focal_length,
            camera_up,
            nearest_depth: view.nearest_depth,
            camera_back,
            least_size: map.least_outline_size,
            camera_high,
            feather,
            camera_low: (camera - camera_high.as_dvec3()).as_vec3(),
            reach: (layer.width.max(feather) + feather) / 2.0,
            area_minimum: vector(area.min),
            area_maximum: vector(area.max),
            screen_centre: vector(view.screen_centre),
            screen_size: Vec2::new(width as f32, height as f32) / screen.pixels_per_point,
            // A line thinner than a pixel fades instead.
            colour: colour * (layer.width / feather).min(1.0),
        }
    }
}

struct SegmentBuffer {
    segments: Arc<Vec<MapSegment>>,
    /// Missing when the graphics card cannot hold them.
    buffer: Option<wgpu::Buffer>,
}

impl SegmentBuffer {
    /// Takes one of the unused buffers when it has the right size.
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        segments: &Arc<Vec<MapSegment>>,
        unused: &mut Vec<wgpu::Buffer>,
    ) -> Self {
        let contents: &[u8] = bytemuck::cast_slice(segments);
        let size = contents.len() as wgpu::BufferAddress;
        let largest_size = device.limits().max_buffer_size;
        let segments = Arc::clone(segments);
        if size > largest_size {
            log::error!(
                "{} lines of the map are not drawn: they are too many for this graphics card",
                segments.len()
            );
            return Self {
                segments,
                buffer: None,
            };
        }
        let right_sizes = size..=size * LARGEST_EXCESS;
        let reused = unused
            .iter()
            .position(|buffer| right_sizes.contains(&buffer.size()));
        let buffer = match reused {
            Some(index) => unused.swap_remove(index),
            None => device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("map lines"),
                size: size.next_power_of_two().min(largest_size),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        };
        queue.write_buffer(&buffer, 0, contents);
        Self {
            segments,
            buffer: Some(buffer),
        }
    }
}

pub struct MapLinePainter {
    display_format: wgpu::TextureFormat,
    /// Created for the first map: the screens of the cab never show one.
    pipeline: Option<wgpu::RenderPipeline>,
    buffers: Vec<SegmentBuffer>,
}

impl MapLinePainter {
    pub fn new(display_format: wgpu::TextureFormat) -> Self {
        Self {
            display_format,
            pipeline: None,
            buffers: Vec::new(),
        }
    }

    pub fn paint(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        render_pass: &mut wgpu::RenderPass<'_>,
        map: Option<&MapLines>,
        screen: &ScreenDescriptor,
    ) {
        let Some(map) = map else {
            self.buffers.clear();
            return;
        };
        self.update_buffers(device, queue, map);
        let [width, height] = screen.size_in_pixels;
        let pixels = |points: f32, limit: u32| {
            ((points * screen.pixels_per_point).round() as u32).min(limit)
        };
        let area = map.view.area;
        let (left, right) = (pixels(area.left(), width), pixels(area.right(), width));
        let (top, bottom) = (pixels(area.top(), height), pixels(area.bottom(), height));
        if left >= right || top >= bottom {
            return;
        }

        let pipeline = self
            .pipeline
            .get_or_insert_with(|| create_pipeline(device, self.display_format));
        let layout = pipeline.get_bind_group_layout(0);
        render_pass.set_pipeline(pipeline);
        render_pass.set_scissor_rect(left, top, right - left, bottom - top);
        let line_count = if map.view.is_tilted {
            LINES_PER_WALL
        } else {
            1
        };
        for layer in map.layers.iter().filter(|layer| !layer.ranges.is_empty()) {
            let known = self
                .buffers
                .iter()
                .find(|known| Arc::ptr_eq(&known.segments, &layer.segments));
            let Some(buffer) = known.and_then(|known| known.buffer.as_ref()) else {
                continue;
            };
            let uniforms = device.create_buffer_init(&BufferInitDescriptor {
                label: Some("map lines"),
                contents: bytemuck::bytes_of(&StrokeUniforms::new(map, layer, screen)),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            let bind_group = create_bind_group(
                device,
                "map lines",
                &layout,
                &[uniforms.as_entire_binding()],
            );
            render_pass.set_bind_group(0, &bind_group, &[]);
            render_pass.set_vertex_buffer(0, buffer.slice(..));
            for range in &layer.ranges {
                render_pass.draw(0..VERTICES_PER_LINE * line_count, range.clone());
            }
        }
        render_pass.set_scissor_rect(0, 0, width, height);
    }

    /// Uploads the segments that are new, and forgets those that are no longer shown.
    fn update_buffers(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, map: &MapLines) {
        let (kept, forgotten): (Vec<_>, Vec<_>) = std::mem::take(&mut self.buffers)
            .into_iter()
            .partition(|known| {
                map.layers
                    .iter()
                    .any(|layer| Arc::ptr_eq(&known.segments, &layer.segments))
            });
        self.buffers = kept;
        let mut unused: Vec<wgpu::Buffer> = forgotten
            .into_iter()
            .filter_map(|known| known.buffer)
            .collect();
        for layer in &map.layers {
            let is_known = self
                .buffers
                .iter()
                .any(|known| Arc::ptr_eq(&known.segments, &layer.segments));
            if !is_known && !layer.segments.is_empty() {
                let buffer = SegmentBuffer::new(device, queue, &layer.segments, &mut unused);
                self.buffers.push(buffer);
            }
        }
    }
}

fn create_pipeline(
    device: &wgpu::Device,
    display_format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("map_lines.wgsl"),
        source: wgpu::ShaderSource::Wgsl(include_str!("shaders/map_lines.wgsl").into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("map lines"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vertex_line"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(SEGMENT_BUFFER)],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fragment_line"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: display_format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use egui::{pos2, vec2};
    use glam::DQuat;

    use super::*;

    const FOCAL_LENGTH: f64 = 4000.0;

    /// The arithmetic of the shader.
    fn project(uniforms: &StrokeUniforms, place: Vec3) -> Vec2 {
        let position = (place - uniforms.camera_high) - uniforms.camera_low;
        let scale = uniforms.focal_length / -position.dot(uniforms.camera_back);
        let seen = Vec2::new(
            position.dot(uniforms.camera_right),
            -position.dot(uniforms.camera_up),
        );
        uniforms.screen_centre + seen * scale
    }

    #[test]
    fn the_shader_projects_exactly_far_from_the_origin() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
        let descriptor = ScreenDescriptor {
            size_in_pixels: [1920, 1080],
            pixels_per_point: 1.5,
        };
        let centre = DVec3::new(15_234.567, 6.0, 13_456.789);
        for pitch in [-std::f64::consts::FRAC_PI_2, -0.42] {
            let orientation = DQuat::from_rotation_y(-2.1) * DQuat::from_rotation_x(pitch);
            // Six centimetres for one point of the screen.
            let camera = centre + orientation * DVec3::Z * (0.06 * FOCAL_LENGTH);
            let layer = MapLineLayer {
                origin: DVec3::ZERO,
                segments: Arc::default(),
                ranges: Vec::new(),
                width: 1.5,
                colour: Color32::WHITE,
            };
            let map = MapLines {
                contours: None,
                view: MapView {
                    camera,
                    camera_axes: DVec3::AXES.map(|axis| (orientation * axis).as_vec3()),
                    focal_length: FOCAL_LENGTH as f32,
                    nearest_depth: 0.5,
                    screen_centre: screen.center(),
                    area: screen,
                    is_tilted: pitch != -std::f64::consts::FRAC_PI_2,
                },
                least_outline_size: 4.0,
                layers: Vec::new(),
            };
            let uniforms = StrokeUniforms::new(&map, &layer, &descriptor);
            for offset in [[0.0, 0.0, 0.0], [7.3, -1.8, 4.1], [-9.7, 5.3, -8.9]] {
                let place = centre + DVec3::from_array(offset);
                let seen = orientation.conjugate() * (place - camera);
                let scale = FOCAL_LENGTH / -seen.z;
                let middle = screen.center();
                let expected = pos2(
                    middle.x + (seen.x * scale) as f32,
                    middle.y - (seen.y * scale) as f32,
                );
                let found = project(&uniforms, (place - layer.origin).as_vec3());
                let distance = expected.distance(pos2(found.x, found.y));
                assert!(distance < 0.05, "{expected:?} {found:?}");
            }
        }
    }
}
