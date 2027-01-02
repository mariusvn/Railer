//! `scenery.ron`: what stands around the track. Objects, generated buildings, vegetation, catenary.
//!
//! Positions are `[east, north]` in route coordinates. Outlines do not repeat their first point.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};

use super::shared_list::SharedList;
use super::squares::SquareId;
use super::structure::{GENERATED_FOLDER, Structure};
use super::terrain_layers::{TerrainGroup, TerrainLayer, validate_groups};
use super::track::{SegmentId, TrackFile};
use super::{ContentFile, ensure_finite, ensure_not_negative, ensure_positive, from_ron};

const DISTANCE_TOLERANCE: f64 = 0.001;
const STEEPEST_SLOPE_DEGREES: f64 = 80.0;

/// Unique in the file, whatever the kind of the element.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct SceneryId(pub u32);

/// Elements are shared with the undo steps of the editor, which only copies the ones it changes.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SceneryFile {
    pub version: u32,
    #[serde(default)]
    pub earthworks: Earthworks,
    #[serde(default)]
    pub objects: Vec<Arc<PlacedObject>>,
    #[serde(default)]
    pub buildings: SharedList<GeneratedBuilding>,
    /// Buildings that are not in this file, because the author did not touch them since their
    /// import. Absent once they are loaded, see [`super::imported_scenery`].
    #[serde(default)]
    pub imported_buildings: Option<ImportedFile>,
    /// Features the author removed, so that a new import does not bring them back.
    #[serde(default)]
    pub deleted_features: Vec<SourceReference>,
    #[serde(default)]
    pub vegetation: SharedList<VegetationArea>,
    /// The same as `imported_buildings`, for areas of vegetation.
    #[serde(default)]
    pub imported_vegetation: Option<ImportedFile>,
    #[serde(default)]
    pub catenary: Vec<CatenaryRange>,
    /// The first one is on top.
    #[serde(default)]
    pub terrain_layers: Vec<Arc<TerrainLayer>>,
    #[serde(default)]
    pub terrain_groups: Vec<TerrainGroup>,
    /// What could not be read of the content packs of the squares, in the order of
    /// `imported_scenery::PACK_FILES`. Each square keeps it in its own file.
    #[serde(skip)]
    pub missing_imports: BTreeMap<SquareId, [Option<ImportedFile>; 2]>,
}

/// A file of the content pack that goes with a scenery.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ImportedFile {
    pub count: usize,
    pub fingerprint: u64,
}

/// How the terrain follows the rails, on the whole route.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Earthworks {
    /// Above the horizontal.
    pub slope_degrees: f64,
    /// Flat ground beside the ballast, in metres.
    pub shoulder: f64,
    /// Thickness, in metres.
    pub ballast: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PlacedObject {
    pub id: SceneryId,
    /// Folder of `content-packs`, such as `structures/frontignan_station`. Only a name, starting with
    /// `generated/`, for a structure.
    pub model: String,
    pub position: [f64; 2],
    pub height: ObjectHeight,
    /// Clockwise from north.
    pub heading_degrees: f64,
    /// Even where a terrain layer clears the objects.
    #[serde(default)]
    pub is_always_shown: bool,
    /// Its shape, when it is computed instead of read from a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structure: Option<Arc<Structure>>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub enum ObjectHeight {
    /// Follows the terrain, this many metres above it.
    AboveGround { metres: f64 },
    /// In route coordinates.
    Absolute { metres: f64 },
}

/// Drawn from its footprint and its height.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedBuilding {
    pub id: SceneryId,
    pub footprint: Vec<[f64; 2]>,
    #[serde(default)]
    pub holes: Vec<Vec<[f64; 2]>>,
    /// Above the ground.
    pub height: f64,
    /// Absent when drawn by hand.
    #[serde(default)]
    pub source: Option<SourceReference>,
    /// Changed by the author since it was imported: a new import leaves it alone.
    #[serde(default)]
    pub is_edited: bool,
    /// As written in the source, such as `Résidentiel`.
    #[serde(default)]
    pub usage: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SourceReference {
    /// Identifier of the source in its file.
    pub source: String,
    /// Identifier of the feature in the source.
    pub feature: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VegetationArea {
    pub id: SceneryId,
    pub outline: Vec<[f64; 2]>,
    /// Clearings, where the area plants nothing.
    #[serde(default)]
    pub holes: Vec<Vec<[f64; 2]>>,
    /// Kinds of plants, mixed evenly.
    pub plants: Vec<String>,
    pub plants_per_hectare: f64,
    /// Absent when drawn by hand.
    #[serde(default)]
    pub source: Option<SourceReference>,
    /// Changed by the author since it was imported: a new import leaves it alone.
    #[serde(default)]
    pub is_edited: bool,
    /// Where imported areas overlap, only the one with the highest priority is planted.
    #[serde(default)]
    pub priority: u8,
}

/// What can come from a source, and be imported again.
pub trait ImportedElement: Clone {
    fn id(&self) -> SceneryId;
    fn set_id(&mut self, id: SceneryId);
    /// Absent when drawn by hand.
    fn source(&self) -> Option<&SourceReference>;
    fn is_edited(&self) -> bool;
    fn outline(&self) -> &[[f64; 2]];
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CatenaryRange {
    pub id: SceneryId,
    pub segment: SegmentId,
    pub start_distance: f64,
    pub end_distance: f64,
    pub masts: MastKind,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MastKind {
    Concrete,
    SteelPortal,
}

impl Default for Earthworks {
    fn default() -> Self {
        Self {
            slope_degrees: 34.0,
            shoulder: 1.2,
            ballast: 0.35,
        }
    }
}

impl SceneryFile {
    pub fn empty() -> Self {
        Self {
            version: Self::VERSION,
            ..Self::default()
        }
    }

    /// The few first: most searches end before the buildings.
    pub fn ids(&self) -> impl Iterator<Item = SceneryId> {
        let vegetation = self.vegetation.iter().map(|area| area.id);
        let buildings = self.buildings.iter().map(|building| building.id);
        self.other_ids().chain(vegetation).chain(buildings)
    }

    /// Without the buildings and the vegetation, which can be hundreds of thousands.
    fn other_ids(&self) -> impl Iterator<Item = SceneryId> {
        let objects = self.objects.iter().map(|object| object.id);
        let catenary = self.catenary.iter().map(|range| range.id);
        let terrain = self.terrain_layers.iter().map(|layer| layer.id);
        objects.chain(catenary).chain(terrain)
    }

    /// `validate` for a change of a valid scenery: only what changed is checked again, since going
    /// through hundreds of thousands of buildings at each step of a drag would be felt.
    pub fn validate_change_of(&self, valid: &Self) -> anyhow::Result<()> {
        self.validate_other_elements()?;
        let [old_buildings, new_buildings] = changed_parts(&valid.buildings, &self.buildings);
        let [old_areas, new_areas] = changed_parts(&valid.vegetation, &self.vegetation);
        validate_buildings(new_buildings)?;
        validate_vegetation(new_areas)?;
        let changed_ids = |buildings: &[Arc<GeneratedBuilding>], areas: &[Arc<VegetationArea>]| {
            let buildings = buildings.iter().map(|building| building.id);
            let areas = areas.iter().map(|area| area.id);
            buildings.chain(areas).collect::<Vec<_>>()
        };
        let new_ids = changed_ids(new_buildings, new_areas);
        if self.other_ids().eq(valid.other_ids())
            && changed_ids(old_buildings, old_areas) == new_ids
        {
            return Ok(());
        }
        // The others were already unique.
        let candidates: HashSet<SceneryId> = self.other_ids().chain(new_ids).collect();
        let mut known_ids = HashSet::new();
        for id in self.ids().filter(|id| candidates.contains(id)) {
            ensure_new_id(known_ids.insert(id), id)?;
        }
        Ok(())
    }

    /// Everything but the buildings, the vegetation and the ids.
    fn validate_other_elements(&self) -> anyhow::Result<()> {
        self.earthworks.validate().context("earthworks")?;
        let mut generated = HashSet::new();
        for object in &self.objects {
            object
                .validate()
                .with_context(|| format!("object {}", object.id.0))?;
            ensure!(
                object.structure.is_none() || generated.insert(&object.model),
                "object {}: another structure is also named {}",
                object.id.0,
                object.model
            );
        }
        for range in &self.catenary {
            ensure_not_negative("start_distance", range.start_distance)
                .and_then(|()| ensure_finite("end_distance", range.end_distance))
                .with_context(|| format!("catenary {}", range.id.0))?;
            ensure!(
                range.start_distance < range.end_distance,
                "catenary {}: end_distance: expected a number above start_distance",
                range.id.0
            );
        }
        for layer in &self.terrain_layers {
            layer
                .validate()
                .with_context(|| format!("terrain layer {}", layer.id.0))?;
        }
        validate_groups(
            &self.terrain_groups,
            self.terrain_layers.iter().map(Arc::as_ref),
        )
    }

    /// Catenary is attached to segments, which are in another file.
    pub fn validate_on(&self, track: &TrackFile) -> anyhow::Result<()> {
        if self.catenary.is_empty() {
            return Ok(());
        }
        let segment_lengths: HashMap<SegmentId, f64> = track
            .segments
            .iter()
            .map(|segment| (segment.id, segment.length()))
            .collect();
        for range in &self.catenary {
            let SceneryId(id) = range.id;
            let length = segment_lengths.get(&range.segment).with_context(|| {
                format!("catenary {id}: segment {} does not exist", range.segment.0)
            })?;
            ensure!(
                range.end_distance <= length + DISTANCE_TOLERANCE,
                "catenary {id}: end_distance: expected at most {length}, the length of the segment, got {}",
                range.end_distance
            );
        }
        Ok(())
    }
}

impl ContentFile for SceneryFile {
    const VERSION: u32 = 1;

    fn parse_version(_version: u32, text: &str) -> anyhow::Result<Self> {
        from_ron(text)
    }

    fn validate(&self) -> anyhow::Result<()> {
        self.validate_other_elements()?;
        validate_buildings(&self.buildings)?;
        validate_vegetation(&self.vegetation)?;
        let mut known_ids = HashSet::new();
        for id in self.ids() {
            ensure_new_id(known_ids.insert(id), id)?;
        }
        Ok(())
    }
}

impl Earthworks {
    fn validate(&self) -> anyhow::Result<()> {
        ensure!(
            self.slope_degrees > 0.0 && self.slope_degrees <= STEEPEST_SLOPE_DEGREES,
            "slope_degrees: expected a number above 0, up to {STEEPEST_SLOPE_DEGREES}, got {}",
            self.slope_degrees
        );
        ensure_not_negative("shoulder", self.shoulder)?;
        ensure_not_negative("ballast", self.ballast)
    }
}

impl PlacedObject {
    fn validate(&self) -> anyhow::Result<()> {
        // It becomes a path: a route from a stranger must not reach other folders.
        let is_model_name = self.model.split('/').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        });
        ensure!(
            is_model_name,
            "model: expected folder names in lowercase letters, digits and underscores, separated by /, got {:?}",
            self.model
        );
        ensure!(
            self.structure.is_some() == self.model.starts_with(GENERATED_FOLDER),
            "model: {GENERATED_FOLDER} is for the objects with a structure, and only them, got {:?}",
            self.model
        );
        if let Some(structure) = &self.structure {
            ensure!(
                self.model.ends_with(structure.model_ending()),
                "model: expected a name ending with {} for this structure, got {:?}",
                structure.model_ending(),
                self.model
            );
            structure.validate().context("structure")?;
        }
        let (ObjectHeight::AboveGround { metres } | ObjectHeight::Absolute { metres }) =
            self.height;
        ensure_finite("height.metres", metres)?;
        ensure_finite("heading_degrees", self.heading_degrees)?;
        ensure_finite_points("position", &[self.position])
    }
}

impl GeneratedBuilding {
    pub(super) fn validate(&self) -> anyhow::Result<()> {
        ensure_positive("height", self.height)?;
        ensure_outline("footprint", &self.footprint)?;
        for hole in &self.holes {
            ensure_outline("holes", hole)?;
        }
        Ok(())
    }
}

impl VegetationArea {
    pub(super) fn validate(&self) -> anyhow::Result<()> {
        ensure_outline("outline", &self.outline)?;
        for hole in &self.holes {
            ensure_outline("holes", hole)?;
        }
        ensure_positive("plants_per_hectare", self.plants_per_hectare)?;
        ensure!(
            !self.plants.is_empty() && self.plants.iter().all(|plant| !plant.trim().is_empty()),
            "plants: expected at least one kind"
        );
        Ok(())
    }
}

impl ImportedElement for GeneratedBuilding {
    fn id(&self) -> SceneryId {
        self.id
    }

    fn set_id(&mut self, id: SceneryId) {
        self.id = id;
    }

    fn source(&self) -> Option<&SourceReference> {
        self.source.as_ref()
    }

    fn is_edited(&self) -> bool {
        self.is_edited
    }

    fn outline(&self) -> &[[f64; 2]] {
        &self.footprint
    }
}

impl ImportedElement for VegetationArea {
    fn id(&self) -> SceneryId {
        self.id
    }

    fn set_id(&mut self, id: SceneryId) {
        self.id = id;
    }

    fn source(&self) -> Option<&SourceReference> {
        self.source.as_ref()
    }

    fn is_edited(&self) -> bool {
        self.is_edited
    }

    fn outline(&self) -> &[[f64; 2]] {
        &self.outline
    }
}

fn ensure_new_id(is_new: bool, id: SceneryId) -> anyhow::Result<()> {
    ensure!(is_new, "element {}: this id is used twice", id.0);
    Ok(())
}

fn validate_buildings(buildings: &[Arc<GeneratedBuilding>]) -> anyhow::Result<()> {
    buildings.iter().try_for_each(|building| {
        building
            .validate()
            .with_context(|| format!("building {}", building.id.0))
    })
}

fn validate_vegetation(areas: &[Arc<VegetationArea>]) -> anyhow::Result<()> {
    areas.iter().try_for_each(|area| {
        area.validate()
            .with_context(|| format!("vegetation {}", area.id.0))
    })
}

/// What is left of both lists without the elements that they share at their start and at their end.
pub fn changed_parts<'a, T>(old: &'a [Arc<T>], new: &'a [Arc<T>]) -> [&'a [Arc<T>]; 2] {
    if std::ptr::eq(old, new) {
        return [&[], &[]];
    }
    let is_same = |(first, second): &(&Arc<T>, &Arc<T>)| Arc::ptr_eq(first, second);
    let start = old.iter().zip(new).take_while(is_same).count();
    let (old, new) = (&old[start..], &new[start..]);
    let end = old.iter().rev().zip(new.iter().rev());
    let end = end.take_while(is_same).count();
    [&old[..old.len() - end], &new[..new.len() - end]]
}

fn ensure_outline(name: &str, points: &[[f64; 2]]) -> anyhow::Result<()> {
    ensure!(
        points.len() >= 3,
        "{name}: expected 3 corners or more, got {}",
        points.len()
    );
    ensure_finite_points(name, points)
}

fn ensure_finite_points(name: &str, points: &[[f64; 2]]) -> anyhow::Result<()> {
    for &coordinate in points.iter().flatten() {
        ensure_finite(name, coordinate)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::parse;

    #[test]
    fn faulty_scenery_is_refused_with_the_faulty_field() {
        const VALID: &str = r#"(
            version: 1,
            objects: [(
                id: 1,
                model: "structures/lamp_post",
                position: (10, 20),
                height: AboveGround(metres: 0),
                heading_degrees: 90,
            )],
            buildings: [(
                id: 2,
                footprint: [(0, 0), (10, 0), (10, 8)],
                height: 6.5,
                source: (source: "ign_buildings", feature: "BATIMENT1"),
            )],
            vegetation: [(
                id: 3,
                outline: [(0, 0), (50, 0), (50, 50)],
                plants: ["reed"],
                plants_per_hectare: 260,
            )],
            catenary: [(id: 4, segment: 1, start_distance: 0, end_distance: 80, masts: concrete)],
            terrain_layers: [
                (
                    id: 5,
                    name: "Plot",
                    group: Some(1),
                    shape: rectangle(centre: (0, 0), width: 20, length: 30),
                    effects: [(size: 2, fade: 3, kind: paint(material: gravel))],
                ),
                (
                    id: 6,
                    name: "Hill",
                    shape: ellipse(centre: (50, 0), width: 40, length: 25),
                    effects: [(kind: height(change: raise_by(metres: 12)))],
                ),
                (
                    id: 7,
                    name: "Yard",
                    shape: polygon(points: [(0, 40), (30, 40), (30, 70)], is_curved: true),
                    effects: [(strength_percent: 80, kind: clear(kinds: [grass, plants]))],
                ),
                (
                    id: 8,
                    name: "Lane",
                    shape: path(points: [(position: (0, 90), height: Some(4)), (position: (40, 95), height: Some(6))]),
                    effects: [(size: 4, kind: height(change: follow_path, earth: only_fill))],
                ),
            ],
            terrain_groups: [(id: 1, name: "Station")],
        )"#;
        let scenery: SceneryFile = parse(VALID).unwrap();
        assert_eq!(scenery.earthworks, Earthworks::default());
        assert_eq!(
            scenery.buildings[0].source.as_ref().unwrap().feature,
            "BATIMENT1"
        );

        for (valid_text, faulty_text, expected_message) in [
            ("structures/lamp_post", "../lamp_post", "object 1: model"),
            ("height: 6.5", "height: 0", "building 2: height"),
            ("(50, 0), (50, 50)", "(50, 0)", "vegetation 3: outline"),
            ("end_distance: 80", "end_distance: 0", "catenary 4"),
            ("id: 4", "id: 3", "element 3"),
            ("width: 20", "width: 0", "terrain layer 5: shape: width"),
            ("fade: 3", "fade: -1", "terrain layer 5: effect 0: fade"),
            ("group: Some(1)", "group: Some(2)", "group 2 does not exist"),
            ("length: 25", "length: -1", "terrain layer 6: shape: length"),
            (
                "(30, 40), (30, 70)",
                "(30, 40)",
                "terrain layer 7: shape: points",
            ),
            (
                "strength_percent: 80",
                "strength_percent: 101",
                "strength_percent",
            ),
            ("size: 4", "size: 0", "terrain layer 8: effect 0: size"),
            (
                "height: Some(6)",
                "height: None",
                "terrain layer 8: effect 0: change",
            ),
        ] {
            assert!(VALID.contains(valid_text), "{valid_text}");
            let error = parse::<SceneryFile>(&VALID.replacen(valid_text, faulty_text, 1))
                .expect_err(faulty_text);
            let message = format!("{error:#}");
            assert!(message.contains(expected_message), "{message}");
        }
    }
}
