//! `route.ron`: name, projection, and the data sources the route was made from.

use anyhow::ensure;
use serde::Deserialize;

use super::{ContentFile, from_ron};

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteFile {
    pub version: u32,
    pub name: String,
    pub projection: Projection,
    #[serde(default)]
    pub sources: Vec<SourceCredit>,
}

/// Transverse Mercator centred on the route. Route coordinates are metres east and north of it.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Projection {
    pub central_latitude_degrees: f64,
    pub central_longitude_degrees: f64,
}

#[derive(Clone, Debug, Deserialize)]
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
        Ok(())
    }
}
