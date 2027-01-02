//! `content/routes/<route>/roads.ron`: roads written by hand, a text version of what `paving.bin`
//! holds. The file is optional.

use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};

use super::{ContentFile, ensure_finite, from_ron};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoadsFile {
    pub version: u32,
    pub roads: Vec<RoadEntry>,
    /// Car parks and yards.
    #[serde(default)]
    pub areas: Vec<PavedAreaEntry>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PavedAreaEntry {
    /// The corners, `[east, north]` in route coordinates. The first one is not repeated.
    pub points: Vec<[f64; 2]>,
    pub surface: RoadSurface,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoadEntry {
    /// `[east, north]` in route coordinates. Roads that meet share exactly the same end point.
    pub points: Vec<[f64; 2]>,
    /// In metres.
    pub width: f64,
    pub lane_count: u8,
    #[serde(default)]
    pub is_main: bool,
    pub surface: RoadSurface,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum RoadSurface {
    Asphalt,
    OldAsphalt,
    Concrete,
    PavingStones,
    Gravel,
}

impl RoadEntry {
    fn validate(&self) -> anyhow::Result<()> {
        ensure!(self.points.len() >= 2, "points: expected at least two");
        for value in self.points.iter().flatten() {
            ensure_finite("points", *value)?;
        }
        ensure!(
            (2.0..=30.0).contains(&self.width),
            "width: expected a number from 2 to 30, got {}",
            self.width
        );
        ensure!(
            (1..=8).contains(&self.lane_count),
            "lane_count: expected a number from 1 to 8, got {}",
            self.lane_count
        );
        Ok(())
    }
}

impl ContentFile for RoadsFile {
    const VERSION: u32 = 1;

    fn parse_version(_version: u32, text: &str) -> anyhow::Result<Self> {
        from_ron(text)
    }

    fn validate(&self) -> anyhow::Result<()> {
        for (index, road) in self.roads.iter().enumerate() {
            road.validate()
                .with_context(|| format!("road number {}", index + 1))?;
        }
        for (index, area) in self.areas.iter().enumerate() {
            let name = || format!("area number {}", index + 1);
            ensure!(
                area.points.len() >= 3,
                "{}: points: expected at least three",
                name()
            );
            for value in area.points.iter().flatten() {
                ensure_finite("points", *value).with_context(name)?;
            }
        }
        Ok(())
    }
}
