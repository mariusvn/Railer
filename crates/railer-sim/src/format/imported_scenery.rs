//! `content-packs/routes/<route>/buildings.bin` and `vegetation.bin`: the imported buildings and
//! areas of vegetation that the author did not touch. There are thousands of them and they can be
//! imported again, so they stay out of git.
//!
//! `RLBD` or `RLVG`, then the version on 4 bytes, little-endian, then only whole numbers, in groups
//! of 7 bits from the lowest, with the sign in the lowest bit:
//! - the number of texts that are often used, then each one: its length and its bytes;
//! - the number of elements, then for each one: what its id adds to the previous one, and
//!   - for a building: its source, its usage (0 without one, or 1 more than its text), its feature
//!     as a text, its height;
//!   - for an area: its source, its feature as a text, its priority, its plants per hectare, the
//!     number of its plants, then each one;
//!   - its number of rings. A ring is its number of corners, then what each corner adds to the
//!     previous one, east then north. The first ring is the outline, the others are its holes.
//!
//! Lengths and plants per hectare are in hundredths.

use std::collections::HashSet;
use std::sync::Arc;

use anyhow::{Context, bail, ensure};

use super::scenery::{
    GeneratedBuilding, ImportedElement, ImportedFile, SceneryFile, SceneryId, SourceReference,
    VegetationArea,
};

pub const BUILDINGS_FILE: &str = "buildings.bin";
pub const VEGETATION_FILE: &str = "vegetation.bin";
/// In the order in which `split` gives their contents and `merge` expects them.
pub const PACK_FILES: [&str; 2] = [BUILDINGS_FILE, VEGETATION_FILE];
const VERSION: u32 = 1;
const UNITS: f64 = 100.0;
/// Whole numbers are exact in `f64` far beyond.
const LARGEST_NUMBER: f64 = 1e12;

type Rings = (Vec<[f64; 2]>, Vec<Vec<[f64; 2]>>);

trait PackedElement: ImportedElement {
    const FILE: &'static str;
    const SIGNATURE: [u8; 4];
    /// Several of them, for messages.
    const NAME: &'static str;

    fn list(scenery: &mut SceneryFile) -> &mut Vec<Arc<Self>>;
    fn file(scenery: &mut SceneryFile) -> &mut Option<ImportedFile>;
    fn holes(&self) -> &[Vec<[f64; 2]>];
    /// The only number that can have decimals, besides the corners.
    fn measure(&self) -> f64;
    /// Everything between the id and the rings.
    fn write<'a>(&'a self, content: &mut Vec<u8>, texts: &mut Vec<&'a str>);
    /// Everything after the id.
    fn read(id: SceneryId, reader: &mut Reader<'_>) -> anyhow::Result<Self>;
}

impl PackedElement for GeneratedBuilding {
    const FILE: &'static str = BUILDINGS_FILE;
    const SIGNATURE: [u8; 4] = *b"RLBD";
    const NAME: &'static str = "buildings";

    fn list(scenery: &mut SceneryFile) -> &mut Vec<Arc<Self>> {
        &mut scenery.buildings
    }

    fn file(scenery: &mut SceneryFile) -> &mut Option<ImportedFile> {
        &mut scenery.imported_buildings
    }

    fn holes(&self) -> &[Vec<[f64; 2]>] {
        &self.holes
    }

    fn measure(&self) -> f64 {
        self.height
    }

    fn write<'a>(&'a self, content: &mut Vec<u8>, texts: &mut Vec<&'a str>) {
        let (source, feature) = reference(self);
        write_number(content, index_in(texts, source));
        let usage = self.usage.as_deref();
        write_number(content, usage.map_or(0, |usage| index_in(texts, usage) + 1));
        write_text(content, feature);
        write_number(content, in_units(self.height));
    }

    fn read(id: SceneryId, reader: &mut Reader<'_>) -> anyhow::Result<Self> {
        let source = reader.known_text()?;
        let usage = match reader.number()? {
            0 => None,
            index => Some(reader.text_at(index - 1)?),
        };
        let feature = reader.text()?.to_owned();
        let height = reader.decimal()?;
        let (footprint, holes) = reader.rings()?;
        let building = Self {
            id,
            footprint,
            holes,
            height,
            source: Some(SourceReference { source, feature }),
            is_edited: false,
            usage,
        };
        building.validate()?;
        Ok(building)
    }
}

impl PackedElement for VegetationArea {
    const FILE: &'static str = VEGETATION_FILE;
    const SIGNATURE: [u8; 4] = *b"RLVG";
    const NAME: &'static str = "areas of vegetation";

    fn list(scenery: &mut SceneryFile) -> &mut Vec<Arc<Self>> {
        &mut scenery.vegetation
    }

    fn file(scenery: &mut SceneryFile) -> &mut Option<ImportedFile> {
        &mut scenery.imported_vegetation
    }

    fn holes(&self) -> &[Vec<[f64; 2]>] {
        &self.holes
    }

    fn measure(&self) -> f64 {
        self.plants_per_hectare
    }

    fn write<'a>(&'a self, content: &mut Vec<u8>, texts: &mut Vec<&'a str>) {
        let (source, feature) = reference(self);
        write_number(content, index_in(texts, source));
        write_text(content, feature);
        write_number(content, i64::from(self.priority));
        write_number(content, in_units(self.plants_per_hectare));
        write_number(content, self.plants.len() as i64);
        for plant in &self.plants {
            write_number(content, index_in(texts, plant));
        }
    }

    fn read(id: SceneryId, reader: &mut Reader<'_>) -> anyhow::Result<Self> {
        let source = reader.known_text()?;
        let feature = reader.text()?.to_owned();
        let priority = u8::try_from(reader.number()?).context("expected a priority up to 255")?;
        let plants_per_hectare = reader.decimal()?;
        let plant_count = reader.count()?;
        let plants = (0..plant_count)
            .map(|_| reader.known_text())
            .collect::<anyhow::Result<_>>()?;
        let (outline, holes) = reader.rings()?;
        let area = Self {
            id,
            outline,
            holes,
            plants,
            plants_per_hectare,
            source: Some(SourceReference { source, feature }),
            is_edited: false,
            priority,
        };
        area.validate()?;
        Ok(area)
    }
}

fn reference(element: &impl ImportedElement) -> (&str, &str) {
    element
        .source()
        .map_or(("", ""), |source| (&source.source, &source.feature))
}

/// The outline, then the holes.
fn rings(element: &impl PackedElement) -> impl Iterator<Item = &[[f64; 2]]> {
    let holes = element.holes().iter().map(Vec::as_slice);
    std::iter::once(element.outline()).chain(holes)
}

/// To what the files can hold. Imported elements go through it.
pub fn rounded(number: f64) -> f64 {
    // Adding 0 turns -0 into 0.
    (number * UNITS).round() / UNITS + 0.0
}

fn in_units(number: f64) -> i64 {
    (number * UNITS).round() as i64
}

fn is_exact(number: f64) -> bool {
    number.abs() < LARGEST_NUMBER && rounded(number) == number
}

/// The others stay in the scenery file: nothing is ever lost.
fn can_be_moved_out(element: &impl PackedElement) -> bool {
    element.source().is_some()
        && !element.is_edited()
        && is_exact(element.measure())
        && rings(element)
            .flatten()
            .flatten()
            .all(|coordinate| is_exact(*coordinate))
}

/// The scenery to write in `scenery.ron`, and the contents of `PACK_FILES`. A file without content
/// must be left as it is: its elements could not be loaded.
pub fn split(scenery: &SceneryFile) -> (SceneryFile, [Option<Vec<u8>>; 2]) {
    let mut file = scenery.clone();
    let contents = [
        take_out::<GeneratedBuilding>(&mut file),
        take_out::<VegetationArea>(&mut file),
    ];
    (file, contents)
}

fn take_out<T: PackedElement>(scenery: &mut SceneryFile) -> Option<Vec<u8>> {
    let (moved, kept): (Vec<Arc<T>>, Vec<Arc<T>>) = T::list(scenery)
        .iter()
        .cloned()
        .partition(|element| can_be_moved_out(&**element));
    if moved.is_empty() && T::file(scenery).is_some() {
        return None;
    }
    let bytes = encode(&moved);
    *T::file(scenery) = (!moved.is_empty()).then(|| ImportedFile {
        count: moved.len(),
        fingerprint: fingerprint(&bytes),
    });
    *T::list(scenery) = kept;
    Some(bytes)
}

/// Puts back what `split` took out. The route stays usable without it: the error then says what is
/// missing.
pub fn merge(
    scenery: &mut SceneryFile,
    [buildings, vegetation]: [Option<&[u8]>; 2],
) -> anyhow::Result<()> {
    let are_buildings_of_this_save = scenery
        .imported_buildings
        .zip(buildings)
        .is_some_and(|(expected, bytes)| expected.fingerprint == fingerprint(bytes));
    // The ids of another save may be taken by now: that file comes last.
    let results = if are_buildings_of_this_save {
        let result = put_back::<GeneratedBuilding>(scenery, buildings);
        [result, put_back::<VegetationArea>(scenery, vegetation)]
    } else {
        let result = put_back::<VegetationArea>(scenery, vegetation);
        [put_back::<GeneratedBuilding>(scenery, buildings), result]
    };
    let errors: Vec<String> = results
        .into_iter()
        .filter_map(Result::err)
        .map(|error| format!("{error:#}"))
        .collect();
    ensure!(errors.is_empty(), "{}", errors.join("; "));
    Ok(())
}

fn put_back<T: PackedElement>(
    scenery: &mut SceneryFile,
    bytes: Option<&[u8]>,
) -> anyhow::Result<()> {
    let (file, name) = (T::FILE, T::NAME);
    let Some(bytes) = bytes else {
        return match T::file(scenery) {
            Some(ImportedFile { count, .. }) => bail!(
                "{count} imported {name} are missing, because {file} is not in the content pack of the route: import the {name} again to get them back"
            ),
            None => Ok(()),
        };
    };
    let mut elements: Vec<T> = decode(bytes).with_context(|| {
        format!("{file}: the imported {name} cannot be read, import them again")
    })?;
    {
        // When the scenery file comes from elsewhere, it knows better what the author changed.
        let deleted: HashSet<&SourceReference> = scenery.deleted_features.iter().collect();
        let kept_ids: HashSet<SceneryId> = scenery.ids().collect();
        elements.retain(|element| {
            !kept_ids.contains(&element.id())
                && !element
                    .source()
                    .is_some_and(|source| deleted.contains(source))
        });
    }
    if !elements.is_empty() {
        let list = T::list(scenery);
        list.extend(elements.into_iter().map(Arc::new));
        list.sort_by_key(|element| element.id());
    }
    *T::file(scenery) = None;
    Ok(())
}

/// FNV-1a: the same with every version of the game.
fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn encode<T: PackedElement>(elements: &[Arc<T>]) -> Vec<u8> {
    let mut texts: Vec<&str> = Vec::new();
    let mut content = Vec::new();
    write_number(&mut content, elements.len() as i64);
    let mut previous_id = 0;
    for element in elements {
        let id = i64::from(element.id().0);
        write_number(&mut content, id - previous_id);
        previous_id = id;
        element.write(&mut content, &mut texts);
        write_number(&mut content, 1 + element.holes().len() as i64);
        for ring in rings(&**element) {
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
    bytes.extend(T::SIGNATURE);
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

struct Reader<'a> {
    rest: &'a [u8],
    /// Those that are often used.
    texts: Vec<&'a str>,
}

impl<'a> Reader<'a> {
    fn number(&mut self) -> anyhow::Result<i64> {
        let mut value = 0_u64;
        for shift in (0..64).step_by(7) {
            let (&byte, rest) = self.rest.split_first().context("the file is cut")?;
            self.rest = rest;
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
        ensure!(count <= self.rest.len(), "the file is cut");
        Ok(count)
    }

    fn text(&mut self) -> anyhow::Result<&'a str> {
        let length = self.count()?;
        let (text, rest) = self.rest.split_at(length);
        self.rest = rest;
        std::str::from_utf8(text).context("expected text in UTF-8")
    }

    fn text_at(&self, index: i64) -> anyhow::Result<String> {
        usize::try_from(index)
            .ok()
            .and_then(|index| self.texts.get(index))
            .map(|text| (*text).to_owned())
            .context("a text does not exist")
    }

    fn known_text(&mut self) -> anyhow::Result<String> {
        let index = self.number()?;
        self.text_at(index)
    }

    fn decimal(&mut self) -> anyhow::Result<f64> {
        Ok(self.number()? as f64 / UNITS)
    }

    fn rings(&mut self) -> anyhow::Result<Rings> {
        let ring_count = self.count()?;
        ensure!(ring_count > 0, "an element without an outline");
        let outline = self.ring()?;
        let holes = (1..ring_count)
            .map(|_| self.ring())
            .collect::<anyhow::Result<_>>()?;
        Ok((outline, holes))
    }

    fn ring(&mut self) -> anyhow::Result<Vec<[f64; 2]>> {
        let corner_count = self.count()?;
        let mut corner = [0_i64; 2];
        (0..corner_count)
            .map(|_| {
                for coordinate in &mut corner {
                    *coordinate = coordinate.wrapping_add(self.number()?);
                }
                anyhow::Ok(corner.map(|coordinate| coordinate as f64 / UNITS))
            })
            .collect()
    }
}

fn decode<T: PackedElement>(bytes: &[u8]) -> anyhow::Result<Vec<T>> {
    let content = bytes
        .strip_prefix(&T::SIGNATURE)
        .with_context(|| format!("this is not a file of {}", T::NAME))?;
    let (version, content) = content
        .split_first_chunk::<4>()
        .context("the file is cut")?;
    let version = u32::from_le_bytes(*version);
    ensure!(
        version == VERSION,
        "version: this game reads version {VERSION}, got {version}"
    );
    let mut reader = Reader {
        rest: content,
        texts: Vec::new(),
    };
    for _ in 0..reader.count()? {
        let text = reader.text()?;
        reader.texts.push(text);
    }
    let element_count = reader.count()?;
    let mut elements = Vec::with_capacity(element_count);
    let mut id = 0_i64;
    for _ in 0..element_count {
        id = id.wrapping_add(reader.number()?);
        let valid_id = u32::try_from(id).context("expected an id of at most 32 bits")?;
        let element =
            T::read(SceneryId(valid_id), &mut reader).with_context(|| format!("element {id}"))?;
        elements.push(element);
    }
    ensure!(reader.rest.is_empty(), "there is more than expected");
    Ok(elements)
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
                .map(|corner| corner.map(rounded))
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

    fn area(id: u32) -> VegetationArea {
        VegetationArea {
            id: SceneryId(id),
            outline: building(id, None).footprint,
            holes: building(id, None).holes,
            plants: vec!["garrigue".to_owned(), "mastic".to_owned()],
            plants_per_hectare: 1600.5,
            source: Some(SourceReference {
                source: "ign_vegetation".to_owned(),
                feature: format!("ZONEVEGE{id}"),
            }),
            is_edited: false,
            priority: 1,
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
            .to_vec()
            .into(),
            vegetation: vec![
                Arc::new(area(2)),
                Arc::new(VegetationArea {
                    is_edited: true,
                    ..area(6)
                }),
                Arc::new(area(8)),
            ]
            .into(),
            ..SceneryFile::empty()
        }
    }

    fn text(scenery: &SceneryFile) -> String {
        format!("{scenery:?}")
    }

    fn ids<T: ImportedElement>(elements: &[Arc<T>]) -> Vec<u32> {
        elements.iter().map(|element| element.id().0).collect()
    }

    fn borrowed(contents: &[Option<Vec<u8>>; 2]) -> [Option<&[u8]>; 2] {
        contents.each_ref().map(Option::as_deref)
    }

    #[test]
    fn elements_come_back_identical_from_all_files() {
        let whole = scenery();
        let (mut file, contents) = split(&whole);
        assert_eq!(ids(&file.buildings), [3, 5, 9]);
        assert_eq!(file.imported_buildings.unwrap().count, 3);
        assert_eq!(ids(&file.vegetation), [6]);
        assert_eq!(file.imported_vegetation.unwrap().count, 2);
        merge(&mut file, borrowed(&contents)).unwrap();
        assert_eq!(text(&file), text(&whole));
        file.validate().unwrap();
    }

    #[test]
    fn a_missing_or_cut_file_is_reported_and_never_replaced() {
        let (file, contents) = split(&scenery());
        for cut_index in 0..contents.len() {
            let bytes = contents[cut_index].as_deref().unwrap();
            for length in 0..=bytes.len() {
                let mut cut_contents = borrowed(&contents);
                cut_contents[cut_index] = (length < bytes.len()).then(|| &bytes[..length]);
                let mut without = file.clone();
                merge(&mut without, cut_contents).unwrap_err();
                let new_contents = split(&without).1;
                assert!(new_contents[cut_index].is_none());
                // The other file does not suffer from it.
                assert_eq!(new_contents[1 - cut_index], contents[1 - cut_index]);
            }
        }
    }

    #[test]
    fn changes_of_a_newer_scenery_win_over_an_older_file() {
        let (mut newer, contents) = split(&scenery());
        newer.imported_buildings = Some(ImportedFile {
            count: 3,
            fingerprint: 0,
        });
        newer.deleted_features = building(1, None).source.into_iter().collect();
        let edited = GeneratedBuilding {
            is_edited: true,
            ..building(4, None)
        };
        newer.buildings.insert(1, Arc::new(edited));
        // Its number was free when the older file was written.
        newer.vegetation = vec![Arc::new(area(7))].into();
        let (mut newer, [_, vegetation]) = split(&newer);
        merge(&mut newer, [contents[0].as_deref(), vegetation.as_deref()]).unwrap();
        assert_eq!(ids(&newer.buildings), [3, 4, 5, 9]);
        assert_eq!(ids(&newer.vegetation), [7]);
        newer.validate().unwrap();
    }
}
