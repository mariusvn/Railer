//! What the renderer draws. World axes: X east, Y up, Z south, in metres.

use glam::{DVec3, Quat, Vec3};
use serde::Serialize;

const MAXIMUM_PITCH: f32 = 89.9_f32.to_radians();

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Camera {
    pub position: DVec3,
    /// Radians, counter-clockwise seen from above. Zero looks north (-Z).
    pub yaw: f32,
    /// Radians, positive looks up.
    pub pitch: f32,
    /// Radians.
    pub vertical_field_of_view: f32,
}

impl Camera {
    pub fn orientation(&self) -> Quat {
        Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.pitch)
    }

    pub fn forward(&self) -> Vec3 {
        self.orientation() * Vec3::NEG_Z
    }

    /// Does nothing when the target is the camera position itself.
    pub fn look_at(&mut self, target: DVec3) {
        let Some(direction) = (target - self.position).try_normalize() else {
            return;
        };
        if direction.x != 0.0 || direction.z != 0.0 {
            self.yaw = (-direction.x).atan2(-direction.z) as f32;
        }
        self.set_pitch(direction.y.asin() as f32);
    }

    pub fn set_pitch(&mut self, pitch: f32) {
        self.pitch = pitch.clamp(-MAXIMUM_PITCH, MAXIMUM_PITCH);
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ModelInstance {
    /// Unique in the scene, and the same from one frame to the next: this is how the renderer knows
    /// how much an object moved. A new train must not take the identifiers of the previous one.
    pub instance_id: u64,
    /// Identifier given to `Renderer::load_model`.
    pub model: String,
    /// Draws only this node, without its children: its own origin takes the position and the
    /// orientation of the instance, and its transform in the file is ignored, scale included.
    /// Without a name, draws the whole model.
    pub node: Option<String>,
    pub position: DVec3,
    pub orientation: Quat,
}

#[derive(Clone, Debug)]
pub struct Scene {
    pub camera: Camera,
    /// Changes when the view jumps elsewhere: nothing of the previous image can be reused.
    pub camera_cut_count: u32,
    /// Unit vector pointing from the ground to the sun.
    pub direction_to_sun: Vec3,
    pub instances: Vec<ModelInstance>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn look_at_points_forward_to_the_target() {
        let mut camera = Camera {
            position: DVec3::new(700_000.0, 3.0, -4_000.0),
            yaw: 0.0,
            pitch: 0.0,
            vertical_field_of_view: 1.0,
        };
        for offset in [
            DVec3::new(10.0, -2.0, 5.0),
            DVec3::new(-3.0, 4.0, -8.0),
            DVec3::new(0.0, 1.0, 20.0),
        ] {
            camera.look_at(camera.position + offset);
            let expected = offset.normalize().as_vec3();
            assert!(camera.forward().distance(expected) < 1e-4, "{offset}");
        }
    }
}
