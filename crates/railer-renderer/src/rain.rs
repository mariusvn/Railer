//! What the rain does over time: how wet the world is, and the water on the windows of the cab. The
//! images are made in renderer/rain.rs.

use glam::{DVec3, Vec2};
use railer_sim::format::vehicle::{
    AnimationDriver, CabWindows, NodeMovement, VehicleFile, WindowPane,
};
use railer_sim::track::TrackPose;
use railer_sim::train::WIPER_PLACE_COUNT;
use railer_sim::world::{DRY_RAIL_ADHESION, STEP_SECONDS};
use serde::{Deserialize, Serialize};

use crate::weather::WeatherConditions;

// Time to cover about two thirds of the way. Estimated, like the other values of this file.
const WETTING_SECONDS: f64 = 60.0;
const DRYING_SECONDS: f64 = 900.0;
/// Below it, nothing is wet any more.
const LEAST_WETNESS: f64 = 0.005;

// Sources: docs/vehicles/z27500.md, section 4. Both at rest.
const RINSED_RAIL_ADHESION: f64 = 0.15;
/// The first water makes a paste with the rust and the dirt of the rails.
const GREASY_RAIL_ADHESION: f64 = 0.10;
/// A little water is enough to cover the rails.
const COVERING_WETNESS: f64 = 0.2;
/// For a downpour to wash about two thirds of the dirt away.
const RINSING_SECONDS: f64 = 300.0;

/// Of the drops that run down when the train stands still, in metres per second.
const FALLING_SPEED: f64 = 0.06;
/// Those of the drops that a very strong air flow pulls.
const FASTEST_CLIMB: f64 = 0.6;
const FASTEST_DRIFT: f64 = 0.8;
/// Speeds of the train at which the air pulls them half as fast.
const CLIMB_TRAIN_SPEED: f64 = 44.0;
const DRIFT_TRAIN_SPEED: f64 = 20.0;
/// Of the drops in the air, in metres per second.
const RAIN_FALL_SPEED: f64 = 7.5;

/// What goes on from one image to the next.
#[derive(Clone, Copy, Default, Deserialize, Serialize)]
pub struct RainMemory {
    seconds: f64,
    pub running_water: RunningWater,
}

/// The top of the rails. Advances with the simulation, and not with the images like the rest: the same
/// weather always gives the same grip.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct RailSurface {
    rain: f32,
    wetness: f32,
    /// From 0, rinsed, to 1.
    dirt: f64,
}

/// Speeds in metres per second, then how far the drops went since the start.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct RunningWater {
    /// Up the windscreen, negative when they fall.
    pub climb_speed: f64,
    pub climb_distance: f64,
    /// On the side windows, towards the rear and down.
    pub drift_speed: f64,
    pub fall_speed: f64,
    pub side_distance: f64,
}

/// A window of the cab, in the axes of the leading body. The sides are in metres.
#[derive(Clone, Copy, Debug)]
pub struct Pane {
    pub corner: DVec3,
    pub across: DVec3,
    pub up: DVec3,
}

/// Seen along the axis of the wiper: how it goes over the windscreen, in metres from its pivot.
#[derive(Clone, Copy, Debug)]
pub struct WiperPath {
    /// Corner of the windscreen, then one metre along each of its sides.
    pub corner: Vec2,
    pub across: Vec2,
    pub up: Vec2,
    /// Parked, the end that is nearest to the pivot first.
    pub blade: [Vec2; 2],
    /// Radians, up to the other side.
    pub sweep: f32,
}

/// Does not change during a trip.
#[derive(Clone, Copy, Debug)]
pub struct CabGlass {
    /// The windscreen, then the side windows.
    pub panes: [Pane; 3],
    pub wiper: WiperPath,
}

/// For one image.
#[derive(Clone, Debug)]
pub struct WetCab {
    /// The leading one.
    pub body: TrackPose,
    pub glass: CabGlass,
    /// Middle of the edge of the desk, in the axes of the body.
    pub desk_edge: Option<DVec3>,
    pub running_water: RunningWater,
    pub seconds_since_wiped: [f64; WIPER_PLACE_COUNT],
}

impl RainMemory {
    /// `seconds` is the simulated time, which starts again with each trip.
    pub fn follow(&mut self, weather: &mut WeatherConditions, seconds: f64, train_speed: f64) {
        let elapsed = (seconds - self.seconds).max(0.0);
        self.seconds = seconds;
        weather.wetness = wetness_after(weather.rain, weather.wetness, elapsed);

        // In reverse, the windscreen is sheltered from the wind.
        let squared_speed = train_speed.max(0.0).powi(2);
        let pull = |half_speed: f64| squared_speed / (squared_speed + half_speed.powi(2));
        let (climb, drift) = (pull(CLIMB_TRAIN_SPEED), pull(DRIFT_TRAIN_SPEED));
        let water = &mut self.running_water;
        water.climb_speed = FASTEST_CLIMB * climb - FALLING_SPEED * (1.0 - climb);
        water.climb_distance += water.climb_speed * elapsed;
        water.drift_speed = FASTEST_DRIFT * drift;
        water.fall_speed = FALLING_SPEED;
        water.side_distance += water.drift_speed.hypot(water.fall_speed) * elapsed;
    }
}

impl RailSurface {
    /// The wetter the ground already is, the longer the rain has rinsed the rails.
    pub fn new(weather: &WeatherConditions) -> Self {
        Self {
            rain: weather.rain,
            wetness: weather.wetness,
            dirt: 1.0 - f64::from(weather.wetness),
        }
    }

    pub fn change_rain(&mut self, rain: f32) {
        self.rain = rain;
    }

    /// Runs once per simulation step.
    // shortcut: dry rails do not get dirty again, until a trip lasts for days.
    pub fn step(&mut self) {
        self.wetness = wetness_after(self.rain, self.wetness, STEP_SECONDS);
        self.dirt *= 1.0 - f64::from(self.rain) * STEP_SECONDS / RINSING_SECONDS;
    }

    /// At rest, for `World::rail_adhesion`.
    pub fn adhesion(&self) -> f64 {
        let covered_share = (f64::from(self.wetness) / COVERING_WETNESS).min(1.0);
        let wet_adhesion =
            RINSED_RAIL_ADHESION + (GREASY_RAIL_ADHESION - RINSED_RAIL_ADHESION) * self.dirt;
        DRY_RAIL_ADHESION + (wet_adhesion - DRY_RAIL_ADHESION) * covered_share
    }
}

/// After hours of the same rain.
pub fn settled_wetness(rain: f32) -> f32 {
    (-4.0 * rain).exp_m1() / (-4.0_f32).exp_m1()
}

fn wetness_after(rain: f32, wetness: f32, elapsed_seconds: f64) -> f32 {
    let target = f64::from(settled_wetness(rain));
    let wetness = f64::from(wetness);
    let is_drying = target < wetness;
    let duration = if is_drying {
        DRYING_SECONDS
    } else {
        WETTING_SECONDS
    };
    let result = target + (wetness - target) * (-elapsed_seconds / duration).exp();
    if is_drying && result < LEAST_WETNESS {
        0.0
    } else {
        result as f32
    }
}

impl CabGlass {
    /// Nothing for a vehicle that does not describe its windows, or has no moving wiper.
    pub fn of(vehicle: &VehicleFile) -> Option<Self> {
        Self::of_windows(
            vehicle,
            vehicle.cab_windows.as_ref()?,
            &AnimationDriver::Wipers,
        )
    }

    /// Those of `rear_cab_windows`, turned to the axes of a driver who looks towards the rear.
    pub fn of_rear(vehicle: &VehicleFile) -> Option<Self> {
        let mut glass = Self::of_windows(
            vehicle,
            vehicle.rear_cab_windows.as_ref()?,
            &AnimationDriver::RearWipers,
        )?;
        // The wiper is described within its pane: it turns with it.
        let turned = |side: DVec3| DVec3::new(-side.x, side.y, -side.z);
        glass.panes = glass.panes.map(|pane| Pane {
            corner: turned(pane.corner),
            across: turned(pane.across),
            up: turned(pane.up),
        });
        Some(glass)
    }

    fn of_windows(
        vehicle: &VehicleFile,
        windows: &CabWindows,
        wipers: &AnimationDriver,
    ) -> Option<Self> {
        let (axis, sweep) = vehicle.animations.iter().find_map(|animation| {
            match (&animation.driven_by, &animation.movement) {
                (driver, NodeMovement::Rotation { axis, keys }) if driver == wipers => {
                    let sweep_degrees = keys.last()?.1 - keys.first()?.1;
                    Some((DVec3::from(*axis).normalize(), sweep_degrees.to_radians()))
                }
                _ => None,
            }
        })?;
        let pane = |pane: &WindowPane| Pane {
            corner: pane.corner.into(),
            across: pane.across.into(),
            up: pane.up.into(),
        };
        let [first_side, second_side] = &windows.side_windows;
        let windscreen = pane(&windows.windscreen);

        // Turns with the wiper from the first direction to the second one.
        let first_direction = axis.any_orthonormal_vector();
        let second_direction = axis.cross(first_direction);
        let seen = |offset: DVec3| {
            Vec2::new(
                offset.dot(first_direction) as f32,
                offset.dot(second_direction) as f32,
            )
        };
        let pivot = DVec3::from(windows.wiper.pivot);
        Some(Self {
            panes: [windscreen, pane(first_side), pane(second_side)],
            wiper: WiperPath {
                corner: seen(windscreen.corner - pivot),
                across: seen(windscreen.across.normalize()),
                up: seen(windscreen.up.normalize()),
                blade: windows
                    .wiper
                    .blade
                    .map(|end| seen(DVec3::from(end) - pivot)),
                sweep: sweep as f32,
            },
        })
    }
}

/// Of the falling drops, in world axes.
pub fn rain_velocity(weather: &WeatherConditions) -> DVec3 {
    DVec3::new(weather.wind.x, -RAIN_FALL_SPEED, weather.wind.y)
}

#[cfg(test)]
mod tests {
    use glam::DQuat;
    use railer_sim::format::parse;

    use super::*;

    #[test]
    fn the_ground_gets_wet_and_dries_the_same_at_any_frame_rate() {
        let run = |rain, wetness, step: f64, seconds: f64| {
            let steps = (seconds / step).round() as usize;
            (0..steps).fold(wetness, |wetness, _| wetness_after(rain, wetness, step))
        };
        let wet = run(0.6, 0.0, 0.01, 120.0);
        assert!(wet > 0.6 && wet < settled_wetness(0.6), "{wet}");
        assert!((run(0.6, 0.0, 1.0, 120.0) - wet).abs() < 0.01);
        let drying = run(0.0, wet, 1.0, 300.0);
        assert!(drying > 0.4 && drying < wet, "{drying}");
        assert_eq!(run(0.0, wet, 10.0, 10_000.0), 0.0);
        // Nothing moves once it has rained for long: the image stays the same.
        assert!((run(0.6, settled_wetness(0.6), 1.0, 600.0) - settled_wetness(0.6)).abs() < 0.001);
        assert_eq!(settled_wetness(0.0), 0.0);
    }

    #[test]
    fn rails_are_worst_in_the_first_minutes_of_rain() {
        let mut rails = RailSurface::new(&WeatherConditions {
            rain: 0.0,
            wetness: 0.0,
            ..Default::default()
        });
        let mut adhesion_after = |rain, minutes: f64| {
            rails.change_rain(rain);
            for _ in 0..(minutes * 60.0 / STEP_SECONDS) as usize {
                rails.step();
            }
            rails.adhesion()
        };
        assert_eq!(adhesion_after(0.0, 10.0), DRY_RAIL_ADHESION);
        let first_minutes = adhesion_after(0.6, 2.0);
        assert!((0.10..0.12).contains(&first_minutes), "{first_minutes}");
        let later = adhesion_after(0.6, 40.0);
        assert!((0.145..=0.15).contains(&later), "{later}");
        assert_eq!(adhesion_after(0.0, 120.0), DRY_RAIL_ADHESION);
    }

    /// The place given to the shader must be the one where the animation puts the blade.
    #[test]
    fn the_wiper_path_follows_the_animated_blade() {
        let file: VehicleFile =
            parse(include_str!("../../../content/vehicles/z27500/vehicle.ron")).unwrap();
        let glass = CabGlass::of(&file).unwrap();
        let WiperPath { blade, sweep, .. } = glass.wiper;
        let windows = file.cab_windows.as_ref().unwrap();
        let pivot = DVec3::from(windows.wiper.pivot);
        let windscreen = glass.panes[0];
        let (across, up) = (windscreen.across.normalize(), windscreen.up.normalize());
        // Of the Z 27500: from the right half of the windscreen to the left one.
        let axis = DVec3::new(0.0, 0.47, 0.88).normalize();
        for share in [0.0, 0.25, 0.5, 1.0] {
            let turn = DQuat::from_axis_angle(axis, f64::from(sweep) * share);
            for (parked, end) in blade.into_iter().zip(windows.wiper.blade) {
                let place = pivot + turn * (DVec3::from(end) - pivot);
                // Along the axis of the wiper, onto the windscreen.
                let normal = across.cross(up);
                let on_glass =
                    place + axis * (windscreen.corner - place).dot(normal) / axis.dot(normal);
                assert!(on_glass.distance(place) < 0.08, "{place}");
                let from_corner = on_glass - windscreen.corner;
                let seen = glass.wiper.corner
                    + glass.wiper.across * from_corner.dot(across) as f32
                    + glass.wiper.up * from_corner.dot(up) as f32;
                let angle = parked.perp_dot(seen).atan2(parked.dot(seen));
                assert!((seen.length() - parked.length()).abs() < 0.001);
                assert!((angle / sweep - share as f32).abs() < 0.001, "{share}");
            }
        }
    }
}
