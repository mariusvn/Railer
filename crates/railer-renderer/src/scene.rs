//! What the renderer draws. World axes: X east, Y up, Z south, in metres.

use std::sync::Arc;

use glam::{DVec3, Quat, Vec2, Vec3};
use serde::Serialize;

use crate::level_crossings::CrossingRig;
use crate::luggage::Carried;
use crate::night::NightLamps;
use crate::people::PersonPose;
use crate::rain::WetCab;
use crate::weather::WeatherConditions;
use crate::{DepthOfField, MeteringArea};

const MAXIMUM_PITCH: f32 = 89.9_f32.to_radians();

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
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

    /// Towards a point of the image, given from (0, 0) at its top left corner to (1, 1). Its length is
    /// one metre along the axis of the camera.
    pub fn ray(&self, image_point: Vec2, aspect_ratio: f32) -> Vec3 {
        let half_height = (self.vertical_field_of_view * 0.5).tan();
        self.orientation()
            * Vec3::new(
                (image_point.x * 2.0 - 1.0) * half_height * aspect_ratio,
                (1.0 - image_point.y * 2.0) * half_height,
                -1.0,
            )
    }

    /// The opposite of `ray`, for a point relative to the camera. Missing behind the camera.
    pub fn project(&self, point: Vec3, aspect_ratio: f32) -> Option<Vec2> {
        let seen_point = self.orientation().conjugate() * point;
        let depth = -seen_point.z;
        let half_height = (self.vertical_field_of_view * 0.5).tan() * depth;
        (depth > 0.01).then(|| {
            Vec2::new(
                0.5 + seen_point.x / (2.0 * half_height * aspect_ratio),
                0.5 - seen_point.y / (2.0 * half_height),
            )
        })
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

/// Given by `Renderer::load_model`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModelId(pub usize);

#[derive(Clone, Debug)]
pub struct ModelInstance {
    /// Unique in the scene, and the same from one frame to the next: this is how the renderer knows
    /// how much an object moved. A new train must not take the identifiers of the previous one.
    pub instance_id: u64,
    pub model: ModelId,
    /// The `drawn_node` of a node of the model. Draws only this node, without its children: its own
    /// origin takes the position, the orientation and the scale of the instance, and its transform in
    /// the file is ignored. Without it, draws the whole model.
    pub node: Option<usize>,
    pub position: DVec3,
    pub orientation: Quat,
    pub scale: Vec3,
    pub light: InstanceLight,
}

/// A person. The models are those of `PeopleModels`, by their place in the list.
#[derive(Clone, Copy, Debug)]
pub struct PersonInstance {
    /// Unique among the persons, and the same from one frame to the next, like that of a model.
    pub instance_id: u64,
    pub model: usize,
    /// On the ground between the feet, or on the seat.
    pub position: DVec3,
    /// From the axes of the person: X to their left, Y up, Z forward.
    pub orientation: Quat,
    pub scale: f32,
    pub pose: PersonPose,
    /// Of the clothes, above then below the waist: a turn of their hue in radians, and a factor on their
    /// brightness. `USUAL_OUTFIT` keeps those of the model.
    pub outfit: [f32; 4],
    pub carried: Carried,
    /// Linear, of the luggage then of the umbrella.
    pub carried_colors: [[f32; 3]; 2],
    /// Lux received from everywhere, in addition to the sun and the sky.
    pub lamp_illuminance: f32,
    /// Behind the windows of a car.
    pub is_in_saloon: bool,
}

pub const USUAL_OUTFIT: [f32; 4] = [0.0, 1.0, 0.0, 1.0];

/// How an instance shines, when it is not as its model file says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InstanceLight {
    /// Materials used as lamps, by their number in the model, and their luminance in cd/m2. Zero
    /// switches the lamp off.
    pub lamps: Vec<(usize, f32)>,
    /// An image given to `Renderer::draw_screen` replaces the materials, with this luminance.
    pub screen: Option<(usize, f32)>,
    /// Lux received from everywhere, in addition to the sun and the sky.
    pub lamp_illuminance: f32,
    /// Numbers of the materials inside a vehicle, and the lux they receive in addition.
    pub interior: Option<(Arc<[usize]>, f32)>,
    /// Not used by the renderer, see `night::lit_object`.
    pub night_lamps: Option<Arc<NightLamps>>,
    /// The same, see level_crossings.rs.
    pub level_crossing: Option<Arc<CrossingRig>>,
    pub is_highlighted: bool,
    /// Linear colour given to the materials whose name ends with `_tinted`, as the body of a car.
    pub tint: Option<[f32; 3]>,
}

impl InstanceLight {
    /// Lux that a material receives from the lamps.
    pub fn illuminance_of(&self, material: usize) -> f32 {
        let inside = match &self.interior {
            Some((materials, illuminance)) if materials.contains(&material) => *illuminance,
            _ => 0.0,
        };
        self.lamp_illuminance + inside
    }
}

/// A light that reaches what is around it, unlike a material that only shines.
#[derive(Clone, Copy, Debug)]
pub struct Lamp {
    pub position: DVec3,
    /// Unit vector, along the axis of its beam.
    pub direction: Vec3,
    /// Candelas on the axis, in linear red, green and blue.
    pub intensity: Vec3,
    /// Metres. Nothing is lit beyond.
    pub range: f32,
    /// Cosine of the angle between the axis and the edge of the beam.
    pub outer_cosine: f32,
    /// How much the light gathers around the axis: 0 spreads it evenly in the beam.
    pub focus: f32,
}

/// The lit lens of a signal. Drawn apart from its model, so that it is never too small to be seen.
#[derive(Clone, Copy, Debug)]
pub struct SignalLight {
    /// Middle of the lens, on its surface.
    pub position: DVec3,
    /// Unit vector, along the axis of its beam.
    pub direction: Vec3,
    /// Linear, with a brightest channel of 1.
    pub color: Vec3,
    /// Metres.
    pub radius: f32,
    /// From 0 to 1, while its filament warms up or cools down.
    pub level: f32,
    /// Seen from the sides as from the front, instead of in a narrow beam.
    pub is_wide: bool,
}

/// Where the train goes, seen from its front: the levels of detail are better there. It does not depend
/// on where the camera looks.
#[derive(Clone, Copy, Debug)]
pub struct DetailFocus {
    pub origin: DVec3,
    /// Of the track there, as x and z in the world. A unit vector.
    pub axis: Vec2,
    /// Curvature of the track ahead, per metre, positive to the right.
    pub bend: f32,
    /// From 0, where nothing is preferred, to 1.
    pub strength: f32,
}

impl Default for DetailFocus {
    fn default() -> Self {
        Self {
            origin: DVec3::ZERO,
            axis: Vec2::NEG_Y,
            bend: 0.0,
            strength: 0.0,
        }
    }
}

/// The grass and the leaves, which change with the season.
#[derive(Clone, Copy, Debug)]
pub struct Meadow {
    /// Added to that of each tuft, from -1, all green, to 1, all dry.
    pub dryness: f32,
    /// 1 is usual.
    pub height: f32,
    /// From 0, none, to 1, all of them.
    pub flowers: f32,
    /// Of the plants that lose them: 0 when they are green, 1 when they are golden, 2 when they have fallen.
    pub leaves: f32,
}

impl Default for Meadow {
    fn default() -> Self {
        Self {
            dryness: 0.0,
            height: 1.0,
            flowers: 1.0,
            leaves: 0.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Scene {
    pub camera: Camera,
    /// Changes when the view jumps elsewhere: nothing of the previous image can be reused.
    pub camera_cut_count: u32,
    /// Unit vector pointing from the ground to the sun.
    pub direction_to_sun: Vec3,
    pub weather: WeatherConditions,
    pub meadow: Meadow,
    /// With the train it follows, in metres per second. The rain slants with it.
    pub camera_velocity: DVec3,
    /// Only in the cab view, for the drops on the windows and the light that comes through them.
    pub wet_cab: Option<WetCab>,
    pub instances: Vec<ModelInstance>,
    pub people: Vec<PersonInstance>,
    pub lamps: Vec<Lamp>,
    pub signal_lights: Vec<SignalLight>,
    /// How lit the windows are, from 0 by day to 1.
    pub night_share: f32,
    pub detail_focus: DetailFocus,
    /// Off in the plan of the editor, seen from far above the air.
    pub has_haze: bool,
    /// How dark it is around the camera and just ahead, from 0 to 1 in a tunnel or a station under a slab.
    pub place_darkness: f64,
    /// Decides of the exposure.
    pub metering_area: MeteringArea,
    /// Stops added to it. Positive makes the image brighter.
    pub exposure_compensation: f32,
    /// Missing when everything is sharp.
    pub depth_of_field: Option<DepthOfField>,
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
