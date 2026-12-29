//! `editor.ron`: what the editor remembers about a route, and that the game never reads.

use std::collections::BTreeMap;

use anyhow::ensure;
use railer_sim::format::ContentFile;
use ron::extensions::Extensions;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Workspace {
    pub version: u32,
    /// The data itself stays in the download cache.
    #[serde(default)]
    pub import: Option<ImportRequest>,
    /// Those left as they are by default are missing.
    #[serde(default)]
    pub layers: BTreeMap<String, LayerDisplay>,
}

/// Tracks, buildings and other features come from the box around two points, with a margin. The
/// terrain comes from what surrounds the tracks of this box, and is less and less detailed.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ImportRequest {
    /// File of `content/sources`, without its extension.
    pub source_file: String,
    /// Latitude and longitude, in degrees.
    pub first_point: [f64; 2],
    pub second_point: [f64; 2],
    #[serde(default = "default_margin")]
    pub margin_metres: f64,
    /// Up to this distance from the track, the ground and the photos are detailed.
    #[serde(default = "default_corridor")]
    pub corridor_metres: f64,
    /// Up to this distance from the track, there is terrain and water.
    #[serde(default = "default_horizon")]
    pub horizon_metres: f64,
    /// Identifiers of the chosen sources. Every source of the file when absent.
    #[serde(default)]
    pub sources: Option<Vec<String>>,
}

impl ImportRequest {
    /// This request with the sources of a later one, when both are about the same area.
    pub fn completed_by(&self, later: &Self) -> Option<Self> {
        let mut completed = later.clone();
        completed.sources.clone_from(&self.sources);
        if completed != *self {
            return None;
        }
        completed.sources = match (&self.sources, &later.sources) {
            (Some(known), Some(new)) => {
                let is_new = |id: &&String| !known.contains(id);
                Some(
                    known
                        .iter()
                        .chain(new.iter().filter(is_new))
                        .cloned()
                        .collect(),
                )
            }
            _ => None,
        };
        Some(completed)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LayerDisplay {
    pub is_visible: bool,
    pub opacity_percent: u8,
}

fn default_margin() -> f64 {
    1000.0
}

fn default_corridor() -> f64 {
    1000.0
}

/// Around Sète: the Thau lagoon, the Gardiole and Mont Saint-Clair, and the sea as far as it is seen
/// from a train.
fn default_horizon() -> f64 {
    15_000.0
}

impl Default for LayerDisplay {
    fn default() -> Self {
        Self {
            is_visible: true,
            opacity_percent: 100,
        }
    }
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            version: Self::VERSION,
            import: None,
            layers: BTreeMap::new(),
        }
    }
}

impl Workspace {
    pub fn display(&self, layer: &str) -> LayerDisplay {
        self.layers.get(layer).copied().unwrap_or_default()
    }
}

impl ContentFile for Workspace {
    const VERSION: u32 = 1;

    fn parse_version(_version: u32, text: &str) -> anyhow::Result<Self> {
        ron::Options::default()
            .with_default_extension(Extensions::IMPLICIT_SOME | Extensions::UNWRAP_VARIANT_NEWTYPES)
            .from_str(text)
            .map_err(|error| anyhow::anyhow!("line {}: {}", error.span.start.line, error.code))
    }

    fn validate(&self) -> anyhow::Result<()> {
        for (name, display) in &self.layers {
            display
                .validate()
                .map_err(|error| error.context(format!("layer {name}")))?;
        }
        Ok(())
    }
}

impl LayerDisplay {
    pub fn validate(self) -> anyhow::Result<()> {
        ensure!(
            self.opacity_percent <= 100,
            "opacity_percent: expected a number from 0 to 100, got {}",
            self.opacity_percent
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_import_of_the_same_area_adds_its_sources() {
        let request = |margin_metres, sources: &[&str]| ImportRequest {
            source_file: "france".to_owned(),
            first_point: [43.5, 3.8],
            second_point: [43.4, 3.7],
            margin_metres,
            corridor_metres: 1000.0,
            horizon_metres: 15_000.0,
            sources: Some(sources.iter().map(|&id| id.to_owned()).collect()),
        };
        let first = request(600.0, &["tracks", "ground"]);
        assert_eq!(
            first.completed_by(&request(600.0, &["ground", "plants"])),
            Some(request(600.0, &["tracks", "ground", "plants"]))
        );
        assert_eq!(first.completed_by(&request(900.0, &["plants"])), None);
    }
}
