//! Changes of the imported ground made by the author, in `scenery.ron`: shapes with a list of effects on
//! the heights, on the materials and on what stands there. See `docs/TERRAIN_LAYERS.md`.
//!
//! The first layer of the list wins over the next ones, and so does the first effect of a layer.

use std::collections::HashSet;

use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};

use super::scenery::SceneryId;
use super::{ensure_finite, ensure_not_negative, ensure_positive};

/// Metres. Far more than any real use, so that a mistake does not touch the whole route.
const LARGEST_LENGTH: f64 = 10_000.0;
const LARGEST_HEIGHT: f64 = 10_000.0;
const LARGEST_WIDTH_SHARE: f64 = 100.0;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct TerrainGroupId(pub u32);

/// Layers that follow each other in the list, and are shown, moved and copied together.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TerrainGroup {
    pub id: TerrainGroupId,
    pub name: String,
    #[serde(default = "yes")]
    pub is_visible: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TerrainLayer {
    pub id: SceneryId,
    pub name: String,
    #[serde(default = "yes")]
    pub is_visible: bool,
    #[serde(default)]
    pub group: Option<TerrainGroupId>,
    pub shape: TerrainShape,
    #[serde(default)]
    pub effects: Vec<TerrainEffect>,
}

/// Positions are east and north.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum TerrainShape {
    Rectangle(TerrainBox),
    Ellipse(TerrainBox),
    Polygon {
        points: Vec<[f64; 2]>,
        #[serde(default)]
        is_curved: bool,
    },
    /// A smooth curve through its points, in height too.
    Path {
        points: Vec<PathPoint>,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TerrainBox {
    pub centre: [f64; 2],
    /// From west to east, before it is turned.
    pub width: f64,
    /// From south to north, before it is turned.
    pub length: f64,
    /// Clockwise from north.
    #[serde(default)]
    pub heading_degrees: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PathPoint {
    pub position: [f64; 2],
    /// The commands of the editor put it on the ground when it is missing.
    #[serde(default)]
    pub height: Option<f64>,
    /// Multiplies the width of every effect there.
    #[serde(default = "one")]
    pub width_share: f64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TerrainEffect {
    #[serde(default = "yes")]
    pub is_enabled: bool,
    /// Metres. Along a path, the whole width. For any other shape, what is added around it, negative
    /// to stay inside.
    #[serde(default)]
    pub size: f64,
    /// Metres beyond that size over which the effect disappears.
    #[serde(default)]
    pub fade: f64,
    #[serde(default)]
    pub fade_shape: FadeShape,
    /// How irregular the edge is, from 0 to 100.
    #[serde(default)]
    pub unevenness_percent: u8,
    #[serde(default = "full_strength")]
    pub strength_percent: u8,
    pub kind: TerrainEffectKind,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FadeShape {
    #[default]
    Smooth,
    Straight,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum TerrainEffectKind {
    Height {
        change: HeightChange,
        #[serde(default)]
        earth: EarthMoved,
        /// Applied after the earthworks of the track, except right under the ballast.
        #[serde(default)]
        over_track: bool,
    },
    Paint {
        material: GroundMaterial,
        #[serde(default)]
        covers_roads: bool,
    },
    /// Hides what stands there. Fade, unevenness and strength do not count.
    Clear { kinds: Vec<ClearedKind> },
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum HeightChange {
    /// Up when positive.
    RaiseBy { metres: f64 },
    /// In route coordinates.
    FlattenAt { height: f64 },
    /// Only for a path: takes the height of its curve.
    FollowPath,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EarthMoved {
    #[default]
    FillAndDig,
    OnlyFill,
    OnlyDig,
}

/// In the order of the shader of the terrain, from `DRY_GRASS`.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GroundMaterial {
    DryGrass,
    GarrigueSoil,
    Limestone,
    Sand,
    SaltMarsh,
    FieldSoil,
    Gravel,
    Asphalt,
    OldAsphalt,
    ConcreteSlabs,
    PavingStones,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ClearedKind {
    Grass,
    Plants,
    Buildings,
    Objects,
    Roads,
}

fn yes() -> bool {
    true
}

fn one() -> f64 {
    1.0
}

fn full_strength() -> u8 {
    100
}

impl TerrainShape {
    pub fn is_path(&self) -> bool {
        matches!(self, Self::Path { .. })
    }

    fn validate(&self) -> anyhow::Result<()> {
        match self {
            Self::Rectangle(area) | Self::Ellipse(area) => {
                ensure_position("centre", area.centre)?;
                ensure_length("width", area.width)
                    .and_then(|()| ensure_positive("width", area.width))?;
                ensure_length("length", area.length)
                    .and_then(|()| ensure_positive("length", area.length))?;
                ensure_finite("heading_degrees", area.heading_degrees)
            }
            Self::Polygon { points, .. } => {
                ensure!(
                    points.len() >= 3,
                    "points: expected 3 corners or more, got {}",
                    points.len()
                );
                points
                    .iter()
                    .try_for_each(|&point| ensure_position("points", point))
            }
            Self::Path { points } => {
                ensure!(
                    points.len() >= 2,
                    "points: expected 2 or more, got {}",
                    points.len()
                );
                for point in points {
                    ensure_position("points", point.position)?;
                    ensure!(
                        point.width_share > 0.0 && point.width_share <= LARGEST_WIDTH_SHARE,
                        "width_share: expected a number above 0, up to {LARGEST_WIDTH_SHARE}, got {}",
                        point.width_share
                    );
                    if let Some(height) = point.height {
                        ensure_height("height", height)?;
                    }
                }
                Ok(())
            }
        }
    }
}

impl TerrainLayer {
    pub(super) fn validate(&self) -> anyhow::Result<()> {
        self.shape.validate().context("shape")?;
        for (index, effect) in self.effects.iter().enumerate() {
            self.validate_effect(effect)
                .with_context(|| format!("effect {index}"))?;
        }
        Ok(())
    }

    fn validate_effect(&self, effect: &TerrainEffect) -> anyhow::Result<()> {
        ensure_length("size", effect.size)?;
        if self.shape.is_path() {
            ensure_positive("size", effect.size)?;
        }
        ensure_length("fade", effect.fade)?;
        ensure_not_negative("fade", effect.fade)?;
        for (name, percent) in [
            ("unevenness_percent", effect.unevenness_percent),
            ("strength_percent", effect.strength_percent),
        ] {
            ensure!(
                percent <= 100,
                "{name}: expected a number up to 100, got {percent}"
            );
        }
        match &effect.kind {
            TerrainEffectKind::Height { change, .. } => match *change {
                HeightChange::RaiseBy { metres } => ensure_height("metres", metres),
                HeightChange::FlattenAt { height } => ensure_height("height", height),
                HeightChange::FollowPath => {
                    let TerrainShape::Path { points } = &self.shape else {
                        anyhow::bail!("change: only a path can be followed");
                    };
                    ensure!(
                        points.iter().all(|point| point.height.is_some()),
                        "change: every point of a path that is followed needs a height"
                    );
                    Ok(())
                }
            },
            TerrainEffectKind::Paint { .. } | TerrainEffectKind::Clear { .. } => Ok(()),
        }
    }
}

/// Groups exist, are not used twice, and their layers follow each other.
pub(super) fn validate_groups<'a>(
    groups: &[TerrainGroup],
    layers: impl IntoIterator<Item = &'a TerrainLayer>,
) -> anyhow::Result<()> {
    let mut known = HashSet::new();
    for group in groups {
        ensure!(
            known.insert(group.id),
            "terrain group {}: this id is used twice",
            group.id.0
        );
    }
    let mut finished = HashSet::new();
    let mut current = None;
    for layer in layers {
        if layer.group == current {
            continue;
        }
        finished.extend(current);
        current = layer.group;
        if let Some(group) = current {
            ensure!(
                known.contains(&group),
                "terrain layer {}: group {} does not exist",
                layer.id.0,
                group.0
            );
            ensure!(
                !finished.contains(&group),
                "terrain layer {}: the layers of group {} must follow each other",
                layer.id.0,
                group.0
            );
        }
    }
    Ok(())
}

fn ensure_position(name: &str, position: [f64; 2]) -> anyhow::Result<()> {
    position
        .iter()
        .try_for_each(|&coordinate| ensure_finite(name, coordinate))
}

fn ensure_length(name: &str, value: f64) -> anyhow::Result<()> {
    ensure!(
        value.abs() <= LARGEST_LENGTH,
        "{name}: expected at most {LARGEST_LENGTH} m, got {value}"
    );
    Ok(())
}

fn ensure_height(name: &str, value: f64) -> anyhow::Result<()> {
    ensure!(
        value.abs() <= LARGEST_HEIGHT,
        "{name}: expected at most {LARGEST_HEIGHT} m, got {value}"
    );
    Ok(())
}
