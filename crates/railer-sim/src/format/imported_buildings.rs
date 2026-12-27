//! `content-packs/routes/<route>/buildings.bin`: the imported buildings that the author did not
//! touch. There are thousands of them and they can be imported again, so they stay out of git.
//!
//! `RLBD`, then the version on 4 bytes, little-endian, then only whole numbers, in groups of 7 bits
//! from the lowest, with the sign in the lowest bit:
//! - the number of texts (sources and usages), then each one: its length and its bytes;
//! - the number of buildings, then for each one: what its id adds to the previous one, its source,
//!   its usage (0 without one, or 1 more than its text), its feature as a text, its height, and its
//!   number of rings. A ring is its number of corners, then what each corner adds to the previous
//!   one, east then north. The first ring is the footprint, the others are its holes.
//!
//! Lengths are in centimetres.

use std::collections::HashSet;
use std::sync::Arc;

use anyhow::{Context, bail, ensure};

use super::scenery::{
    GeneratedBuilding, ImportedBuildings, SceneryFile, SceneryId, SourceReference,
};

pub const BUILDINGS_FILE: &str = "buildings.bin";
const SIGNATURE: [u8; 4] = *b"RLBD";
const VERSION: u32 = 1;
const UNITS_PER_METRE: f64 = 100.0;
/// Whole numbers are exact in `f64` far beyond.
const LARGEST_LENGTH: f64 = 1e12;

/// To what the file can hold. Imported buildings go through it.
pub fn rounded_length(metres: f64) -> f64 {
    // Adding 0 turns -0 into 0.
    (metres * UNITS_PER_METRE).round() / UNITS_PER_METRE + 0.0
}

fn in_units(metres: f64) -> i64 {
    (metres * UNITS_PER_METRE).round() as i64
}

fn is_exact(metres: f64) -> bool {
    metres.abs() < LARGEST_LENGTH && rounded_length(metres) == metres
}

/// The others stay in the scenery file: nothing is ever lost.
fn can_be_moved_out(building: &GeneratedBuilding) -> bool {
    let rings = std::iter::once(&building.footprint).chain(&building.holes);
    building.source.is_some()
        && !building.is_edited
        && is_exact(building.height)
        && rings.flatten().flatten().all(|length| is_exact(*length))
}

/// The scenery to write in `scenery.ron`, and the content of the file of buildings. Without the
/// latter, that file must be left as it is: its buildings could not be loaded.
pub fn split(scenery: &SceneryFile) -> (SceneryFile, Option<Vec<u8>>) {
    let (moved, kept): (Vec<_>, Vec<_>) = scenery
        .buildings
        .iter()
        .cloned()
        .partition(|building| can_be_moved_out(building));
    if moved.is_empty() && scenery.imported_buildings.is_some() {
        return (scenery.clone(), None);
    }
    let bytes = encode(&moved);
    let file = SceneryFile {
        buildings: kept,
        imported_buildings: (!moved.is_empty()).then(|| ImportedBuildings {
            count: moved.len(),
            fingerprint: fingerprint(&bytes),
        }),
        ..scenery.clone()
    };
    (file, Some(bytes))
}

/// Puts back what `split` took out. The route stays usable without its buildings: the error then
/// says what is missing.
pub fn merge(scenery: &mut SceneryFile, bytes: Option<&[u8]>) -> anyhow::Result<()> {
    let expected = scenery.imported_buildings;
    let Some(bytes) = bytes else {
        return match expected {
            Some(ImportedBuildings { count, .. }) => bail!(
                "{count} imported buildings are missing, because {BUILDINGS_FILE} is not in the content pack of the route: import the buildings again to get them back"
            ),
            None => Ok(()),
        };
    };
    let mut buildings = decode(bytes).with_context(|| {
        format!("{BUILDINGS_FILE}: the imported buildings cannot be read, import them again")
    })?;
    let is_of_this_save =
        expected.is_some_and(|expected| expected.fingerprint == fingerprint(bytes));
    if !is_of_this_save {
        // The scenery file comes from elsewhere: it knows better what the author changed.
        let deleted: HashSet<&SourceReference> = scenery.deleted_features.iter().collect();
        let kept_ids: HashSet<SceneryId> = scenery.ids().collect();
        buildings.retain(|building| {
            !kept_ids.contains(&building.id)
                && !building
                    .source
                    .as_ref()
                    .is_some_and(|source| deleted.contains(source))
        });
    }
    if !buildings.is_empty() {
        scenery
            .buildings
            .extend(buildings.into_iter().map(Arc::new));
        scenery.buildings.sort_by_key(|building| building.id);
    }
    scenery.imported_buildings = None;
    Ok(())
}

/// FNV-1a: the same with every version of the game.
fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn encode(buildings: &[Arc<GeneratedBuilding>]) -> Vec<u8> {
    let mut texts: Vec<&str> = Vec::new();
    let mut content = Vec::new();
    write_number(&mut content, buildings.len() as i64);
    let mut previous_id = 0;
    for building in buildings {
        let (source, feature) = building
            .source
            .as_ref()
            .map_or(("", ""), |source| (&source.source, &source.feature));
        let id = i64::from(building.id.0);
        write_number(&mut content, id - previous_id);
        previous_id = id;
        write_number(&mut content, index_in(&mut texts, source));
        let usage = building.usage.as_deref();
        write_number(
            &mut content,
            usage.map_or(0, |usage| index_in(&mut texts, usage) + 1),
        );
        write_text(&mut content, feature);
        write_number(&mut content, in_units(building.height));
        write_number(&mut content, 1 + building.holes.len() as i64);
        for ring in std::iter::once(&building.footprint).chain(&building.holes) {
            write_number(&mut content, ring.len() as i64);
            let mut previous = [0; 2];
            for corner in ring {
                let corner = corner.map(in_units);
                write_number(&mut content, corner[0] - previous[0]);
                write_number(&mut content, corner[1] - previous[1]);
                previous = corner;
            }
        }
    }

    let mut bytes = Vec::with_capacity(content.len() + 1024);
    bytes.extend(SIGNATURE);
    bytes.extend(VERSION.to_le_bytes());
    write_number(&mut bytes, texts.len() as i64);
    for text in texts {
        write_text(&mut bytes, text);
    }
    bytes.extend(content);
    bytes
}

/// Adds the text when it is new.
fn index_in<'a>(texts: &mut Vec<&'a str>, text: &'a str) -> i64 {
    let known = texts.iter().position(|known| *known == text);
    let index = known.unwrap_or_else(|| {
        texts.push(text);
        texts.len() - 1
    });
    index as i64
}

fn write_number(bytes: &mut Vec<u8>, number: i64) {
    let mut rest = ((number << 1) ^ (number >> 63)) as u64;
    while rest >= 0x80 {
        bytes.push(rest as u8 | 0x80);
        rest >>= 7;
    }
    bytes.push(rest as u8);
}

fn write_text(bytes: &mut Vec<u8>, text: &str) {
    write_number(bytes, text.len() as i64);
    bytes.extend(text.as_bytes());
}

/// What is left to read.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn number(&mut self) -> anyhow::Result<i64> {
        let mut value = 0_u64;
        for shift in (0..64).step_by(7) {
            let (&byte, rest) = self.0.split_first().context("the file is cut")?;
            self.0 = rest;
            value |= u64::from(byte & 0x7f) << shift;
            if byte < 0x80 {
                return Ok((value >> 1) as i64 ^ -((value & 1) as i64));
            }
        }
        bail!("expected a number of at most 64 bits")
    }

    /// Of things that take one byte or more each, so that a wrong number is noticed at once.
    fn count(&mut self) -> anyhow::Result<usize> {
        let count = usize::try_from(self.number()?).context("expected a number above 0")?;
        ensure!(count <= self.0.len(), "the file is cut");
        Ok(count)
    }

    fn text(&mut self) -> anyhow::Result<&'a str> {
        let length = self.count()?;
        let (text, rest) = self.0.split_at(length);
        self.0 = rest;
        std::str::from_utf8(text).context("expected text in UTF-8")
    }

    fn length(&mut self) -> anyhow::Result<f64> {
        Ok(self.number()? as f64 / UNITS_PER_METRE)
    }

    fn ring(&mut self) -> anyhow::Result<Vec<[f64; 2]>> {
        let corner_count = self.count()?;
        let mut corner = [0_i64; 2];
        (0..corner_count)
            .map(|_| {
                for coordinate in &mut corner {
                    *coordinate = coordinate.wrapping_add(self.number()?);
                }
                anyhow::Ok(corner.map(|coordinate| coordinate as f64 / UNITS_PER_METRE))
            })
            .collect()
    }
}

fn decode(bytes: &[u8]) -> anyhow::Result<Vec<GeneratedBuilding>> {
    let content = bytes
        .strip_prefix(&SIGNATURE)
        .context("this is not a file of buildings")?;
    let (version, content) = content
        .split_first_chunk::<4>()
        .context("the file is cut")?;
    let version = u32::from_le_bytes(*version);
    ensure!(
        version == VERSION,
        "version: this game reads version {VERSION}, got {version}"
    );
    let mut reader = Reader(content);
    let text_count = reader.count()?;
    let texts: Vec<&str> = (0..text_count)
        .map(|_| reader.text())
        .collect::<anyhow::Result<_>>()?;
    let text_at = |index: i64| {
        usize::try_from(index)
            .ok()
            .and_then(|index| texts.get(index))
            .map(|text| (*text).to_owned())
            .context("a text does not exist")
    };
    let building_count = reader.count()?;
    let mut buildings = Vec::with_capacity(building_count);
    let mut id = 0_i64;
    for _ in 0..building_count {
        id = id.wrapping_add(reader.number()?);
        let source = text_at(reader.number()?)?;
        let usage = match reader.number()? {
            0 => None,
            index => Some(text_at(index - 1)?),
        };
        let feature = reader.text()?.to_owned();
        let height = reader.length()?;
        let ring_count = reader.count()?;
        ensure!(ring_count > 0, "a building without a footprint");
        let building = GeneratedBuilding {
            id: SceneryId(u32::try_from(id).context("expected an id of at most 32 bits")?),
            height,
            footprint: reader.ring()?,
            holes: (1..ring_count)
                .map(|_| reader.ring())
                .collect::<anyhow::Result<_>>()?,
            source: Some(SourceReference { source, feature }),
            is_edited: false,
            usage,
        };
        building
            .validate()
            .with_context(|| format!("building {id}"))?;
        buildings.push(building);
    }
    ensure!(reader.0.is_empty(), "there is more than expected");
    Ok(buildings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::ContentFile;

    fn building(id: u32, usage: Option<&str>) -> GeneratedBuilding {
        let offset = -1234.56 + f64::from(id);
        GeneratedBuilding {
            id: SceneryId(id),
            footprint: [[offset, 8.07], [12.3, 0.29], [30.0, -99.99], [5.55, 40.1]]
                .map(|corner| corner.map(rounded_length))
                .to_vec(),
            holes: vec![vec![[1.0, 2.0], [3.0, 2.0], [3.0, 4.01]]],
            height: 6.3,
            source: Some(SourceReference {
                source: "ign_buildings".to_owned(),
                feature: format!("BATIMENT{id}"),
            }),
            is_edited: false,
            usage: usage.map(str::to_owned),
        }
    }

    fn scenery() -> SceneryFile {
        let edited = GeneratedBuilding {
            is_edited: true,
            ..building(3, None)
        };
        let drawn_by_hand = GeneratedBuilding {
            source: None,
            ..building(9, None)
        };
        // More precise than the file.
        let old = GeneratedBuilding {
            height: 4.123_456,
            ..building(5, None)
        };
        SceneryFile {
            buildings: [
                building(1, Some("Résidentiel")),
                edited,
                building(4, None),
                old,
                building(7, Some("Résidentiel")),
                drawn_by_hand,
            ]
            .map(Arc::new)
            .to_vec(),
            ..SceneryFile::empty()
        }
    }

    fn text(scenery: &SceneryFile) -> String {
        format!("{scenery:?}")
    }

    fn ids(buildings: &[Arc<GeneratedBuilding>]) -> Vec<u32> {
        buildings.iter().map(|building| building.id.0).collect()
    }

    #[test]
    fn buildings_come_back_identical_from_both_files() {
        let whole = scenery();
        let (mut file, bytes) = split(&whole);
        assert_eq!(ids(&file.buildings), [3, 5, 9]);
        assert_eq!(file.imported_buildings.unwrap().count, 3);
        merge(&mut file, bytes.as_deref()).unwrap();
        assert_eq!(text(&file), text(&whole));
        file.validate().unwrap();
    }

    #[test]
    fn a_missing_or_cut_file_is_reported_and_never_replaced() {
        let (file, bytes) = split(&scenery());
        let bytes = bytes.unwrap();
        for length in 0..=bytes.len() {
            let content = (length < bytes.len()).then(|| &bytes[..length]);
            let mut without = file.clone();
            merge(&mut without, content).unwrap_err();
            assert_eq!(text(&without), text(&file));
            assert!(split(&without).1.is_none());
        }
    }

    #[test]
    fn changes_of_a_newer_scenery_win_over_an_older_file() {
        let (mut newer, bytes) = split(&scenery());
        newer.imported_buildings = Some(ImportedBuildings {
            count: 3,
            fingerprint: 0,
        });
        newer.deleted_features = building(1, None).source.into_iter().collect();
        newer.buildings.push(Arc::new(GeneratedBuilding {
            is_edited: true,
            ..building(4, None)
        }));
        merge(&mut newer, bytes.as_deref()).unwrap();
        assert_eq!(ids(&newer.buildings), [3, 4, 5, 7, 9]);
        newer.validate().unwrap();
    }
}
