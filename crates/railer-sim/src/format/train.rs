//! `train.ron`: a train folder, with its own vehicles and the trains made of them.

use std::collections::BTreeMap;

use anyhow::{Context, ensure};
use serde::Deserialize;

use super::consist::ConsistFile;
use super::vehicle::VehicleFile;
use super::{ContentFile, from_ron};

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrainFile {
    pub version: u32,
    /// Those of the folder, by name. The model of each is `<shape.model>.glb`.
    #[serde(default)]
    pub vehicles: BTreeMap<String, VehicleFile>,
    /// Their vehicles are those above, or else those of `content/vehicles`.
    pub consists: Vec<ConsistFile>,
}

impl ContentFile for TrainFile {
    const VERSION: u32 = 1;

    fn parse_version(_version: u32, text: &str) -> anyhow::Result<Self> {
        let mut file: Self = from_ron(text)?;
        for vehicle in file.vehicles.values_mut() {
            vehicle.version = VehicleFile::VERSION;
        }
        Ok(file)
    }

    fn validate(&self) -> anyhow::Result<()> {
        for (name, vehicle) in &self.vehicles {
            ensure_plain_name("vehicles", name)?;
            vehicle
                .validate()
                .and_then(|()| ensure_plain_name("shape: model", &vehicle.shape.model))
                .with_context(|| format!("vehicle {name}"))?;
        }
        ensure!(!self.consists.is_empty(), "consists: expected at least one");
        for (index, consist) in self.consists.iter().enumerate() {
            consist
                .validate()
                .and_then(|()| {
                    consist
                        .vehicles
                        .iter()
                        .try_for_each(|entry| ensure_plain_name("vehicle", &entry.vehicle))
                })
                .with_context(|| format!("consist {}", index + 1))?;
        }
        Ok(())
    }
}

/// These names become names of files: none may leave its folder.
fn ensure_plain_name(field: &str, name: &str) -> anyhow::Result<()> {
    ensure!(
        !name.is_empty()
            && name
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_'),
        "{field}: {name:?}: expected lowercase letters, digits and underscores"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::parse;

    #[test]
    fn faulty_train_folders_are_refused_with_the_faulty_field() {
        let vehicle = include_str!("../../../../content/vehicles/z27500/vehicle.ron")
            .replace("\"vehicles/z27500\"", "\"railcar\"");
        let valid_train = format!(
            "(version: 1, vehicles: {{ \"railcar\": {vehicle} }}, \
             consists: [(name: \"Two cars\", vehicles: [(vehicle: \"railcar\", count: 2)])])"
        );
        parse::<TrainFile>(&valid_train).unwrap();

        for (valid_text, faulty_text, expected_message) in [
            (
                "count: 2",
                "count: 0",
                "consist 1: vehicles, entry 1: count",
            ),
            (
                "model: \"railcar\"",
                "model: \"../railcar\"",
                "vehicle railcar: shape: model",
            ),
        ] {
            assert!(valid_train.contains(valid_text), "{valid_text}");
            let error = parse::<TrainFile>(&valid_train.replacen(valid_text, faulty_text, 1))
                .expect_err(faulty_text);
            let message = format!("{error:#}");
            assert!(message.contains(expected_message), "{message}");
        }
    }
}
