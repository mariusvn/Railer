//! `vehicle.ron`: shape, masses and equipment of a vehicle.

use anyhow::{Context, ensure};
use serde::Deserialize;

use super::{ContentFile, ensure_positive, from_ron};
use crate::train::VehicleShape;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VehicleFile {
    pub version: u32,
    pub name: String,
    pub empty_mass_kilograms: f64,
    pub shape: VehicleShape,
}

impl ContentFile for VehicleFile {
    const VERSION: u32 = 1;

    fn parse_version(_version: u32, text: &str) -> anyhow::Result<Self> {
        from_ron(text)
    }

    fn validate(&self) -> anyhow::Result<()> {
        ensure!(!self.name.trim().is_empty(), "name: expected some text");
        ensure_positive("empty_mass_kilograms", self.empty_mass_kilograms)?;
        self.shape.validate().context("shape")
    }
}
