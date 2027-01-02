//! A long route is cut into squares, so that the game only reads those around the player.
//!
//! `route.ron` gives their side. Each one has its folder, `squares/<east>_<north>`, in the route and in
//! its content pack. `squares.ron` lists them, with how far their content really goes: nothing is ever
//! cut, so a segment that starts in a square may end far outside.
//!
//! What is in which square only depends on where it is. Lists are in the order of the ids, so that the
//! same content always gives the same files, and the same track whatever was read first.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use anyhow::ensure;
use serde::{Deserialize, Serialize};

use super::scenery::{ImportedElement, SceneryFile};
use super::shared_list::SharedList;
use super::track::{SegmentEnd, SegmentId, TrackFile};
use super::{ContentFile, from_ron};
use crate::track::SegmentGeometry;

/// Metres between the places looked at to tell how far a segment goes.
const EXTENT_STEP: f64 = 200.0;

/// Counted from the centre of the projection, towards the east and the north.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SquareId {
    pub east: i32,
    pub north: i32,
}

/// Whole metres in route coordinates, all included.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Extent {
    pub west: i32,
    pub south: i32,
    pub east: i32,
    pub north: i32,
}

/// `squares.ron`. Written by the editor, never by hand.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SquareIndexFile {
    pub version: u32,
    /// In the order of their ids.
    pub squares: Vec<SquareEntry>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SquareEntry {
    pub id: SquareId,
    /// Of its track. Missing without any.
    #[serde(default)]
    pub track: Option<Extent>,
    /// Of its scenery. Missing without any.
    #[serde(default)]
    pub scenery: Option<Extent>,
}

/// The track of one square. Its nodes may name segments of its neighbours: only the whole can be
/// checked, once joined.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(transparent)]
pub struct SquareTrackFile(pub TrackFile);

impl fmt::Display for SquareId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}_{}", self.east, self.north)
    }
}

impl SquareId {
    /// `position` is east and north.
    pub fn containing(position: [f64; 2], side: u32) -> Self {
        let [east, north] = position.map(|metres| (metres / f64::from(side)).floor() as i32);
        Self { east, north }
    }

    /// Of a file of this square, from the folder of the route or of its content pack.
    pub fn file(self, name: &str) -> String {
        format!("squares/{self}/{name}")
    }
}

impl Extent {
    fn around(positions: impl IntoIterator<Item = [f64; 2]>) -> Option<Self> {
        positions
            .into_iter()
            .map(|[east, north]| Self {
                west: east.floor() as i32,
                south: north.floor() as i32,
                east: east.ceil() as i32,
                north: north.ceil() as i32,
            })
            .reduce(Self::with)
    }

    fn with(self, other: Self) -> Self {
        Self {
            west: self.west.min(other.west),
            south: self.south.min(other.south),
            east: self.east.max(other.east),
            north: self.north.max(other.north),
        }
    }

    /// Metres from a place, east and north. 0 inside.
    pub fn distance_to(&self, [east, north]: [f64; 2]) -> f64 {
        let beyond = |value: f64, low: i32, high: i32| {
            (f64::from(low) - value)
                .max(value - f64::from(high))
                .max(0.0)
        };
        beyond(east, self.west, self.east).hypot(beyond(north, self.south, self.north))
    }
}

/// Metres from a place within which the area has everything. The next one is asked as soon as it does
/// not, long before a train can see or hold what is missing: 10 km ahead of it at most.
pub const AREA_REACH: f64 = 60_000.0;
/// Beyond, a square leaves the area. Further than `AREA_REACH`, so that none comes and goes.
pub const AREA_FORGET_REACH: f64 = 80_000.0;

impl SquareIndexFile {
    /// The squares of the area around these places, east and north, when `present` are there.
    pub fn around(&self, places: &[[f64; 2]], present: &BTreeSet<SquareId>) -> BTreeSet<SquareId> {
        self.squares
            .iter()
            .filter(|square| {
                let reach = if present.contains(&square.id) {
                    AREA_FORGET_REACH
                } else {
                    AREA_REACH
                };
                let extents = [square.track, square.scenery];
                extents.iter().flatten().any(|extent| {
                    places
                        .iter()
                        .any(|place| extent.distance_to(*place) < reach)
                })
            })
            .map(|square| square.id)
            .collect()
    }
}

impl ContentFile for SquareIndexFile {
    const VERSION: u32 = 1;

    fn parse_version(_version: u32, text: &str) -> anyhow::Result<Self> {
        from_ron(text)
    }

    fn validate(&self) -> anyhow::Result<()> {
        ensure!(
            self.squares
                .is_sorted_by(|first, second| first.id < second.id),
            "squares: expected each one once, in order"
        );
        Ok(())
    }
}

impl ContentFile for SquareTrackFile {
    const VERSION: u32 = TrackFile::VERSION;

    fn parse_version(version: u32, text: &str) -> anyhow::Result<Self> {
        TrackFile::parse_version(version, text).map(Self)
    }

    fn validate(&self) -> anyhow::Result<()> {
        Ok(())
    }
}

/// Each segment goes to the square where it starts, with all that is attached to it. A node is in
/// every square that has one of its segments.
pub fn split_track(file: &TrackFile, side: u32) -> BTreeMap<SquareId, TrackFile> {
    let squares = segment_squares(file, side);
    let mut parts: BTreeMap<SquareId, TrackFile> = BTreeMap::new();
    // The whole is valid: every element names a segment that exists.
    let part_of = |parts: &mut BTreeMap<SquareId, TrackFile>,
                   segment: SegmentId,
                   add: &dyn Fn(&mut TrackFile)| {
        if let Some(&square) = squares.get(&segment) {
            add(parts.entry(square).or_insert_with(TrackFile::empty));
        }
    };
    for segment in &file.segments {
        part_of(&mut parts, segment.id, &|part| {
            part.segments.push(segment.clone());
        });
    }
    for node in &file.nodes {
        for end in node.kind.segment_ends() {
            let (SegmentEnd::Start(segment) | SegmentEnd::End(segment)) = end;
            part_of(&mut parts, segment, &|part| {
                if part.nodes.last().is_none_or(|last| last.id != node.id) {
                    part.nodes.push(*node);
                }
            });
        }
    }
    macro_rules! share_out {
        ($($list:ident),*) => {$(
            for element in &file.$list {
                part_of(&mut parts, element.segment, &|part| part.$list.push(element.clone()));
            }
        )*};
    }
    share_out!(speed_limits, platforms, structures, signals, signs);
    for part in parts.values_mut() {
        put_in_order(part);
    }
    parts
}

/// The opposite of `split_track`, for all the squares of a route or some of them. The track is then open
/// where it goes on in the others.
pub fn join_tracks(parts: impl IntoIterator<Item = TrackFile>) -> TrackFile {
    let mut whole = TrackFile::empty();
    for part in parts {
        // Every field is named, so that a new one cannot be forgotten.
        let TrackFile {
            version: _,
            segments,
            nodes,
            speed_limits,
            platforms,
            structures,
            signals,
            signs,
            open_ends: _,
        } = part;
        whole.segments.extend(segments);
        whole.nodes.extend(nodes);
        whole.speed_limits.extend(speed_limits);
        whole.platforms.extend(platforms);
        whole.structures.extend(structures);
        whole.signals.extend(signals);
        whole.signs.extend(signs);
    }
    put_in_order(&mut whole);
    // Those between two squares are in both. Two that differ stay, and are refused as a whole.
    whole.nodes.dedup();
    let segments: HashSet<SegmentId> = whole.segments.iter().map(|segment| segment.id).collect();
    let is_there = |end: &SegmentEnd| {
        let (SegmentEnd::Start(segment) | SegmentEnd::End(segment)) = end;
        segments.contains(segment)
    };
    let open_ends = &mut whole.open_ends;
    whole.nodes.retain(|node| {
        let ends = node.kind.segment_ends();
        let is_whole = ends.iter().all(is_there);
        if !is_whole {
            open_ends.extend(ends.into_iter().filter(is_there));
        }
        is_whole
    });
    whole
}

/// What has no id keeps its order along each segment.
fn put_in_order(file: &mut TrackFile) {
    file.segments.sort_by_key(|segment| segment.id);
    file.nodes.sort_by_key(|node| node.id);
    file.speed_limits.sort_by_key(|limit| limit.segment);
    file.platforms.sort_by_key(|platform| platform.id);
    file.structures.sort_by_key(|structure| structure.segment);
    file.signals.sort_by_key(|signal| signal.id);
    file.signs.sort_by_key(|sign| sign.id);
}

fn segment_squares(file: &TrackFile, side: u32) -> HashMap<SegmentId, SquareId> {
    file.segments
        .iter()
        .map(|segment| {
            let start = [segment.start.east, segment.start.north];
            (segment.id, SquareId::containing(start, side))
        })
        .collect()
}

pub fn track_extent(file: &TrackFile) -> Option<Extent> {
    Extent::around(file.segments.iter().flat_map(|segment| {
        let geometry = SegmentGeometry::new(segment);
        let step_count = (geometry.length() / EXTENT_STEP).ceil().max(1.0);
        (0..=step_count as u32).map(move |step| {
            let distance = geometry.length() * f64::from(step) / step_count;
            let position = geometry.pose_at(distance).position;
            [position.x, -position.z]
        })
    }))
}

/// What belongs to no place, then each square. The first one keeps what the author deleted, the
/// earthworks, and the terrain layers, whose order counts on the whole route.
// shortcut: these are read whole. Cut the terrain layers too once a network has thousands of them.
pub fn split_scenery(
    file: &SceneryFile,
    track: &TrackFile,
    side: u32,
) -> (SceneryFile, BTreeMap<SquareId, SceneryFile>) {
    // Every field is named, so that a new one cannot be forgotten.
    let SceneryFile {
        version: _,
        earthworks,
        objects,
        buildings,
        imported_buildings,
        deleted_features,
        vegetation,
        imported_vegetation,
        catenary,
        terrain_layers,
        terrain_groups,
        missing_imports,
    } = file;
    let shared = SceneryFile {
        earthworks: *earthworks,
        imported_buildings: *imported_buildings,
        deleted_features: deleted_features.clone(),
        imported_vegetation: *imported_vegetation,
        terrain_layers: terrain_layers.clone(),
        terrain_groups: terrain_groups.clone(),
        ..SceneryFile::empty()
    };
    let mut parts: BTreeMap<SquareId, SceneryFile> = BTreeMap::new();
    let segments = segment_squares(track, side);
    for range in catenary {
        if let Some(&square) = segments.get(&range.segment) {
            part(&mut parts, square).catenary.push(*range);
        }
    }
    for object in objects {
        let square = SquareId::containing(object.position, side);
        part(&mut parts, square).objects.push(Arc::clone(object));
    }
    let mut buildings_of: BTreeMap<SquareId, Vec<_>> = BTreeMap::new();
    for building in buildings {
        let square = SquareId::containing(middle(&building.footprint), side);
        let list = buildings_of.entry(square).or_default();
        list.push(Arc::clone(building));
    }
    for (square, buildings) in buildings_of {
        part(&mut parts, square).buildings = SharedList::from(buildings);
    }
    let mut areas_of: BTreeMap<SquareId, Vec<_>> = BTreeMap::new();
    for area in vegetation {
        let square = SquareId::containing(middle(&area.outline), side);
        areas_of.entry(square).or_default().push(Arc::clone(area));
    }
    for (square, areas) in areas_of {
        part(&mut parts, square).vegetation = SharedList::from(areas);
    }
    for (&square, &[buildings, vegetation]) in missing_imports {
        let part = part(&mut parts, square);
        part.imported_buildings = buildings;
        part.imported_vegetation = vegetation;
    }
    for part in parts.values_mut() {
        part.objects.sort_by_key(|object| object.id);
        part.catenary.sort_by_key(|range| range.id);
    }
    (shared, parts)
}

fn part(parts: &mut BTreeMap<SquareId, SceneryFile>, square: SquareId) -> &mut SceneryFile {
    parts.entry(square).or_insert_with(SceneryFile::empty)
}

/// The opposite of `split_scenery`. What a square still expects from its content pack goes to
/// `missing_imports`.
pub fn join_scenery(
    shared: SceneryFile,
    parts: impl IntoIterator<Item = (SquareId, SceneryFile)>,
) -> SceneryFile {
    let mut whole = shared;
    let mut buildings: Vec<_> = whole.buildings.to_vec();
    let mut vegetation: Vec<_> = whole.vegetation.to_vec();
    for (square, part) in parts {
        whole.objects.extend(part.objects);
        whole.catenary.extend(part.catenary);
        buildings.extend(part.buildings.iter().cloned());
        vegetation.extend(part.vegetation.iter().cloned());
        let missing = [part.imported_buildings, part.imported_vegetation];
        if missing != [None; 2] {
            whole.missing_imports.insert(square, missing);
        }
    }
    whole.objects.sort_by_key(|object| object.id);
    whole.catenary.sort_by_key(|range| range.id);
    buildings.sort_by_key(|building| building.id);
    vegetation.sort_by_key(|area| area.id);
    whole.buildings = SharedList::from(buildings);
    whole.vegetation = SharedList::from(vegetation);
    whole
}

pub fn scenery_extent(file: &SceneryFile) -> Option<Extent> {
    let objects = file.objects.iter().map(|object| object.position);
    let buildings = file.buildings.iter().flat_map(|element| element.outline());
    let areas = file.vegetation.iter().flat_map(|element| element.outline());
    Extent::around(objects.chain(buildings.copied()).chain(areas.copied()))
}

/// Of the rectangle around an outline.
fn middle(outline: &[[f64; 2]]) -> [f64; 2] {
    [0, 1].map(|axis| {
        let values = || outline.iter().map(|corner| corner[axis]);
        let low = values().fold(f64::INFINITY, f64::min);
        let high = values().fold(f64::NEG_INFINITY, f64::max);
        (low + high) / 2.0
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::format::read_file;
    use crate::saved_world::track_fingerprint;

    #[test]
    fn a_track_cut_into_squares_is_the_same_once_joined() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/routes/test_yard/track.ron");
        let mut file: TrackFile = read_file(&path).unwrap();
        put_in_order(&mut file);
        let parts = split_track(&file, 1000);
        assert!(parts.len() > 3);
        let shared_nodes = parts.values().map(|part| part.nodes.len()).sum::<usize>();
        assert!(
            shared_nodes > file.nodes.len(),
            "some nodes are in two squares"
        );
        // Whatever the order in which they are read.
        let joined = join_tracks(parts.into_values().rev());
        joined.validate().unwrap();
        assert_eq!(joined.structures, file.structures);
        assert_eq!(track_fingerprint(&joined), track_fingerprint(&file));
        assert!(joined.open_ends.is_empty());
    }

    #[test]
    fn a_part_of_a_track_is_open_where_it_goes_on() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/routes/test_yard/track.ron");
        let file: TrackFile = read_file(&path).unwrap();
        let (_, first) = split_track(&file, 1000).pop_first().unwrap();
        let part = join_tracks([first]);
        part.validate().unwrap();
        assert!(!part.open_ends.is_empty());
        let track = crate::track::Track::new(&part).unwrap();
        assert!(part.open_ends.iter().all(|&end| track.is_open(end)));
    }

    #[test]
    fn a_square_knows_how_far_its_content_goes() {
        let square = SquareId::containing([-1.0, 32_000.0], 32_000);
        assert_eq!((square.east, square.north), (-1, 1));
        assert_eq!(square.file("track.ron"), "squares/-1_1/track.ron");
        let extent = Extent::around([[0.5, 0.5], [99.5, 10.0]]).unwrap();
        assert_eq!(extent.distance_to([50.0, 5.0]), 0.0);
        assert_eq!(extent.distance_to([103.0, 14.0]), 5.0);
    }
}
