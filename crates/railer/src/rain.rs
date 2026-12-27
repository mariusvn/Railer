//! What the rain does over time: how wet the world is, and the water on the windows of the cab. The
//! images are made in renderer/rain.rs.

use glam::{DVec3, Vec2};
use railer_sim::format::vehicle::{AnimationDriver, NodeMovement, VehicleFile, WindowPane};
use railer_sim::track::TrackPose;
use railer_sim::train::WIPER_PLACE_COUNT;

use crate::weather::WeatherConditions;

// Time to cover about two thirds of the way. Estimated, like the other values of this file.
const WETTING_SECONDS: f64 = 60.0;
const DRYING_SECONDS: f64 = 900.0;
/// Below it, nothing is wet any more.
const LEAST_WETNESS: f64 = 0.005;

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
#[derive(Default)]
pub struct RainMemory {
    seconds: f64,
    pub running_water: RunningWater,
}

/// Speeds in metres per second, then how far the drops went since the start.
#[derive(Clone, Copy, Debug, Default)]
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
        let windows = vehicle.cab_windows.as_ref()?;
        let (axis, sweep) = vehicle.animations.iter().find_map(|animation| {
            match (&animation.driven_by, &animation.movement) {
                (AnimationDriver::Wipers, NodeMovement::Rotation { axis, keys }) => {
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
