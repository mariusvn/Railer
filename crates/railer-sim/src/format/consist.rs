//! `consists/<name>.ron`: the vehicles of a train, from its front to its rear.

use anyhow::ensure;
use serde::Deserialize;

use super::{ContentFile, from_ron};
use crate::goods::Goods;

const LARGEST_VEHICLE_COUNT: u32 = 200;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConsistFile {
    /// Left out inside `train.ron`.
    #[serde(default)]
    pub version: u32,
    pub name: String,
    pub vehicles: Vec<ConsistEntry>,
}

/// Identical vehicles in a row.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConsistEntry {
    /// Folder of `content/vehicles`.
    pub vehicle: String,
    #[serde(default = "one")]
    pub count: u32,
    /// Among the `loads` of the vehicle. Empty without it.
    #[serde(default)]
    pub goods: Option<Goods>,
}

fn one() -> u32 {
    1
}

impl ConsistFile {
    /// One name per vehicle.
    pub fn vehicle_names(&self) -> impl Iterator<Item = &str> {
        self.vehicles
            .iter()
            .flat_map(|entry| (0..entry.count).map(|_| entry.vehicle.as_str()))
    }

    /// What each vehicle carries, in the same order.
    pub fn goods(&self) -> impl Iterator<Item = Option<Goods>> {
        self.vehicles
            .iter()
            .flat_map(|entry| (0..entry.count).map(|_| entry.goods))
    }
}

impl ContentFile for ConsistFile {
    const VERSION: u32 = 1;

    fn parse_version(_version: u32, text: &str) -> anyhow::Result<Self> {
        from_ron(text)
    }

    fn validate(&self) -> anyhow::Result<()> {
        ensure!(!self.name.trim().is_empty(), "name: expected some text");
        let mut vehicle_count = 0_u32;
        for (index, entry) in self.vehicles.iter().enumerate() {
            ensure!(
                (1..=LARGEST_VEHICLE_COUNT).contains(&entry.count),
                "vehicles, entry {}: count: expected a number from 1 to {LARGEST_VEHICLE_COUNT}, got {}",
                index + 1,
                entry.count
            );
            vehicle_count = vehicle_count.saturating_add(entry.count);
        }
        ensure!(
            (1..=LARGEST_VEHICLE_COUNT).contains(&vehicle_count),
            "vehicles: expected from 1 to {LARGEST_VEHICLE_COUNT} vehicles, got {vehicle_count}"
        );
        Ok(())
    }
}
