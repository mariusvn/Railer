//! What the editor draws over the 3D view, in world axes. Measured once after each change: a frame
//! only has to project it.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use egui::{Pos2, Rect, Vec2, vec2};
use glam::{DVec2, DVec3};
use railer_import::{ElevationContent, FeatureContent, ImportedFeatures, Source, SourceKind};
use railer_sim::format::scenery::{
    GeneratedBuilding, ObjectHeight, SceneryFile, SceneryId, VegetationArea,
};
use railer_sim::format::terrain_layers::TerrainLayer;
use railer_sim::format::track::{
    LayoutElement, NodeKind, Platform, PlatformId, ProfileElement, Segment, SegmentId, Side,
    SignKind, SignalId, SignalKind, SignalMount, TrackFile, TravelDirection,
};

use super::elements::{ElementId, PLATFORM_EDGES, ground_height, shown_ground_height};
use super::layers::Layers;
use super::signals::{Block, signalling_rules};
use super::survey::{Survey, plan, world};
use super::terrain_layers::footprint;
use super::view::{Bounds, ViewFrame};
use super::{Editor, are_same};
use railer_scenery::terrain::{TILE_SIZE, TerrainLayers, TileCoordinates};
use railer_scenery::track_mesh::BALLAST_FOOT;

const SAMPLE_STEP: f64 = 10.0;
/// Kilometre points are looked for once every so many samples, and interpolated between.
const SAMPLES_PER_PLACE: usize = 10;
/// Between two labels of kilometre points, in points of the screen.
const KILOMETRE_LABEL_SPACING: f32 = 60.0;
/// Metres from the middle of a track to where the next one is looked for, to keep names away from
/// it.
const NEIGHBOUR_OFFSET: f64 = 4.0;
/// Tracks further than this from a signal are not beside it, in metres.
const NEIGHBOUR_RADIUS: f64 = 50.0;
/// Side of the squares by which the outlines of the scenery are kept, in metres. A whole number of
/// terrain tiles.
const REGION_SIDE: f64 = 8000.0;

/// One segment, from its start to its end.
pub struct SegmentLine {
    pub id: SegmentId,
    /// At least two.
    pub samples: Vec<LineSample>,
    pub bounds: Bounds,
    /// Otherwise places are distances from the start.
    pub has_kilometre_points: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct LineSample {
    pub distance: f64,
    pub position: DVec3,
    /// Seen going to the end of the segment. East and north, unit vector.
    pub right: DVec2,
    /// Kilometre point, in metres.
    pub place: f64,
    /// Height of the natural ground, where it is known.
    pub ground: Option<f64>,
}

impl LineSample {
    fn between(&self, other: &Self, distance: f64) -> Self {
        let share = (distance - self.distance) / (other.distance - self.distance);
        let mix = |start: f64, end: f64| start + (end - start) * share;
        Self {
            distance,
            position: self.position.lerp(other.position, share),
            right: self.right.lerp(other.right, share),
            place: mix(self.place, other.place),
            ground: self
                .ground
                .zip(other.ground)
                .map(|(start, end)| mix(start, end)),
        }
    }

    pub fn beside(&self, metres_to_the_right: f64) -> DVec3 {
        let offset = self.right * metres_to_the_right;
        self.position + DVec3::new(offset.x, 0.0, -offset.y)
    }

    /// Radians, clockwise from north.
    pub fn heading(&self) -> f64 {
        (-self.right.y).atan2(self.right.x)
    }

    /// Positive where the ground has to be raised under the track.
    pub fn earth_moved(&self) -> Option<f64> {
        self.ground
            .map(|ground| self.position.y + BALLAST_FOOT.y - ground)
    }
}

impl SegmentLine {
    fn new(editor: &Editor, segment: &Segment) -> Option<Self> {
        let layers = editor.layers();
        let mut samples: Vec<LineSample> = editor
            .survey()
            .samples(segment.id, 0.0, segment.length(), SAMPLE_STEP)
            .map(|sample| LineSample {
                distance: sample.distance,
                position: sample.pose.position,
                right: -plan(sample.pose.orientation * DVec3::X).normalize_or_zero(),
                place: sample.distance,
                ground: layers.ground_height(plan(sample.pose.position)),
            })
            .collect();
        let has_kilometre_points = set_kilometre_points(layers, &mut samples);
        (samples.len() >= 2).then(|| Self {
            id: segment.id,
            bounds: Bounds::around(samples.iter().map(|sample| plan(sample.position))),
            samples,
            has_kilometre_points,
        })
    }

    pub fn length(&self) -> f64 {
        self.samples[self.samples.len() - 1].distance
    }

    pub fn at(&self, distance: f64) -> LineSample {
        let distance = distance.clamp(0.0, self.length());
        let next = self
            .samples
            .partition_point(|sample| sample.distance < distance)
            .clamp(1, self.samples.len() - 1);
        self.samples[next - 1].between(&self.samples[next], distance)
    }

    /// Both ends are included.
    pub fn part(&self, start: f64, end: f64) -> impl Iterator<Item = LineSample> {
        let inside = self
            .samples
            .iter()
            .copied()
            .filter(move |sample| sample.distance > start && sample.distance < end);
        std::iter::once(self.at(start))
            .chain(inside)
            .chain(std::iter::once(self.at(end)))
    }

    /// The nearest end for a place that is not on the segment.
    pub fn distance_at(&self, place: f64) -> f64 {
        let on_segment = self.samples.windows(2).find_map(|pair| {
            let (start, end) = (pair[0].place, pair[1].place);
            let share = (place - start) / (end - start);
            (0.0..=1.0)
                .contains(&share)
                .then(|| pair[0].distance + (pair[1].distance - pair[0].distance) * share)
        });
        on_segment.unwrap_or_else(|| {
            let (first, last) = (self.samples[0], self.samples[self.samples.len() - 1]);
            if (place - first.place).abs() < (place - last.place).abs() {
                first.distance
            } else {
                last.distance
            }
        })
    }

    /// Distance along the segment, and offset of the position, positive to the right.
    pub fn nearest(&self, position: DVec2) -> (f64, f64) {
        self.samples
            .windows(2)
            .map(|pair| {
                let share = share_along(plan(pair[0].position), plan(pair[1].position), position);
                let distance = pair[0].distance + (pair[1].distance - pair[0].distance) * share;
                let nearest = pair[0].between(&pair[1], distance);
                let offset = position - plan(nearest.position);
                (
                    distance,
                    offset.length().copysign(offset.dot(nearest.right)),
                )
            })
            .min_by(|first, second| first.1.abs().total_cmp(&second.1.abs()))
            .unwrap_or((0.0, f64::INFINITY))
    }

    /// Whether places grow towards the end of the segment.
    pub fn is_increasing_at(&self, distance: f64) -> bool {
        self.at(distance + 1.0).place > self.at(distance - 1.0).place
    }

    /// Such as `97.747`.
    pub fn place_text(&self, distance: f64) -> String {
        kilometre_text(self.at(distance).place)
    }

    /// What its places are.
    pub fn place_name(&self) -> &'static str {
        if self.has_kilometre_points {
            "KP"
        } else {
            "km"
        }
    }
}

pub fn kilometre_text(metres: f64) -> String {
    format!("{:.3}", metres / 1000.0)
}

/// How far along a line the nearest point is, from 0 to 1.
fn share_along(start: DVec2, end: DVec2, position: DVec2) -> f64 {
    let line = end - start;
    let share = (position - start).dot(line) / line.length_squared();
    if share.is_finite() {
        share.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Returns false, and changes nothing, where no line is known.
fn set_kilometre_points(layers: &Layers, samples: &mut [LineSample]) -> bool {
    let last = samples.len().saturating_sub(1);
    let known: Vec<(f64, f64)> = samples
        .iter()
        .enumerate()
        .filter(|(index, _)| index.is_multiple_of(SAMPLES_PER_PLACE) || *index == last)
        .filter_map(|(_, sample)| {
            let place = layers.kilometre_place(plan(sample.position))?;
            Some((sample.distance, place.kilometre_point))
        })
        .collect();
    if known.len() < 2 {
        return false;
    }
    for sample in samples {
        let next = known
            .partition_point(|(distance, _)| *distance < sample.distance)
            .clamp(1, known.len() - 1);
        let ((start, first_place), (end, last_place)) = (known[next - 1], known[next]);
        let share = (sample.distance - start) / (end - start);
        sample.place = first_place + (last_place - first_place) * share;
    }
    true
}

/// The kilometre points of the first line that has some.
fn line_range(layers: &Layers, lines: &[SegmentLine]) -> Option<String> {
    // Another line may start in the last station.
    let line_of = |line: &SegmentLine| {
        let middle = line.samples[line.samples.len() / 2].position;
        Some(layers.kilometre_place(plan(middle))?.line)
    };
    let mut placed = lines.iter().filter(|line| line.has_kilometre_points);
    let first_line = placed.next()?;
    let name = line_of(first_line)?;
    let (first, last) = std::iter::once(first_line)
        .chain(placed.filter(|line| line_of(line) == Some(name)))
        .flat_map(|line| &line.samples)
        .fold(
            (f64::INFINITY, f64::NEG_INFINITY),
            |(first, last), sample| (first.min(sample.place), last.max(sample.place)),
        );
    let (first, last) = (kilometre_text(first), kilometre_text(last));
    Some(format!("{name}, KP {first} to {last}"))
}

/// A line or a closed shape. Closed shapes repeat their first point.
pub struct Outline {
    pub places: Vec<DVec3>,
    pub bounds: Bounds,
    /// Of a building.
    pub height: f64,
    pub label: Option<String>,
    /// False when only the label says something.
    pub is_drawn: bool,
}

impl Outline {
    fn new(places: Vec<DVec3>) -> Self {
        Self {
            bounds: Bounds::around(places.iter().copied().map(plan)),
            places,
            height: 0.0,
            label: None,
            is_drawn: true,
        }
    }

    fn closed(corners: &[DVec2], ground: impl Fn(DVec2) -> f64, height: f64) -> Self {
        let ground = corners.first().map_or(0.0, |&corner| ground(corner));
        let places = corners
            .iter()
            .chain(corners.first())
            .map(|&corner| world(corner, ground))
            .collect();
        Self {
            height,
            ..Self::new(places)
        }
    }

    pub fn of(element: &impl OutlinedScenery, ground: impl Fn(DVec2) -> f64) -> Self {
        let footprint = corners(element.corner_list());
        Self::closed(&footprint, ground, element.wall_height())
    }
}

fn corners(outline: &[[f64; 2]]) -> Vec<DVec2> {
    outline.iter().copied().map(DVec2::from_array).collect()
}

/// An element of the scenery that has a closed outline.
pub trait OutlinedScenery {
    fn id(&self) -> SceneryId;
    fn corner_list(&self) -> &[[f64; 2]];
    /// Of its walls.
    fn wall_height(&self) -> f64;
}

impl OutlinedScenery for GeneratedBuilding {
    fn id(&self) -> SceneryId {
        self.id
    }

    fn corner_list(&self) -> &[[f64; 2]] {
        &self.footprint
    }

    fn wall_height(&self) -> f64 {
        self.height
    }
}

impl OutlinedScenery for VegetationArea {
    fn id(&self) -> SceneryId {
        self.id
    }

    fn corner_list(&self) -> &[[f64; 2]] {
        &self.outline
    }

    fn wall_height(&self) -> f64 {
        0.0
    }
}

/// East and south, like the terrain tiles.
pub type RegionKey = [i32; 2];

/// That of the first corner.
fn region_of(element: &impl OutlinedScenery) -> RegionKey {
    let [east, north] = element.corner_list().first().copied().unwrap_or_default();
    (DVec2::new(east, -north) / REGION_SIDE)
        .floor()
        .as_ivec2()
        .to_array()
}

/// The buildings or the areas of one region. Their outlines are only measured once they are asked
/// for.
pub struct OutlineRegion<T> {
    /// The version of the overlay when one of them last changed.
    pub version: (Instant, u64),
    pub elements: Vec<Arc<T>>,
    /// Around its elements, which may be larger than the region.
    pub bounds: Bounds,
    /// Largest side of one of them, in metres.
    pub largest_size: f64,
    outlines: OnceLock<Vec<(SceneryId, Outline)>>,
}

impl<T: OutlinedScenery> OutlineRegion<T> {
    fn empty(version: (Instant, u64)) -> Self {
        Self {
            version,
            elements: Vec::new(),
            bounds: Bounds::around([]),
            largest_size: 0.0,
            outlines: OnceLock::new(),
        }
    }

    fn measure_bounds(&mut self) {
        let mut all = Bounds::around([]);
        self.largest_size = 0.0;
        for element in &self.elements {
            let places = element.corner_list().iter().copied();
            let bounds = Bounds::around(places.map(DVec2::from_array));
            self.largest_size = self
                .largest_size
                .max((bounds.maximum - bounds.minimum).max_element());
            all.minimum = all.minimum.min(bounds.minimum);
            all.maximum = all.maximum.max(bounds.maximum);
        }
        self.bounds = all;
    }

    pub fn outlines(&self, ground: impl Fn(DVec2) -> f64) -> &[(SceneryId, Outline)] {
        self.outlines.get_or_init(|| {
            let elements = self.elements.iter();
            elements
                .map(|element| (element.id(), Outline::of(&**element, &ground)))
                .collect()
        })
    }
}

/// The buildings or the vegetation, by region, so that only what is seen is measured, and a change
/// only measures and draws again what is around it.
pub struct RegionOutlines<T> {
    regions: HashMap<RegionKey, OutlineRegion<T>>,
    /// Where each element is.
    known: HashMap<SceneryId, (RegionKey, Arc<T>)>,
}

impl<T: OutlinedScenery> RegionOutlines<T> {
    /// Only shares the elements between their regions.
    fn new(elements: &[Arc<T>], version: (Instant, u64)) -> Self {
        let mut shared = Self {
            regions: HashMap::new(),
            known: HashMap::with_capacity(elements.len()),
        };
        for element in elements {
            shared.add(element, version);
        }
        for region in shared.regions.values_mut() {
            region.measure_bounds();
        }
        shared
    }

    /// Leaves the bounds and the outlines of the region to the caller.
    fn add(&mut self, element: &Arc<T>, version: (Instant, u64)) -> RegionKey {
        let key = region_of(&**element);
        let region = self
            .regions
            .entry(key)
            .or_insert_with(|| OutlineRegion::empty(version));
        region.version = version;
        region.elements.push(Arc::clone(element));
        self.known.insert(element.id(), (key, Arc::clone(element)));
        key
    }

    /// Changes only what was added, removed or replaced since `old`.
    fn follow(
        &mut self,
        old: &[Arc<T>],
        new: &[Arc<T>],
        version: (Instant, u64),
        ground: impl Fn(DVec2) -> f64,
    ) {
        // Usual changes are one element replaced, added at the end or removed.
        let start = old
            .iter()
            .zip(new)
            .take_while(|(first, second)| Arc::ptr_eq(first, second))
            .count();
        let end = old[start..]
            .iter()
            .rev()
            .zip(new[start..].iter().rev())
            .take_while(|(first, second)| Arc::ptr_eq(first, second))
            .count();
        let old = &old[start..old.len() - end];
        let changed = &new[start..new.len() - end];
        let before: HashSet<*const T> = old.iter().map(Arc::as_ptr).collect();
        let after: HashSet<*const T> = changed.iter().map(Arc::as_ptr).collect();
        let removed: Vec<&Arc<T>> = old
            .iter()
            .filter(|element| !after.contains(&Arc::as_ptr(element)))
            .collect();
        let added: Vec<&Arc<T>> = changed
            .iter()
            .filter(|element| !before.contains(&Arc::as_ptr(element)))
            .collect();
        // After an import, all of them at once is faster.
        if added.len() + removed.len() > new.len() / 2 {
            *self = Self::new(new, version);
            return;
        }
        let mut removed_by_region: HashMap<RegionKey, HashSet<SceneryId>> = HashMap::new();
        for element in removed {
            if let Some((key, _)) = self.known.remove(&element.id()) {
                removed_by_region
                    .entry(key)
                    .or_default()
                    .insert(element.id());
            }
        }
        let mut touched: HashSet<RegionKey> = HashSet::new();
        for (key, ids) in removed_by_region {
            if let Some(region) = self.regions.get_mut(&key) {
                region
                    .elements
                    .retain(|element| !ids.contains(&element.id()));
                if let Some(outlines) = region.outlines.get_mut() {
                    outlines.retain(|(id, _)| !ids.contains(id));
                }
                region.version = version;
                touched.insert(key);
            }
        }
        for element in added {
            let key = self.add(element, version);
            if let Some(region) = self.regions.get_mut(&key)
                && let Some(outlines) = region.outlines.get_mut()
            {
                outlines.push((element.id(), Outline::of(&**element, &ground)));
            }
            touched.insert(key);
        }
        for key in touched {
            if let Some(region) = self.regions.get_mut(&key) {
                region.measure_bounds();
                if region.elements.is_empty() {
                    self.regions.remove(&key);
                }
            }
        }
    }

    /// Puts the measured outlines that stand on these tiles back on the ground.
    fn reground(
        &mut self,
        tiles: &BTreeSet<TileCoordinates>,
        version: (Instant, u64),
        ground: impl Fn(DVec2) -> f64,
    ) {
        let tiles_per_region = (REGION_SIDE / TILE_SIZE) as i32;
        let keys: HashSet<RegionKey> = tiles
            .iter()
            .map(|tile| {
                [
                    tile.east.div_euclid(tiles_per_region),
                    tile.south.div_euclid(tiles_per_region),
                ]
            })
            .collect();
        for key in keys {
            let Some(region) = self.regions.get_mut(&key) else {
                continue;
            };
            let Some(outlines) = region.outlines.get_mut() else {
                continue;
            };
            for (_, outline) in outlines {
                let Some(&first) = outline.places.first() else {
                    continue;
                };
                if !tiles.contains(&tile_of(first)) {
                    continue;
                }
                let height = ground(plan(first));
                if height != first.y {
                    for place in &mut outline.places {
                        place.y = height;
                    }
                    region.version = version;
                }
            }
        }
    }

    pub fn regions(&self) -> impl Iterator<Item = (RegionKey, &OutlineRegion<T>)> {
        self.regions.iter().map(|(&key, region)| (key, region))
    }

    pub fn element(&self, id: SceneryId) -> Option<&Arc<T>> {
        self.known.get(&id).map(|(_, element)| element)
    }

    pub fn outline(&self, id: SceneryId, ground: impl Fn(DVec2) -> f64) -> Option<&Outline> {
        let (key, _) = self.known.get(&id)?;
        let mut outlines = self.regions.get(key)?.outlines(ground).iter();
        let (_, outline) = outlines.find(|(known, _)| *known == id)?;
        Some(outline)
    }
}

/// The terrain tile of a place in world axes.
fn tile_of(place: DVec3) -> TileCoordinates {
    TileCoordinates::containing(DVec2::new(place.x, place.z))
}

#[derive(Clone, Debug)]
pub enum MarkLook {
    Signal(SignalKind),
    Sign(SignKind),
}

/// A signal or a sign, drawn beside its track or across it.
#[derive(Clone)]
pub struct TrackMark {
    pub element: ElementId,
    pub look: MarkLook,
    /// Empty for signs.
    pub name: String,
    pub place: LineSample,
    pub direction: TravelDirection,
    pub mount: SignalMount,
    /// Where names cover no other track.
    pub free_side: Side,
}

impl TrackMark {
    /// Seen from above, unit vector.
    pub fn towards_free_side(&self) -> DVec2 {
        match self.free_side {
            Side::Left => -self.place.right,
            Side::Right => self.place.right,
        }
    }
}

pub fn height_of_ground(editor: &Editor, position: DVec2) -> f64 {
    ground_height(editor.content(), editor.layers(), position)
}

/// With the earthworks of the track, as the 3D view shows it.
pub fn height_of_shown_ground(editor: &Editor, position: DVec2) -> f64 {
    shown_ground_height(editor.content(), editor.layers(), position)
}

/// How a source is drawn. Images and heights are drawn with the terrain, except for the contours of
/// the ground.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SourceLook {
    RealTracks,
    LineData,
    LinePoints,
    Buildings,
    Water,
    Contours,
}

pub fn source_look(source: &Source) -> Option<SourceLook> {
    match source.kind {
        SourceKind::Overpass if !source.vegetation.is_empty() || !source.paving.is_empty() => None,
        SourceKind::Overpass => Some(SourceLook::RealTracks),
        SourceKind::Wfs { content, .. } | SourceKind::GeoJson { content } => match content {
            FeatureContent::Buildings => Some(SourceLook::Buildings),
            FeatureContent::Water => Some(SourceLook::Water),
            FeatureContent::Signals | FeatureContent::LevelCrossings => {
                Some(SourceLook::LinePoints)
            }
            // Shown by the profile, by the kilometre points, and once it is planted.
            FeatureContent::Gradients
            | FeatureContent::LineShapes
            | FeatureContent::Vegetation
            | FeatureContent::Roads
            | FeatureContent::PavedAreas => None,
            FeatureContent::Tracks | FeatureContent::Curves => Some(SourceLook::LineData),
        },
        SourceKind::WmsElevation { .. } | SourceKind::GeoTiffElevation
            if source.elevation == ElevationContent::Ground =>
        {
            Some(SourceLook::Contours)
        }
        _ => None,
    }
}

/// The features of a source, with their identifiers.
pub struct SourceShapes {
    pub id: String,
    pub look: SourceLook,
    pub tracks: Vec<(String, Outline)>,
    pub points: Vec<(String, DVec3)>,
    pub buildings: Vec<(String, Outline)>,
    /// Of the sea, lakes and canals.
    pub shores: Vec<Outline>,
    /// In the tracks, then the buildings.
    outline_indices: HashMap<String, usize>,
}

impl SourceShapes {
    fn new(id: &str, look: SourceLook, features: &ImportedFeatures, editor: &Editor) -> Self {
        // The import is shown as it came: without the terrain layers.
        let ground = |place: DVec2| {
            let imported = editor.layers().imported_ground_height(place);
            imported.unwrap_or_else(|| height_of_ground(editor, place))
        };
        let on_ground = |place: DVec2| world(place, ground(place));
        let mut tracks: Vec<(String, Outline)> = features
            .tracks
            .iter()
            .map(|track| {
                let mut outline =
                    Outline::new(track.shape.iter().copied().map(on_ground).collect());
                // Those of OpenStreetMap would hide everything else.
                if look != SourceLook::RealTracks {
                    outline.label = track
                        .maximum_speed_kilometres_per_hour
                        .map(|speed| format!("{speed:.0} km/h"));
                }
                (track.identifier.clone(), outline)
            })
            .collect();
        tracks.extend(features.curves.iter().filter_map(|curve| {
            let radius = curve.radius?.abs();
            let (start, end) = curve
                .section
                .start_position
                .zip(curve.section.end_position)?;
            let places = [start, start.midpoint(end), end].map(on_ground).to_vec();
            let outline = Outline {
                label: Some(format!("{} m", thousands(radius, 0))),
                // Only the ends are known: a chord would look like an error of the track.
                is_drawn: false,
                ..Outline::new(places)
            };
            Some((curve.section.identifier.clone(), outline))
        }));
        let water = features.water.iter().flat_map(|water| {
            let rings = std::iter::once(&water.outline).chain(&water.holes);
            rings.map(move |ring| Outline::closed(ring, ground, 0.0))
        });
        let coastlines = features
            .coastlines
            .iter()
            .map(|line| Outline::new(line.iter().copied().map(on_ground).collect()));
        let buildings: Vec<(String, Outline)> = features
            .buildings
            .iter()
            .map(|building| {
                let height = building.height.unwrap_or(0.0);
                let outline = Outline::closed(&building.footprint, ground, height);
                (building.identifier.clone(), outline)
            })
            .collect();
        let mut outline_indices = HashMap::with_capacity(tracks.len() + buildings.len());
        for (index, (identifier, _)) in tracks.iter().chain(&buildings).enumerate() {
            outline_indices.entry(identifier.clone()).or_insert(index);
        }
        Self {
            id: id.to_owned(),
            look,
            outline_indices,
            tracks,
            points: features
                .points
                .iter()
                .filter_map(|point| Some((point.identifier.clone(), on_ground(point.position?))))
                .collect(),
            buildings,
            shores: water.chain(coastlines).collect(),
        }
    }
}

/// `1,612` or `1,612.5`.
pub fn thousands(value: f64, digits: usize) -> String {
    let text = format!("{:.digits$}", value.abs());
    let whole_length = text.find('.').unwrap_or(text.len());
    let mut grouped = String::new();
    if value < 0.0 && text.bytes().any(|byte| (b'1'..=b'9').contains(&byte)) {
        grouped.push('-');
    }
    for (index, character) in text.char_indices() {
        if index > 0 && index < whole_length && (whole_length - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(character);
    }
    grouped
}

/// Where an element is.
pub enum ElementShape {
    Track {
        segment: SegmentId,
        start: f64,
        end: f64,
    },
    Point(DVec3),
    Outline(Vec<DVec3>),
}

pub struct TrackPlace {
    pub segment: SegmentId,
    pub distance: f64,
    pub position: DVec3,
    /// On which side of the track the pointer is.
    pub side: Side,
}

pub struct SourcePlace<'a> {
    pub track: &'a Outline,
    /// Before this one of its places.
    pub next: usize,
    pub position: DVec2,
}

pub struct Overlay {
    opened_at: Instant,
    survey: Arc<Survey>,
    scenery: Arc<SceneryFile>,
    /// Under what was measured.
    terrain_layers: Arc<TerrainLayers>,
    layers_revision: u64,
    /// The last tile of the saved ground that was used.
    last_arrival: u64,
    /// Changes with anything below, except the block.
    revision: u64,
    /// The version of the overlay when each of them was last measured.
    pub buildings_version: (Instant, u64),
    pub sources_version: (Instant, u64),
    pub lines: Vec<SegmentLine>,
    /// Such as `810000, KP 96.900 to 105.500`.
    pub line_range: Option<String>,
    pub platforms: Vec<(PlatformId, Outline)>,
    pub buildings: RegionOutlines<GeneratedBuilding>,
    pub vegetation: RegionOutlines<VegetationArea>,
    pub sources: Vec<SourceShapes>,
    /// Signs first: signals are drawn over them.
    pub marks: Vec<TrackMark>,
    /// Looked for once each time the selection or the track changes.
    block: Option<(SignalId, Option<Block>)>,
}

impl Overlay {
    pub fn new(editor: &Editor) -> Self {
        let opened_at = editor.view.opened_at;
        let version = (opened_at, 0);
        let mut overlay = Self {
            opened_at,
            survey: Arc::clone(editor.survey()),
            scenery: Arc::clone(&editor.content().scenery),
            terrain_layers: Arc::clone(&editor.layers().terrain_layers),
            layers_revision: editor.layers_revision(),
            last_arrival: editor.layers().saved_ground.last_arrival(),
            revision: 0,
            buildings_version: version,
            sources_version: version,
            lines: Vec::new(),
            line_range: None,
            platforms: Vec::new(),
            buildings: RegionOutlines::new(&[], version),
            vegetation: RegionOutlines::new(&[], version),
            sources: Vec::new(),
            marks: Vec::new(),
            block: None,
        };
        overlay.measure_track(editor, &editor.survey().file);
        overlay.share_scenery();
        overlay.measure_sources(editor);
        overlay.find_block(editor);
        overlay
    }

    /// Measures again what changed. Returns true when the track or its surroundings did.
    pub fn refresh(&mut self, editor: &Editor) -> bool {
        if self.opened_at != editor.view.opened_at {
            *self = Self::new(editor);
            return true;
        }
        let was_track_empty = self.lines.is_empty();
        let is_same_import = self.layers_revision == editor.layers_revision();
        let is_same_track = Arc::ptr_eq(&self.survey, editor.survey());
        let is_same_scenery = Arc::ptr_eq(&self.scenery, &editor.content().scenery);
        self.layers_revision = editor.layers_revision();
        // At once, even during a drag: only what stands on the reshaped tiles is measured again.
        let terrain_layers = &editor.layers().terrain_layers;
        let mut reshaped = if Arc::ptr_eq(&self.terrain_layers, terrain_layers) {
            BTreeSet::new()
        } else {
            self.terrain_layers.reshaped_tiles(terrain_layers)
        };
        self.terrain_layers = Arc::clone(terrain_layers);
        // All together: measuring again after each tile would slow down every move of the camera.
        if !editor.is_loading_ground() {
            let saved_ground = &editor.layers().saved_ground;
            reshaped.extend(saved_ground.arrived_since(self.last_arrival));
            self.last_arrival = saved_ground.last_arrival();
        }
        let is_reshaped = !reshaped.is_empty();
        if !is_same_track || !is_same_scenery || !is_same_import || is_reshaped {
            self.revision += 1;
        }
        if !is_same_track || !is_same_import {
            let previous = std::mem::replace(&mut self.survey, Arc::clone(editor.survey()));
            if !is_same_import || is_reshaped {
                self.lines.clear();
            }
            self.measure_track(editor, &previous.file);
        } else if is_reshaped {
            self.reground_lines(editor, &reshaped);
        }
        // Without a source for the ground, heights come from the first track.
        let are_heights_changed = !is_same_import || was_track_empty != self.lines.is_empty();
        let previous = std::mem::replace(&mut self.scenery, Arc::clone(&editor.content().scenery));
        if are_heights_changed {
            self.share_scenery();
            self.measure_sources(editor);
        } else {
            let version = self.version();
            let ground = |position| height_of_ground(editor, position);
            if !are_same(&previous.buildings, &self.scenery.buildings) {
                let new = &self.scenery.buildings;
                self.buildings
                    .follow(&previous.buildings, new, version, ground);
                self.buildings_version = version;
            }
            if !are_same(&previous.vegetation, &self.scenery.vegetation) {
                let new = &self.scenery.vegetation;
                self.vegetation
                    .follow(&previous.vegetation, new, version, ground);
            }
            if is_reshaped {
                self.buildings.reground(&reshaped, version, ground);
                self.vegetation.reground(&reshaped, version, ground);
                self.buildings_version = version;
            }
        }
        if !is_same_track {
            self.block = None;
        }
        self.find_block(editor);
        !is_same_track || !is_same_import || is_reshaped
    }

    /// Tells whether what was drawn from the overlay is still right, even for another route.
    pub fn version(&self) -> (Instant, u64) {
        (self.opened_at, self.revision)
    }

    /// Lines measured from the same segment of `previous` are kept.
    fn measure_track(&mut self, editor: &Editor, previous: &TrackFile) {
        let track = &editor.content().track;
        let old_segments: HashMap<SegmentId, &Segment> = previous
            .segments
            .iter()
            .map(|segment| (segment.id, segment))
            .collect();
        let mut old_lines: HashMap<SegmentId, SegmentLine> =
            self.lines.drain(..).map(|line| (line.id, line)).collect();
        self.lines = track
            .segments
            .iter()
            .filter_map(|segment| {
                old_lines
                    .remove(&segment.id)
                    .filter(|_| old_segments.get(&segment.id) == Some(&segment))
                    .or_else(|| SegmentLine::new(editor, segment))
            })
            .collect();
        self.line_range = line_range(editor.layers(), &self.lines);
        self.platforms = track
            .platforms
            .iter()
            .filter_map(|platform| Some((platform.id, self.platform_outline(platform)?)))
            .collect();
        let signs = track.signs.iter().map(|sign| {
            let look = MarkLook::Sign(sign.kind.clone());
            let place = (sign.segment, sign.distance, sign.direction, sign.mount);
            (ElementId::Sign(sign.id), look, "", place)
        });
        let signals = track.signals.iter().map(|signal| {
            let look = MarkLook::Signal(signal.kind);
            let place = (
                signal.segment,
                signal.distance,
                signal.direction,
                signal.mount,
            );
            (
                ElementId::Signal(signal.id),
                look,
                signal.name.as_str(),
                place,
            )
        });
        self.marks = signs
            .chain(signals)
            .filter_map(|(element, look, name, place)| {
                let (segment, distance, direction, mount) = place;
                let place = self.line(segment)?.at(distance);
                Some(TrackMark {
                    element,
                    look,
                    name: name.to_owned(),
                    place,
                    direction,
                    mount,
                    free_side: self.free_side(segment, &place),
                })
            })
            .collect();
    }

    /// The one with the most room before another track.
    fn free_side(&self, segment: SegmentId, place: &LineSample) -> Side {
        let centre = plan(place.position);
        let room = |offset: f64| {
            let position = plan(place.beside(offset));
            self.lines
                .iter()
                .filter(|line| {
                    line.id != segment && line.bounds.expanded(NEIGHBOUR_RADIUS).contains(centre)
                })
                .flat_map(|line| &line.samples)
                .map(|sample| plan(sample.position).distance_squared(position))
                .fold(f64::INFINITY, f64::min)
        };
        if room(NEIGHBOUR_OFFSET) > room(-NEIGHBOUR_OFFSET) {
            Side::Right
        } else {
            Side::Left
        }
    }

    fn find_block(&mut self, editor: &Editor) {
        let selected = match editor.selection() {
            [ElementId::Signal(id)] => Some(*id),
            _ => None,
        };
        if self.block.as_ref().map(|(id, _)| *id) != selected {
            self.block = selected.map(|id| {
                let track = &editor.content().track;
                let block = signalling_rules().and_then(|rules| Block::new(track, id, rules));
                (id, block)
            });
        }
    }

    /// Of the only signal that is selected.
    pub fn block(&self) -> Option<&Block> {
        self.block.as_ref()?.1.as_ref()
    }

    pub fn mark(&self, element: &ElementId) -> Option<&TrackMark> {
        if !matches!(element, ElementId::Signal(_) | ElementId::Sign(_)) {
            return None;
        }
        self.marks.iter().find(|mark| mark.element == *element)
    }

    fn platform_outline(&self, platform: &Platform) -> Option<Outline> {
        let line = self.line(platform.segment)?;
        let sign = match platform.side {
            Side::Left => -1.0,
            Side::Right => 1.0,
        };
        let edge = |offset: f64| -> Vec<DVec3> {
            line.part(platform.start_distance, platform.end_distance)
                .map(|sample| sample.beside(sign * offset) + DVec3::Y * platform.height)
                .collect()
        };
        let mut places = edge(PLATFORM_EDGES.0);
        places.extend(edge(PLATFORM_EDGES.1).into_iter().rev());
        places.push(places[0]);
        Some(Outline::new(places))
    }

    /// Their outlines are measured when they are first shown.
    fn share_scenery(&mut self) {
        let version = self.version();
        self.buildings_version = version;
        self.buildings = RegionOutlines::new(&self.scenery.buildings, version);
        self.vegetation = RegionOutlines::new(&self.scenery.vegetation, version);
    }

    /// The natural ground along the track, only where it was reshaped.
    fn reground_lines(&mut self, editor: &Editor, tiles: &BTreeSet<TileCoordinates>) {
        let layers = editor.layers();
        for sample in self.lines.iter_mut().flat_map(|line| &mut line.samples) {
            if tiles.contains(&tile_of(sample.position)) {
                sample.ground = layers.ground_height(plan(sample.position));
            }
        }
    }

    fn measure_sources(&mut self, editor: &Editor) {
        self.sources_version = self.version();
        let looks: Vec<(&str, SourceLook)> = editor
            .layers()
            .iter()
            .filter_map(|(id, layer)| Some((id, source_look(&layer.source)?)))
            .collect();
        self.sources = editor
            .layers()
            .features()
            .filter_map(|(id, features)| {
                let (_, look) = looks.iter().find(|(known, _)| *known == id)?;
                Some(SourceShapes::new(id, *look, features, editor))
            })
            .collect();
    }

    pub fn line(&self, id: SegmentId) -> Option<&SegmentLine> {
        self.lines.iter().find(|line| line.id == id)
    }

    /// On the plan. Distance along the segment, and offset from it.
    pub fn nearest_line(&self, position: DVec2) -> Option<(&SegmentLine, f64, f64)> {
        let mut nearest: Option<(&SegmentLine, f64, f64)> = None;
        for line in &self.lines {
            let least = nearest.map_or(f64::INFINITY, |(.., offset)| offset.abs());
            if line.bounds.distance_to(position) > least {
                continue;
            }
            let (distance, offset) = line.nearest(position);
            if nearest.is_none() || offset.abs() < least {
                nearest = Some((line, distance, offset));
            }
        }
        nearest
    }

    /// The track under the pointer, at most this far from it on the screen.
    pub fn track_at(&self, frame: &ViewFrame, pointer: Pos2, radius: f32) -> Option<TrackPlace> {
        let visible = frame.visible_ground();
        let mut nearest: Option<(f32, TrackPlace)> = None;
        for line in self
            .lines
            .iter()
            .filter(|line| line.bounds.touches(&visible))
        {
            for pair in line.samples.windows(2) {
                let (Some(start), Some(end)) = (
                    frame.project(pair[0].position),
                    frame.project(pair[1].position),
                ) else {
                    continue;
                };
                let along = end - start;
                let share = ((pointer - start).dot(along) / along.length_sq()).clamp(0.0, 1.0);
                if share.is_nan() {
                    continue;
                }
                let offset = pointer - (start + along * share);
                if offset.length() > nearest.as_ref().map_or(radius, |(best, _)| *best) {
                    continue;
                }
                let length = pair[1].distance - pair[0].distance;
                let place = pair[0].between(&pair[1], pair[0].distance + length * f64::from(share));
                // The screen goes down: the right of a line has a positive cross product.
                let is_right = along.x * offset.y - along.y * offset.x > 0.0;
                nearest = Some((
                    offset.length(),
                    TrackPlace {
                        segment: line.id,
                        distance: place.distance,
                        position: place.position,
                        side: if is_right { Side::Right } else { Side::Left },
                    },
                ));
            }
        }
        nearest.map(|(_, place)| place)
    }

    /// The source whose tracks are laid.
    pub fn track_source(&self, editor: &Editor) -> Option<&SourceShapes> {
        let (id, _) = editor.layers().track_source()?;
        self.sources.iter().find(|source| source.id == id)
    }

    pub fn shape(&self, editor: &Editor, element: &ElementId) -> Option<ElementShape> {
        let content = editor.content();
        let segment = |id: SegmentId| content.track.segments.iter().find(|known| known.id == id);
        let on_track = |segment: SegmentId, (start, end): (f64, f64)| ElementShape::Track {
            segment,
            start,
            end,
        };
        let outline = |outline: &Outline| ElementShape::Outline(outline.places.clone());
        match element {
            ElementId::Segment(id) => Some(on_track(*id, (0.0, self.line(*id)?.length()))),
            ElementId::LayoutElement { segment: id, index } => {
                let lengths = segment(*id)?.layout.iter().map(LayoutElement::length);
                Some(on_track(*id, range_of(lengths, *index)))
            }
            ElementId::ProfileElement { segment: id, index } => {
                let lengths = segment(*id)?.profile.iter().map(ProfileElement::length);
                Some(on_track(*id, range_of(lengths, *index)))
            }
            ElementId::Handle { segment: id, index } => {
                let lengths = segment(*id)?.layout.iter().map(LayoutElement::length);
                let (distance, _) = range_of(lengths, *index);
                Some(ElementShape::Point(self.line(*id)?.at(distance).position))
            }
            ElementId::TerrainGroup(_) => None,
            ElementId::Node(id) => {
                let node = content.track.nodes.iter().find(|node| node.id == *id)?;
                let end = match node.kind {
                    NodeKind::Switch { stem, .. } => stem,
                    NodeKind::Joint(end, _) | NodeKind::TrackEnd(end) => end,
                };
                Some(ElementShape::Point(editor.survey().end_pose(end)?.position))
            }
            ElementId::Platform(id) => {
                let (_, found) = self.platforms.iter().find(|(known, _)| known == id)?;
                Some(outline(found))
            }
            ElementId::Siding(id) => {
                let mut sidings = content.yard.sidings.iter();
                let siding = sidings.find(|siding| siding.id == *id)?;
                Some(on_track(
                    siding.segment,
                    (siding.start_distance, siding.end_distance),
                ))
            }
            ElementId::Signal(_) | ElementId::Sign(_) => {
                Some(ElementShape::Point(self.mark(element)?.place.position))
            }
            ElementId::Structure(index) => {
                let structure = content.track.structures.get(*index)?;
                Some(on_track(
                    structure.segment,
                    (structure.start_distance, structure.end_distance),
                ))
            }
            ElementId::Scenery(id) => self.scenery_shape(editor, *id),
            ElementId::SourceFeature { source, feature } => {
                let shapes = self.sources.iter().find(|known| known.id == *source)?;
                let found = shapes.outline_indices.get(feature).and_then(|&index| {
                    let tracks = &shapes.tracks;
                    tracks
                        .get(index)
                        .or_else(|| shapes.buildings.get(index - tracks.len()))
                });
                if let Some((_, found)) = found {
                    return Some(outline(found));
                }
                let (_, position) = shapes.points.iter().find(|(known, _)| known == feature)?;
                Some(ElementShape::Point(*position))
            }
        }
    }

    fn scenery_shape(&self, editor: &Editor, id: SceneryId) -> Option<ElementShape> {
        let ground = |position| height_of_ground(editor, position);
        let found = self.buildings.outline(id, ground);
        if let Some(outline) = found.or_else(|| self.vegetation.outline(id, ground)) {
            return Some(ElementShape::Outline(outline.places.clone()));
        }
        if let Some(range) = self.scenery.catenary.iter().find(|range| range.id == id) {
            return Some(ElementShape::Track {
                segment: range.segment,
                start: range.start_distance,
                end: range.end_distance,
            });
        }
        let object = self.scenery.objects.iter().find(|object| object.id == id)?;
        let position = DVec2::from_array(object.position);
        let height = match object.height {
            ObjectHeight::AboveGround { metres } => height_of_ground(editor, position) + metres,
            ObjectHeight::Absolute { metres } => metres,
        };
        Some(ElementShape::Point(world(position, height)))
    }

    /// Places that surround an element. Those of a signal are its block.
    pub fn places_of(&self, editor: &Editor, element: &ElementId) -> Vec<DVec3> {
        if let Some(block) = self.block()
            && *element == ElementId::Signal(block.signal)
        {
            let lines = block.stretches.iter().filter_map(|&(segment, from, to)| {
                let line = self.line(segment)?;
                Some(line.part(from.min(to), from.max(to)))
            });
            return lines.flatten().map(|sample| sample.position).collect();
        }
        let is_chosen = |layer: &TerrainLayer| match element {
            ElementId::Scenery(id) => layer.id == *id,
            ElementId::TerrainGroup(id) => layer.group == Some(*id),
            _ => false,
        };
        let layers = editor.content().scenery.terrain_layers.iter();
        let terrain: Vec<DVec3> = layers
            .filter(|layer| is_chosen(layer))
            .flat_map(|layer| footprint(&layer.shape))
            .map(|place| {
                let place = DVec2::from_array(place);
                world(place, height_of_ground(editor, place))
            })
            .collect();
        if !terrain.is_empty() {
            return terrain;
        }
        match self.shape(editor, element) {
            Some(ElementShape::Track {
                segment,
                start,
                end,
            }) => self.line(segment).map_or_else(Vec::new, |line| {
                line.part(start, end)
                    .map(|sample| sample.position)
                    .collect()
            }),
            Some(ElementShape::Point(position)) => vec![position],
            Some(ElementShape::Outline(places)) => places,
            None => Vec::new(),
        }
    }
}

impl SourceShapes {
    /// The nearest place of its tracks, at most this far.
    pub fn nearest_track(&self, position: DVec2, radius: f64) -> Option<SourcePlace<'_>> {
        let mut nearest = None;
        let mut least_distance = radius;
        for (_, track) in &self.tracks {
            if !track.is_drawn || !track.bounds.expanded(radius).contains(position) {
                continue;
            }
            for (index, pair) in track.places.windows(2).enumerate() {
                let (start, end) = (plan(pair[0]), plan(pair[1]));
                let place = start.lerp(end, share_along(start, end, position));
                let distance = place.distance(position);
                if distance <= least_distance {
                    least_distance = distance;
                    nearest = Some(SourcePlace {
                        track,
                        next: index + 1,
                        position: place,
                    });
                }
            }
        }
        nearest
    }
}

/// Start and end of a piece. The number of pieces gives the end of the last one, twice.
fn range_of(lengths: impl Iterator<Item = f64>, index: usize) -> (f64, f64) {
    let mut start = 0.0;
    for (number, length) in lengths.enumerate() {
        if number == index {
            return (start, start + length);
        }
        start += length;
    }
    (start, start)
}

/// The first ones win the room.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum LabelKind {
    Selected,
    Error,
    Warning,
    Station,
    Signal,
    Source,
    Kilometre,
}

#[derive(Clone, Debug)]
pub struct Label {
    pub text: String,
    pub kind: LabelKind,
    pub centre: Pos2,
    pub size: Vec2,
}

impl Label {
    pub fn rect(&self) -> Rect {
        Rect::from_center_size(self.centre, self.size)
    }
}

/// Leaves out the labels that would cover a more important one or a drawing, or stick out of the
/// view. Only the selection may cover a drawing.
pub fn place_labels(mut labels: Vec<Label>, drawings: &[Rect], view: Rect) -> Vec<Label> {
    labels.sort_by_key(|label| label.kind);
    let mut placed: Vec<Label> = Vec::new();
    for label in labels {
        // One point between two labels.
        let rect = label.rect().expand2(vec2(1.0, 1.0));
        let covers_drawing = label.kind != LabelKind::Selected
            && drawings.iter().any(|drawing| drawing.intersects(rect));
        let is_free = !covers_drawing
            && view.contains_rect(rect)
            && placed.iter().all(|other| {
                let is_far_enough = label.kind != LabelKind::Kilometre
                    || other.kind != LabelKind::Kilometre
                    || other.centre.distance(label.centre) >= KILOMETRE_LABEL_SPACING;
                is_far_enough && !other.rect().intersects(rect)
            });
        if is_free {
            placed.push(label);
        }
    }
    placed
}

#[cfg(test)]
mod tests {
    use egui::pos2;

    use super::*;

    #[test]
    fn important_labels_push_the_others_away() {
        let view = Rect::from_min_size(Pos2::ZERO, vec2(500.0, 300.0));
        let label = |text: &str, kind: LabelKind, x: f32, y: f32| Label {
            text: text.to_owned(),
            kind,
            centre: pos2(x, y),
            size: vec2(50.0, 19.0),
        };
        let placed = place_labels(
            vec![
                label("97.6", LabelKind::Kilometre, 200.0, 100.0),
                label("97.7", LabelKind::Kilometre, 200.0, 150.0),
                label("97.8", LabelKind::Kilometre, 200.0, 170.0),
                label("Gap", LabelKind::Error, 230.0, 105.0),
                label("Bridge missing?", LabelKind::Warning, 260.0, 110.0),
                label("Outside", LabelKind::Selected, 490.0, 200.0),
                label("C721", LabelKind::Signal, 300.0, 200.0),
            ],
            &[Rect::from_center_size(
                pos2(320.0, 200.0),
                Vec2::splat(26.0),
            )],
            view,
        );
        let texts: Vec<&str> = placed.iter().map(|label| label.text.as_str()).collect();
        assert_eq!(texts, ["Gap", "97.7"]);
    }

    #[test]
    fn changing_one_area_only_changes_its_region() {
        let area = |id: u32, east: f64| {
            Arc::new(VegetationArea {
                id: SceneryId(id),
                outline: vec![[east, 0.0], [east + 10.0, 0.0], [east, 10.0]],
                holes: Vec::new(),
                plants: Vec::new(),
                plants_per_hectare: 0.0,
                source: None,
                is_edited: false,
                priority: 0,
            })
        };
        let ground = |position: DVec2| position.x / 1000.0;
        let opened_at = Instant::now();
        let old: Vec<_> = (0..12).map(|id| area(id, id as f64 * 3000.0)).collect();
        let mut new = old.clone();
        new[4] = area(4, 12_500.0);
        let sorted = |outlines: &RegionOutlines<VegetationArea>| {
            let mut found: Vec<_> = outlines
                .regions()
                .flat_map(|(key, region)| {
                    let outlines = region.outlines(ground).iter();
                    outlines.map(move |(id, outline)| (id.0, key, outline.places.clone()))
                })
                .collect();
            found.sort_by_key(|(id, ..)| *id);
            found
        };
        let mut followed = RegionOutlines::new(&old, (opened_at, 0));
        // Measures them all, so that the change has outlines to follow.
        sorted(&followed);
        followed.follow(&old, &new, (opened_at, 1), ground);
        let fresh = RegionOutlines::new(&new, (opened_at, 1));
        assert_eq!(sorted(&followed), sorted(&fresh));
        for (key, region) in followed.regions() {
            assert_eq!(region.version.1, u64::from(key == [1, 0]), "{key:?}");
        }
    }
}
