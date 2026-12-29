//! What is lit when the night comes, and how strongly.

use glam::{DVec3, Vec3};
use railer_sim::track::TrackPose;

use crate::scene::{Lamp, ModelInstance};
use crate::vehicle_animation::Saloon;

/// In cd/m2, of the glass of a street lamp.
const STREET_LAMP_LUMINANCE: f32 = 2500.0;
/// In candelas. About 10 lux under the lamp, as in a small station.
const STREET_LAMP_INTENSITY: f32 = 260.0;
const STREET_LAMP_RANGE: f32 = 25.0;
/// In candelas, for each of the two lower headlights, on their axis.
const HEADLIGHT_INTENSITY: f32 = 60_000.0;
const HEADLIGHT_RANGE: f32 = 400.0;
/// Metres from the middle of the train to each of them.
const HEADLIGHT_OFFSET: f64 = 0.9;
/// Metres down for each metre forward.
const HEADLIGHT_SLOPE: f64 = 0.0175;
/// The light that leaves the headlights away from their axis.
const HEADLIGHT_SPILL_INTENSITY: f32 = 1500.0;
const HEADLIGHT_SPILL_RANGE: f32 = 40.0;
/// In cd/m2, of the ceiling lights of the passengers: when it is dark around the train, then by day,
/// when the eyes are used to the sun.
const SALOON_LUMINANCE: f32 = 5000.0;
const SALOON_DAY_LUMINANCE: f32 = 500.0;
/// Lux, in the cars.
const INTERIOR_ILLUMINANCE: f32 = 200.0;
/// The same two in the middle of the night. Much less than the real ones: a single exposure has to show
/// both the saloon and the platform.
const SALOON_NIGHT_LUMINANCE: f32 = 60.0;
const INTERIOR_NIGHT_ILLUMINANCE: f32 = 15.0;
/// In candelas, of the light that leaves the windows, for each of the lamps that stand for them: two
/// on each side of a car.
const WINDOW_INTENSITY: f32 = 30.0;
const WINDOW_RANGE: f32 = 8.0;
/// Metres from the middle of a saloon.
const WINDOW_OFFSET: f64 = 1.35;
const WINDOW_HEIGHT: f64 = 0.2;
const TAIL_LIGHT_INTENSITY: f32 = 10.0;
const TAIL_LIGHT_RANGE: f32 = 12.0;
/// In candelas, of the small lamp of each dial of the cab: at dusk, then in the middle of the night. The
/// second one gives about 3 lux.
const DIAL_LAMP_INTENSITY: f32 = 4.0;
const DIAL_LAMP_NIGHT_INTENSITY: f32 = 0.4;
/// Added in a dark place by day.
const DIAL_LAMP_DAY_INTENSITY: f32 = 45.0;
/// Metres, from the dial towards the driver.
const DIAL_LAMP_DISTANCE: f64 = 0.12;
const DIAL_LAMP_RANGE: f32 = 0.2;
/// In cd/m2 and in candelas, of the lamps of a covered place by day: there are far more of them than in
/// a small station, and they must be seen against the daylight.
const COVERED_LAMP_LUMINANCE: f32 = 8000.0;
const COVERED_LAMP_INTENSITY: f32 = 1500.0;
/// Share of the sky above from which the lamps of a train are useful by day.
const DARK_SKY_OPENNESS: f32 = 0.1;
/// Lamps closer than this are the same one.
const LEAST_DIAL_SPACING: f64 = 0.05;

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
    pub headlights: f32,
    /// How much the eyes are used to the night: later than the lamps, from a sun 3 degrees below the
    /// horizon to 12 degrees. See `dimmed`.
    pub depth: f32,
    /// Part of `lamps` that is due to a dark place by day, when the eyes are used to more light.
    pub by_day: f32,
}

/// The lamps of the passengers of a car.
#[derive(Clone, Copy)]
pub struct SaloonLight {
    /// In cd/m2, of the ceiling lights.
    pub luminance: f32,
    /// Lux that everything inside receives.
    pub illuminance: f32,
}

impl SaloonLight {
    /// `sky_openness` goes from 0, deep in a tunnel, to 1.
    pub fn new(is_powered: bool, darkness: Darkness, sky_openness: f32) -> Self {
        if !is_powered {
            return Self {
                luminance: 0.0,
                illuminance: 0.0,
            };
        }
        let share = darkness.lamps.max(1.0 - sky_openness);
        let luminance = darkness.dimmed(SALOON_LUMINANCE, SALOON_NIGHT_LUMINANCE);
        Self {
            luminance: SALOON_DAY_LUMINANCE + (luminance - SALOON_DAY_LUMINANCE) * share,
            illuminance: darkness.dimmed(INTERIOR_ILLUMINANCE, INTERIOR_NIGHT_ILLUMINANCE) * share,
        }
    }
}

/// The lamps of a model, lit at night.
#[derive(Debug, PartialEq)]
pub struct NightLamps {
    /// Numbers of materials of the model.
    pub materials: Vec<usize>,
    /// In the axes of the model.
    pub positions: Vec<Vec3>,
    /// By day too, as under the slab of a station.
    pub are_always_lit: bool,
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
            depth: share(-0.05, -0.2),
            by_day: 0.0,
        }
    }

    /// The same around a place, where the roof of a station or a tunnel can hide the sky by day.
    /// `sky_openness` goes from 0 to 1.
    pub fn around(self, sky_openness: f32) -> Self {
        let share = (1.0 - sky_openness / DARK_SKY_OPENNESS).max(0.0);
        Self {
            lamps: self.lamps.max(share),
            headlights: self.headlights.max(share),
            by_day: (share - self.lamps).max(0.0),
            ..self
        }
    }

    /// From the value for the dusk to the one for the night, by equal ratios.
    pub fn dimmed(self, at_dusk: f32, at_night: f32) -> f32 {
        at_dusk * (at_night / at_dusk).powf(self.depth)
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

/// What the windows of a lit car give to the platform and to the ground beside it.
// shortcut: nothing by day in a tunnel, where the walls get the light of the headlights only.
pub fn add_window_lights(saloon: &Saloon, darkness: Darkness, lamps: &mut Vec<Lamp>) {
    if darkness.lamps <= 0.0 {
        return;
    }
    let pose = &saloon.pose;
    for side in [-1.0, 1.0] {
        // Outwards and down, and nothing straight down: the floor is in the way.
        let direction = pose.orientation * DVec3::new(0.8 * side, -0.6, 0.0);
        lamps.extend([-0.5, 0.5].map(|share| {
            let place = DVec3::new(
                WINDOW_OFFSET * side,
                WINDOW_HEIGHT,
                saloon.half_length * share,
            );
            Lamp {
                position: pose.position + pose.orientation * place,
                direction: direction.as_vec3(),
                intensity: WARM_WHITE * WINDOW_INTENSITY * darkness.lamps,
                range: WINDOW_RANGE,
                outer_cosine: 0.6,
                focus: 0.7,
            }
        }));
    }
}

/// Around the dials of the cab, given by the middle of their needles. `eye` is that of the driver.
pub fn add_dial_lamps(
    dials: impl Iterator<Item = DVec3>,
    eye: DVec3,
    darkness: Darkness,
    lamps: &mut Vec<Lamp>,
) {
    if darkness.lamps <= 0.0 {
        return;
    }
    let intensity = (darkness.dimmed(DIAL_LAMP_INTENSITY, DIAL_LAMP_NIGHT_INTENSITY)
        + DIAL_LAMP_DAY_INTENSITY * darkness.by_day)
        * darkness.lamps;
    let first = lamps.len();
    for dial in dials {
        let toward_eye = (eye - dial).normalize();
        let position = dial + toward_eye * DIAL_LAMP_DISTANCE;
        // Two needles of the same dial.
        if lamps[first..]
            .iter()
            .any(|lamp| lamp.position.distance(position) < LEAST_DIAL_SPACING)
        {
            continue;
        }
        lamps.push(Lamp {
            position,
            direction: -toward_eye.as_vec3(),
            intensity: WARM_WHITE * intensity,
            range: DIAL_LAMP_RANGE,
            outer_cosine: 0.2,
            focus: 0.5,
        });
    }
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
    let share = if night_lamps.are_always_lit {
        1.0
    } else {
        darkness.lamps
    };
    if share <= 0.0 {
        return lit;
    }
    let (luminance, intensity) = if night_lamps.are_always_lit {
        (
            darkness.dimmed(COVERED_LAMP_LUMINANCE, STREET_LAMP_LUMINANCE),
            darkness.dimmed(COVERED_LAMP_INTENSITY, STREET_LAMP_INTENSITY),
        )
    } else {
        (STREET_LAMP_LUMINANCE, STREET_LAMP_INTENSITY)
    };
    lit.light.lamps = night_lamps
        .materials
        .iter()
        .map(|material| (*material, luminance * share))
        .collect();
    lamps.extend(night_lamps.positions.iter().map(|position| Lamp {
        position: object.position + (object.orientation * *position).as_dvec3(),
        direction: Vec3::NEG_Y,
        intensity: WARM_WHITE * intensity * share,
        range: STREET_LAMP_RANGE,
        outer_cosine: 0.17,
        focus: 0.7,
    }));
    lit
}
