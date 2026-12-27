//! What is lit when the night comes, and how strongly.

use glam::{DVec3, Vec3};
use railer_sim::track::TrackPose;

use crate::scene::{Lamp, ModelInstance};

/// In cd/m2, of the glass of a street lamp.
const STREET_LAMP_LUMINANCE: f32 = 6000.0;
/// In candelas. About 3000 lumens spread under the lamp.
const STREET_LAMP_INTENSITY: f32 = 900.0;
const STREET_LAMP_RANGE: f32 = 25.0;
/// In candelas, for each of the two lower headlights, on their axis.
const HEADLIGHT_INTENSITY: f32 = 40_000.0;
const HEADLIGHT_RANGE: f32 = 400.0;
/// Metres from the middle of the train to each of them.
const HEADLIGHT_OFFSET: f64 = 0.9;
/// Metres down for each metre forward.
const HEADLIGHT_SLOPE: f64 = 0.0175;
/// The light that leaves the headlights away from their axis.
const HEADLIGHT_SPILL_INTENSITY: f32 = 1500.0;
const HEADLIGHT_SPILL_RANGE: f32 = 40.0;
const TAIL_LIGHT_INTENSITY: f32 = 10.0;
const TAIL_LIGHT_RANGE: f32 = 12.0;

// Linear colours with a luminance of 1.
const HALOGEN: Vec3 = Vec3::new(1.153, 0.980, 0.750);
const WARM_WHITE: Vec3 = Vec3::new(1.12, 0.99, 0.75);
const RED: Vec3 = Vec3::new(4.5, 0.06, 0.0);

/// Shares of the full light, from 0 by day to 1. The sun is high enough at the start of each one for
/// the change not to be seen.
#[derive(Clone, Copy, Debug)]
pub struct Darkness {
    /// Street lamps, windows and the inside of the trains: from sunset to a sun 4 degrees below the
    /// horizon.
    pub lamps: f32,
    /// What the headlights light. They are often on by day, when nobody can see it.
    // shortcut: a tunnel is not lit by the headlights by day, until a route has one.
    pub headlights: f32,
}

/// The lamps of a model, lit at night only.
#[derive(Debug, PartialEq)]
pub struct NightLamps {
    /// Numbers of materials of the model.
    pub materials: Vec<usize>,
    /// In the axes of the model.
    pub positions: Vec<Vec3>,
}

impl Darkness {
    pub fn under(direction_to_sun: Vec3) -> Self {
        let height = direction_to_sun.y;
        let share = |start: f32, end: f32| {
            let progress = ((start - height) / (start - end)).clamp(0.0, 1.0);
            progress * progress * (3.0 - 2.0 * progress)
        };
        Self {
            lamps: share(0.0, -0.07),
            headlights: share(0.1, 0.03),
        }
    }
}

/// `pose` is in the middle of the headlights, and its Z axis goes away from the train.
pub fn add_headlights(pose: &TrackPose, darkness: Darkness, lamps: &mut Vec<Lamp>) {
    if darkness.headlights <= 0.0 {
        return;
    }
    let direction = (pose.orientation * DVec3::new(0.0, -HEADLIGHT_SLOPE, 1.0)).as_vec3();
    let beams = [-HEADLIGHT_OFFSET, HEADLIGHT_OFFSET].map(|offset| Lamp {
        position: pose.position + pose.orientation * DVec3::X * offset,
        direction: direction.normalize(),
        intensity: HALOGEN * HEADLIGHT_INTENSITY * darkness.headlights,
        range: HEADLIGHT_RANGE,
        outer_cosine: 0.97,
        focus: 8.0,
    });
    lamps.extend(beams);
    lamps.push(Lamp {
        position: pose.position,
        direction: direction.normalize(),
        intensity: HALOGEN * HEADLIGHT_SPILL_INTENSITY * darkness.headlights,
        range: HEADLIGHT_SPILL_RANGE,
        outer_cosine: 0.42,
        focus: 3.0,
    });
}

/// The same pose as for the headlights.
pub fn add_tail_lights(pose: &TrackPose, darkness: Darkness, lamps: &mut Vec<Lamp>) {
    if darkness.lamps <= 0.0 {
        return;
    }
    lamps.push(Lamp {
        position: pose.position,
        direction: (pose.orientation * DVec3::Z).as_vec3(),
        intensity: RED * TAIL_LIGHT_INTENSITY * darkness.lamps,
        range: TAIL_LIGHT_RANGE,
        outer_cosine: 0.0,
        focus: 1.0,
    });
}

/// The object as it is at this time, whose lamps light what is below them.
pub fn lit_object(
    object: &ModelInstance,
    darkness: Darkness,
    lamps: &mut Vec<Lamp>,
) -> ModelInstance {
    let mut lit = object.clone();
    let Some(night_lamps) = &object.light.night_lamps else {
        return lit;
    };
    if darkness.lamps <= 0.0 {
        return lit;
    }
    lit.light.lamps = night_lamps
        .materials
        .iter()
        .map(|material| (*material, STREET_LAMP_LUMINANCE * darkness.lamps))
        .collect();
    lamps.extend(night_lamps.positions.iter().map(|position| Lamp {
        position: object.position + (object.orientation * *position).as_dvec3(),
        direction: Vec3::NEG_Y,
        intensity: WARM_WHITE * STREET_LAMP_INTENSITY * darkness.lamps,
        range: STREET_LAMP_RANGE,
        outer_cosine: 0.17,
        focus: 0.7,
    }));
    lit
}
