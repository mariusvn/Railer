//! What every pass knows about the image being drawn. Must match shaders/common.wgsl.

use bytemuck::{Pod, Zeroable};
use glam::camera::rh::proj::directx::perspective_infinite_reverse;
use glam::{DVec3, IVec3, Mat4, Vec2, Vec3, Vec4};

use super::profile::RenderingProfile;
use super::weather_uniforms::WeatherUniforms;
use crate::scene::{Camera, Scene};

const NEAR_PLANE_DISTANCE: f32 = 0.05;
/// Images after which the jitter repeats.
pub const JITTER_COUNT: u32 = 16;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct FrameUniforms {
    pub view_projection: Mat4,
    pub jittered_view_projection: Mat4,
    pub inverse_view_projection: Mat4,
    pub previous_view_projection: Mat4,
    pub direction_to_sun: Vec4,
    pub sun_illuminance_lux: f32,
    pub sky_illuminance_lux: f32,
    pub exposure: f32,
    pub vertical_field_of_view: f32,
    pub resolution: Vec2,
    pub camera_height_metres: f32,
    pub frame_index: u32,
    pub jitter: Vec2,
    /// 0 or 1.
    pub has_haze: u32,
    pub night_share: f32,
    pub camera_right: Vec4,
    pub camera_up: Vec4,
    pub camera_forward: Vec4,
    pub camera_cell: IVec3,
    pub cell_padding: u32,
    pub camera_offset: Vec3,
    pub offset_padding: f32,
    /// Set after `new`.
    pub weather: WeatherUniforms,
}

/// A world position in single precision: the cube of one metre that holds it, and where it is from
/// the corner of this cube. The difference of two of them is exact enough hundreds of kilometres from
/// the origin, so what does not move is sent once to the graphics card, whatever the camera does.
#[derive(Clone, Copy, Debug)]
pub struct GridPosition {
    pub cell: IVec3,
    pub offset: Vec3,
}

impl GridPosition {
    pub fn new(position: DVec3) -> Self {
        let corner = position.floor();
        Self {
            cell: corner.as_ivec3(),
            offset: (position - corner).as_vec3(),
        }
    }
}

/// Where an image was taken from, kept to know where things were in it.
#[derive(Clone, Copy)]
pub struct ViewPoint {
    pub position: DVec3,
    /// From axes parallel to the world, centred on the camera.
    view_projection: Mat4,
}

impl ViewPoint {
    pub fn new(camera: &Camera, resolution: Vec2) -> Self {
        let projection = perspective_infinite_reverse(
            camera.vertical_field_of_view,
            resolution.x / resolution.y,
            NEAR_PLANE_DISTANCE,
        );
        Self {
            position: camera.position,
            view_projection: projection * Mat4::from_quat(camera.orientation().conjugate()),
        }
    }

    /// From positions relative to `current_position`. The difference is taken in double precision:
    /// a camera hundreds of kilometres from the origin moves by a few centimetres.
    fn projection_from(&self, current_position: DVec3) -> Mat4 {
        let camera_movement = (current_position - self.position).as_vec3();
        self.view_projection * Mat4::from_translation(camera_movement)
    }
}

impl FrameUniforms {
    pub fn new(
        scene: &Scene,
        profile: &RenderingProfile,
        exposure: f32,
        resolution: Vec2,
        frame_index: u32,
        jitter: Vec2,
        previous_view: &ViewPoint,
    ) -> Self {
        let camera = &scene.camera;
        let view = ViewPoint::new(camera, resolution);
        let orientation = camera.orientation();
        let grid_position = GridPosition::new(camera.position);
        let clip_shift = jitter * Vec2::new(2.0, -2.0) / resolution;
        Self {
            view_projection: view.view_projection,
            jittered_view_projection: Mat4::from_translation(clip_shift.extend(0.0))
                * view.view_projection,
            inverse_view_projection: view.view_projection.inverse(),
            previous_view_projection: previous_view.projection_from(camera.position),
            direction_to_sun: scene.direction_to_sun.extend(0.0),
            sun_illuminance_lux: profile.sun_illuminance(),
            sky_illuminance_lux: profile.sky_illuminance(),
            exposure,
            vertical_field_of_view: camera.vertical_field_of_view,
            resolution,
            camera_height_metres: camera.position.y as f32,
            frame_index,
            jitter,
            has_haze: u32::from(scene.has_haze),
            night_share: scene.night_share,
            camera_right: (orientation * Vec3::X).extend(0.0),
            camera_up: (orientation * Vec3::Y).extend(0.0),
            camera_forward: camera.forward().extend(0.0),
            camera_cell: grid_position.cell,
            cell_padding: 0,
            camera_offset: grid_position.offset,
            offset_padding: 0.0,
            weather: WeatherUniforms::NONE,
        }
    }
}

/// Pixels, from -0.5 to 0.5. Halton sequence in bases 2 and 3.
pub fn jitter(frame_index: u32) -> Vec2 {
    let index = frame_index % JITTER_COUNT + 1;
    Vec2::new(radical_inverse(index, 2), radical_inverse(index, 3)) - 0.5
}

fn radical_inverse(mut index: u32, base: u32) -> f32 {
    let mut digit_weight = 1.0;
    let mut result = 0.0;
    while index > 0 {
        digit_weight /= base as f32;
        result += (index % base) as f32 * digit_weight;
        index /= base;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fixed_point_is_found_again_in_the_previous_image() {
        let resolution = Vec2::new(1920.0, 1080.0);
        let old_camera = Camera {
            position: DVec3::new(700_000.0, 2.5, -4_800_000.0),
            yaw: 0.3,
            pitch: -0.05,
            vertical_field_of_view: 1.0,
        };
        // One frame at 320 km/h, while turning the head.
        let mut camera = old_camera;
        camera.position += DVec3::new(-0.4, 0.01, -1.4);
        camera.yaw = 0.32;

        let old_view = ViewPoint::new(&old_camera, resolution);
        let point = old_camera.position + DVec3::new(-8.0, 1.0, -30.0);
        let expected = old_view
            .view_projection
            .project_point3((point - old_camera.position).as_vec3());
        let reprojected = old_view
            .projection_from(camera.position)
            .project_point3((point - camera.position).as_vec3());
        assert!(expected.distance(reprojected) < 1e-5);
    }

    #[test]
    fn uniforms_have_the_layout_of_the_shader() {
        assert_eq!(std::mem::offset_of!(FrameUniforms, direction_to_sun), 256);
        assert_eq!(std::mem::offset_of!(FrameUniforms, resolution), 288);
        assert_eq!(std::mem::offset_of!(FrameUniforms, jitter), 304);
        assert_eq!(std::mem::offset_of!(FrameUniforms, camera_right), 320);
        assert_eq!(std::mem::offset_of!(FrameUniforms, camera_cell), 368);
        assert_eq!(std::mem::offset_of!(FrameUniforms, camera_offset), 384);
        assert_eq!(std::mem::offset_of!(FrameUniforms, weather), 400);
        assert_eq!(size_of::<FrameUniforms>(), 432);
    }
}
