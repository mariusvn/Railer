//! What the editor draws over the 3D view, in world axes. Measured once after each change: a frame
//! only has to project it.

use std::sync::Arc;
use std::time::Instant;

use egui::{Pos2, Rect, Vec2, vec2};
use glam::{DVec2, DVec3};
use railer_import::{ElevationContent, FeatureContent, ImportedFeatures, Source, SourceKind};
use railer_sim::format::scenery::{ObjectHeight, SceneryFile, SceneryId};
use railer_sim::format::track::{
    LayoutElement, NodeKind, Platform, PlatformId, ProfileElement, Segment, SegmentId, Side,
    SignKind, SignalId, SignalKind, SignalMount, TravelDirection,
};

use super::elements::{ElementId, PLATFORM_EDGES, ground_height};
use super::layers::Layers;
use super::signals::{Block, signalling_rules};
use super::survey::{Survey, plan, world};
use super::view::{Bounds, ViewFrame};
use super::{Editor, are_same};
use crate::track_mesh::BALLAST_FOOT;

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

    fn closed(corners: &[DVec2], editor: &Editor, height: f64) -> Self {
        let ground = corners
            .first()
            .map_or(0.0, |&corner| height_of_ground(editor, corner));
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
}

fn corners(outline: &[[f64; 2]]) -> Vec<DVec2> {
    outline.iter().copied().map(DVec2::from_array).collect()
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
}

impl SourceShapes {
    fn new(id: &str, look: SourceLook, features: &ImportedFeatures, editor: &Editor) -> Self {
        let on_ground = |place: DVec2| world(place, height_of_ground(editor, place));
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
            rings.map(move |ring| Outline::closed(ring, editor, 0.0))
        });
        let coastlines = features
            .coastlines
            .iter()
            .map(|line| Outline::new(line.iter().copied().map(on_ground).collect()));
        Self {
            id: id.to_owned(),
            look,
            tracks,
            points: features
                .points
                .iter()
                .filter_map(|point| Some((point.identifier.clone(), on_ground(point.position?))))
                .collect(),
            buildings: features
                .buildings
                .iter()
                .map(|building| {
                    let height = building.height.unwrap_or(0.0);
                    let outline = Outline::closed(&building.footprint, editor, height);
                    (building.identifier.clone(), outline)
                })
                .collect(),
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
    layers_revision: u64,
    /// Changes with anything below, except the block.
    revision: u64,
    /// The version of the overlay when each of them was last measured.
    pub buildings_version: (Instant, u64),
    pub vegetation_version: (Instant, u64),
    pub sources_version: (Instant, u64),
    pub lines: Vec<SegmentLine>,
    /// Such as `810000, KP 96.900 to 105.500`.
    pub line_range: Option<String>,
    pub platforms: Vec<(PlatformId, Outline)>,
    pub buildings: Vec<(SceneryId, Outline)>,
    pub vegetation: Vec<(SceneryId, Outline)>,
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
            layers_revision: editor.layers_revision(),
            revision: 0,
            buildings_version: version,
            vegetation_version: version,
            sources_version: version,
            lines: Vec::new(),
            line_range: None,
            platforms: Vec::new(),
            buildings: Vec::new(),
            vegetation: Vec::new(),
            sources: Vec::new(),
            marks: Vec::new(),
            block: None,
        };
        overlay.measure_track(editor);
        overlay.measure_buildings(editor);
        overlay.measure_vegetation(editor);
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
        if !is_same_track || !is_same_scenery || !is_same_import {
            self.revision += 1;
        }
        if !is_same_track || !is_same_import {
            self.survey = Arc::clone(editor.survey());
            self.measure_track(editor);
        }
        // Without a source for the ground, heights come from the first track.
        let are_heights_changed = !is_same_import || was_track_empty != self.lines.is_empty();
        if !is_same_scenery || are_heights_changed {
            let scenery = Arc::clone(&editor.content().scenery);
            let previous = std::mem::replace(&mut self.scenery, scenery);
            if are_heights_changed || !are_same(&previous.buildings, &self.scenery.buildings) {
                self.measure_buildings(editor);
            }
            if are_heights_changed || !are_same(&previous.vegetation, &self.scenery.vegetation) {
                self.measure_vegetation(editor);
            }
        }
        if are_heights_changed {
            self.measure_sources(editor);
        }
        if !is_same_track {
            self.block = None;
        }
        self.find_block(editor);
        !is_same_track || !is_same_import
    }

    /// Tells whether what was drawn from the overlay is still right, even for another route.
    pub fn version(&self) -> (Instant, u64) {
        (self.opened_at, self.revision)
    }

    fn measure_track(&mut self, editor: &Editor) {
        let track = &editor.content().track;
        self.lines = track
            .segments
            .iter()
            .filter_map(|segment| SegmentLine::new(editor, segment))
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

    fn measure_buildings(&mut self, editor: &Editor) {
        self.buildings_version = self.version();
        self.buildings = self
            .scenery
            .buildings
            .iter()
            .map(|building| {
                let footprint = corners(&building.footprint);
                let outline = Outline::closed(&footprint, editor, building.height);
                (building.id, outline)
            })
            .collect();
    }

    fn measure_vegetation(&mut self, editor: &Editor) {
        self.vegetation_version = self.version();
        self.vegetation = self
            .scenery
            .vegetation
            .iter()
            .map(|area| {
                (
                    area.id,
                    Outline::closed(&corners(&area.outline), editor, 0.0),
                )
            })
            .collect();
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
                let mut outlines = shapes.tracks.iter().chain(&shapes.buildings);
                if let Some((_, found)) = outlines.find(|(known, _)| known == feature) {
                    return Some(outline(found));
                }
                let (_, position) = shapes.points.iter().find(|(known, _)| known == feature)?;
                Some(ElementShape::Point(*position))
            }
        }
    }

    fn scenery_shape(&self, editor: &Editor, id: SceneryId) -> Option<ElementShape> {
        let mut outlines = self.buildings.iter().chain(&self.vegetation);
        if let Some((_, outline)) = outlines.find(|(known, _)| *known == id) {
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
}
