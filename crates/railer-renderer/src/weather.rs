//! What the weather is made of. `renderer/weather_uniforms.rs` turns it into light.

use anyhow::ensure;
use glam::DVec2;
use serde::{Deserialize, Serialize};

use crate::rain::settled_wetness;
use railer_scenery::vegetation::Air;

const LARGEST_FOG_DENSITY: f32 = 100.0;
const STRONGEST_WIND: f64 = 60.0;

/// What the player chooses from.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Weather {
    #[default]
    Clear,
    Cloudy,
    Rain,
    Fog,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WeatherConditions {
    /// Share of the sky hidden by clouds, from 0 to 1.
    pub cloud_coverage: f32,
    /// How much the fog dims the light at sea level, per kilometre. One can see 4 km away with 1,
    /// and 400 m away with 10.
    pub fog_density: f32,
    /// Where the wind goes near the ground, to the east and to the south, in metres per second.
    pub wind: DVec2,
    /// From 0 to 1, a downpour.
    #[serde(default)]
    pub rain: f32,
    /// How wet the ground is now, from 0 to 1. Slowly follows the rain.
    #[serde(default)]
    pub wetness: f32,
}

impl WeatherConditions {
    pub fn check(&self) -> anyhow::Result<()> {
        ensure!(
            (0.0..=1.0).contains(&self.cloud_coverage),
            "cloud_coverage: expected a number from 0 to 1, got {}",
            self.cloud_coverage
        );
        ensure!(
            (0.0..=LARGEST_FOG_DENSITY).contains(&self.fog_density),
            "fog_density: expected a number from 0 to {LARGEST_FOG_DENSITY}, got {}",
            self.fog_density
        );
        for (name, share) in [("rain", self.rain), ("wetness", self.wetness)] {
            ensure!(
                (0.0..=1.0).contains(&share),
                "{name}: expected a number from 0 to 1, got {share}"
            );
        }
        ensure!(
            self.wind.length() <= STRONGEST_WIND,
            "wind: expected at most {STRONGEST_WIND} m/s, got {}",
            self.wind
        );
        Ok(())
    }
}

impl Default for WeatherConditions {
    fn default() -> Self {
        Weather::default().conditions()
    }
}

impl Weather {
    pub const ALL: [Self; 4] = [Self::Clear, Self::Cloudy, Self::Rain, Self::Fog];

    pub fn title(self) -> &'static str {
        match self {
            Self::Clear => "Clear",
            Self::Cloudy => "Cloudy",
            Self::Rain => "Rain",
            Self::Fog => "Fog",
        }
    }

    pub fn conditions(self) -> WeatherConditions {
        let (cloud_coverage, fog_density, rain) = match self {
            Self::Clear => (0.1, 0.0, 0.0),
            Self::Cloudy => (0.75, 0.0, 0.0),
            Self::Rain => (1.0, 0.5, 0.6),
            Self::Fog => (0.3, 12.0, 0.0),
        };
        WeatherConditions {
            cloud_coverage,
            fog_density,
            wind: Air::default().wind,
            rain,
            wetness: settled_wetness(rain),
        }
    }
}
