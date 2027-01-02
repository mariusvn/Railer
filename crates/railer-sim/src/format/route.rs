//! `route.ron`: name, projection, and the data sources the route was made from.

use anyhow::ensure;
use serde::{Deserialize, Serialize};

use super::{ContentFile, from_ron};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RouteFile {
    pub version: u32,
    pub name: String,
    pub projection: Projection,
    /// Of the standard time, in winter: 1 in France.
    #[serde(default)]
    pub utc_offset_hours: f64,
    /// Clocks go forward one hour in summer.
    #[serde(default)]
    pub has_summer_time: bool,
    /// Of the overhead line, over every track. 0 when the route has none.
    #[serde(default = "default_line_voltage_volts")]
    pub line_voltage_volts: f64,
    /// Metres. Of the squares that the track and the scenery are cut into, see [`super::squares`].
    /// Missing when the route is short enough to stay whole.
    #[serde(default)]
    pub square_side: Option<u32>,
    #[serde(default)]
    pub sources: Vec<SourceCredit>,
}

/// The ground is made of tiles of 1 km, and a square holds whole ones.
const TILE_SIDE: u32 = 1000;

pub fn default_line_voltage_volts() -> f64 {
    1500.0
}

/// Transverse Mercator centred on the route. Route coordinates are metres east and north of it.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Projection {
    pub central_latitude_degrees: f64,
    pub central_longitude_degrees: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SourceCredit {
    pub name: String,
    pub address: String,
    pub licence: String,
    pub attribution: String,
}

impl ContentFile for RouteFile {
    const VERSION: u32 = 1;

    fn parse_version(_version: u32, text: &str) -> anyhow::Result<Self> {
        from_ron(text)
    }

    fn validate(&self) -> anyhow::Result<()> {
        ensure!(!self.name.trim().is_empty(), "name: expected some text");
        let Projection {
            central_latitude_degrees,
            central_longitude_degrees,
        } = self.projection;
        ensure!(
            central_latitude_degrees.abs() < 90.0,
            "projection.central_latitude_degrees: expected a number between -90 and 90, got {central_latitude_degrees}"
        );
        ensure!(
            central_longitude_degrees.abs() <= 180.0,
            "projection.central_longitude_degrees: expected a number from -180 to 180, got {central_longitude_degrees}"
        );
        ensure!(
            (-12.0..=14.0).contains(&self.utc_offset_hours),
            "utc_offset_hours: expected a number from -12 to 14, got {}",
            self.utc_offset_hours
        );
        ensure!(
            self.line_voltage_volts.is_finite() && self.line_voltage_volts >= 0.0,
            "line_voltage_volts: expected a number from 0, got {}",
            self.line_voltage_volts
        );
        if let Some(side) = self.square_side {
            ensure!(
                side > 0 && side.is_multiple_of(TILE_SIDE),
                "square_side: expected a multiple of {TILE_SIDE}, got {side}"
            );
        }
        Ok(())
    }
}
