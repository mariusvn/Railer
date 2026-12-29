//! What the shaders know of the weather. Must match shaders/common.wgsl and weather_model.wgsl.

use bytemuck::{Pod, Zeroable};
use glam::{DVec2, DVec3, Vec2, Vec3};

use crate::weather::WeatherConditions;
use railer_scenery::vegetation::Air;

/// Metres. The size of the largest clouds, and the unit of the map of the clouds.
const CLOUD_CELL_SIZE: f64 = 2000.0;
/// The map repeats after this many cells.
const CLOUD_MAP_CELLS: f64 = 64.0;
/// The wind is stronger at the height of the clouds.
const CLOUD_WIND_FACTOR: f64 = 3.0;
/// How far the noise of the map goes from its average of 0.5: scale of a logistic distribution.
const CLOUD_NOISE_SPREAD: f32 = 0.0735;
/// Above the noise, which goes from 0 to 1.
const NO_CLOUD_THRESHOLD: f32 = 2.0;
/// Metres to climb for a fog about a third as dense.
const FOG_SCALE_HEIGHT: f32 = 150.0;
/// Share of the light that a layer sends back, for each unit of optical depth: the droplets mostly
/// scatter forwards.
const DIFFUSION_LOSS: f32 = 0.1125;
/// Sine of the lowest sun whose path through the fog is computed.
const LOWEST_SUN_SINE: f32 = 0.05;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct WeatherUniforms {
    cloud_position: Vec2,
    cloud_threshold: f32,
    fog_extinction: f32,
    direct_sun_share: f32,
    diffused_sun_share: f32,
    sky_share: f32,
    hidden_sky_share: f32,
}

impl WeatherUniforms {
    pub const NONE: Self = Self {
        cloud_position: Vec2::ZERO,
        cloud_threshold: NO_CLOUD_THRESHOLD,
        fog_extinction: 0.0,
        direct_sun_share: 1.0,
        diffused_sun_share: 0.0,
        sky_share: 1.0,
        hidden_sky_share: 0.0,
    };

    pub fn new(
        weather: &WeatherConditions,
        air: &Air,
        camera_position: DVec3,
        direction_to_sun: Vec3,
    ) -> Self {
        let coverage = weather.cloud_coverage;
        let cloud_travel = air.wind * air.seconds * CLOUD_WIND_FACTOR;
        let map_position =
            (DVec2::new(camera_position.x, camera_position.z) - cloud_travel) / CLOUD_CELL_SIZE;
        let through_clouds = diffuse_transmission(10.0 + 50.0 * coverage * coverage);

        let fog_extinction = weather.fog_density * 0.001;
        let camera_height = camera_position.y.max(0.0) as f32;
        let fog_depth =
            fog_extinction * FOG_SCALE_HEIGHT * (-camera_height / FOG_SCALE_HEIGHT).exp();
        let through_fog = diffuse_transmission(fog_depth);
        let straight_through_fog = (-fog_depth / direction_to_sun.y.max(LOWEST_SUN_SINE)).exp();

        let clear = 1.0 - coverage;
        Self {
            cloud_position: map_position
                .rem_euclid(DVec2::splat(CLOUD_MAP_CELLS))
                .as_vec2(),
            cloud_threshold: cloud_threshold(coverage),
            fog_extinction,
            direct_sun_share: clear * straight_through_fog,
            diffused_sun_share: direction_to_sun.y.max(0.0)
                * (coverage * through_clouds * through_fog
                    + clear * (through_fog - straight_through_fog).max(0.0)),
            sky_share: (clear + coverage * through_clouds) * through_fog,
            hidden_sky_share: 1.0 - clear * (-fog_depth).exp(),
        }
    }
}

/// The noise is above it over the wanted share of the sky.
fn cloud_threshold(coverage: f32) -> f32 {
    if coverage <= 0.0 {
        return NO_CLOUD_THRESHOLD;
    }
    let coverage = coverage.min(0.999);
    0.5 + CLOUD_NOISE_SPREAD * ((1.0 - coverage) / coverage).ln()
}

/// Share of the light that comes out below a layer, in any direction.
fn diffuse_transmission(optical_depth: f32) -> f32 {
    1.0 / (1.0 + DIFFUSION_LOSS * optical_depth)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_weather_never_creates_light_and_none_changes_nothing() {
        let sun = Vec3::new(0.6, 0.8, 0.0);
        let camera = DVec3::new(700_000.0, 20.0, -4_800_000.0);
        let light = |cloud_coverage, fog_density| {
            let weather = WeatherConditions {
                cloud_coverage,
                fog_density,
                ..WeatherConditions::default()
            };
            WeatherUniforms::new(&weather, &Air::default(), camera, sun)
        };
        let none = light(0.0, 0.0);
        let expected = WeatherUniforms {
            cloud_position: none.cloud_position,
            ..WeatherUniforms::NONE
        };
        assert_eq!(none, expected);

        for coverage in [0.0, 0.1, 0.5, 1.0] {
            for density in [0.0, 1.0, 100.0] {
                let light = light(coverage, density);
                let received = light.direct_sun_share * sun.y + light.diffused_sun_share;
                assert!((0.0..=sun.y).contains(&received), "{light:?}");
                assert!((0.0..=1.0).contains(&light.sky_share), "{light:?}");
            }
        }
    }
}
