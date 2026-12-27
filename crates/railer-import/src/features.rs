//! Vector data in plain structures: tracks, railway points, buildings and line sections.

use anyhow::{Context, bail, ensure};
use glam::DVec2;
use railer_sim::format::route::Projection;

use crate::download::Downloader;
use crate::projection::{Area, Converter};
use crate::source::{Planting, Source, SourceKind, Surface};
use crate::{geojson, overpass};

/// Stops a service that ignores the page asked and would answer forever.
const MOST_PAGES: usize = 200;

/// A source fills one or two lists. Features outside the area are left out without a word, the
/// ones that cannot be used are in `skipped`.
#[derive(Clone, Debug, Default)]
pub struct ImportedFeatures {
    pub tracks: Vec<Track>,
    pub points: Vec<RailwayPoint>,
    pub buildings: Vec<Building>,
    pub water: Vec<WaterArea>,
    pub vegetation: Vec<PlantedArea>,
    pub roads: Vec<Road>,
    pub paved_areas: Vec<PavedArea>,
    /// The sea is on the right of each line. Lines that meet share exactly the same position.
    pub coastlines: Vec<Vec<DVec2>>,
    pub gradients: Vec<GradientSection>,
    pub curves: Vec<CurveSection>,
    pub line_shapes: Vec<LineShape>,
    pub skipped: Vec<SkippedFeature>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SkippedFeature {
    pub identifier: String,
    pub reason: String,
}

/// Whole even when it goes beyond the area. Missing information is `None` or empty.
#[derive(Clone, Debug)]
pub struct Track {
    pub identifier: String,
    /// Tracks that meet share exactly the same position. So do switches and their tracks.
    pub shape: Vec<DVec2>,
    pub name: Option<String>,
    /// Line codes never start with a zero, because sources disagree about it.
    pub line: Option<String>,
    /// Name or number of the track on its line.
    pub track: Option<String>,
    /// For example `siding`, `yard` or `crossover`. `None` on running lines.
    pub service: Option<String>,
    /// Several values on a track with more than two rails.
    pub gauges_millimetres: Vec<f64>,
    /// For example `contact_line`, `rail` or `no`.
    pub electrification: Option<String>,
    pub voltages: Vec<f64>,
    /// In hertz, 0 for direct current.
    pub frequency: Option<f64>,
    pub maximum_speed_kilometres_per_hour: Option<f64>,
    pub structure: Option<TrackStructure>,
    /// Order of the tracks that cross, 0 on the ground.
    pub layer: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrackStructure {
    Ground,
    Bridge,
    Tunnel,
}

#[derive(Clone, Debug)]
pub struct RailwayPoint {
    pub identifier: String,
    pub kind: RailwayPointKind,
    /// When `None`, the point has a line and a kilometre point, to be placed with
    /// [`KilometreReference`](crate::KilometreReference).
    pub position: Option<DVec2>,
    /// Text on the plate, or name of the station.
    pub name: Option<String>,
    /// Code of the source, for example `CARRE` for an SNCF signal.
    pub category: Option<String>,
    pub line: Option<String>,
    pub line_part: Option<String>,
    pub track: Option<String>,
    /// In metres.
    pub kilometre_point: Option<f64>,
    pub direction: Option<RunningDirection>,
    pub side: Option<Side>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RailwayPointKind {
    Switch,
    /// Two tracks that cross without a switch.
    TrackCrossing,
    BufferStop,
    Derailer,
    LevelCrossing,
    /// A signal or a lineside sign.
    Signal,
    Station,
    StopPosition,
    KilometrePost,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RunningDirection {
    IncreasingKilometrePoints,
    DecreasingKilometrePoints,
    Both,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    Left,
    Right,
    Above,
}

/// Rings do not repeat their first point. They turn either way.
#[derive(Clone, Debug)]
pub struct Building {
    pub identifier: String,
    pub footprint: Vec<DVec2>,
    pub holes: Vec<Vec<DVec2>>,
    pub height: Option<f64>,
    pub name: Option<String>,
    pub usage: Option<String>,
}

/// Permanent water on the ground. Rings do not repeat their first point. They turn either way.
#[derive(Clone, Debug)]
pub struct WaterArea {
    pub identifier: String,
    pub outline: Vec<DVec2>,
    /// Islands.
    pub holes: Vec<Vec<DVec2>>,
}

/// Whole even when it goes beyond the area. Rings do not repeat their first point. They turn either
/// way.
#[derive(Clone, Debug)]
pub struct PlantedArea {
    /// Those of the other pieces of a feature end with their number.
    pub identifier: String,
    pub outline: Vec<DVec2>,
    /// Clearings.
    pub holes: Vec<Vec<DVec2>>,
    pub planting: Planting,
}

/// Whole even when it goes beyond the area.
#[derive(Clone, Debug)]
pub struct Road {
    pub identifier: String,
    /// Roads that meet share exactly the same position.
    pub shape: Vec<DVec2>,
    pub surface: Surface,
    /// Of the carriageway, in metres.
    pub width: f64,
    pub lane_count: Option<u8>,
    /// From 1 for the main roads of the country to 6 for paths.
    pub importance: Option<u8>,
}

/// Whole even when it goes beyond the area. Rings do not repeat their first point. They turn either
/// way.
#[derive(Clone, Debug)]
pub struct PavedArea {
    /// Those of the other pieces of a feature end with their number.
    pub identifier: String,
    pub outline: Vec<DVec2>,
    pub holes: Vec<Vec<DVec2>>,
    pub surface: Surface,
}

/// Part of a line between two kilometre points, in metres, `start` before `end`.
#[derive(Clone, Debug)]
pub struct LineSection {
    pub identifier: String,
    pub line: String,
    pub line_part: Option<String>,
    pub track: Option<String>,
    pub start_kilometre_point: f64,
    pub end_kilometre_point: f64,
    pub start_position: Option<DVec2>,
    pub end_position: Option<DVec2>,
}

#[derive(Clone, Debug)]
pub struct GradientSection {
    pub section: LineSection,
    /// Positive uphill, going towards increasing kilometre points.
    pub per_mille: f64,
}

#[derive(Clone, Debug)]
pub struct CurveSection {
    pub section: LineSection,
    /// In metres, positive to the right going towards increasing kilometre points. `None` when
    /// straight.
    pub radius: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct LineShape {
    pub identifier: String,
    pub line: String,
    pub line_part: Option<String>,
    pub name: Option<String>,
    /// In metres, at the first and last points of the shape.
    pub start_kilometre_point: f64,
    pub end_kilometre_point: f64,
    pub shape: Vec<DVec2>,
}

impl ImportedFeatures {
    /// Positions of kilometre points on a line, to calibrate a
    /// [`KilometreReference`](crate::KilometreReference).
    pub fn known_kilometre_points(&self, line: &LineShape) -> Vec<(f64, DVec2)> {
        let on_line = |code: &str, part: &Option<String>| {
            code == line.line
                && (part.is_none() || line.line_part.is_none() || *part == line.line_part)
        };
        let points = self
            .points
            .iter()
            .filter(|point| {
                point
                    .line
                    .as_deref()
                    .is_some_and(|code| on_line(code, &point.line_part))
            })
            .map(|point| (point.kilometre_point, point.position));
        let section_ends = self
            .gradients
            .iter()
            .map(|gradient| &gradient.section)
            .chain(self.curves.iter().map(|curve| &curve.section))
            .filter(|section| on_line(&section.line, &section.line_part))
            .flat_map(|section| {
                [
                    (Some(section.start_kilometre_point), section.start_position),
                    (Some(section.end_kilometre_point), section.end_position),
                ]
            });
        points
            .chain(section_ends)
            .filter_map(|(kilometre_point, position)| Some((kilometre_point?, position?)))
            .collect()
    }

    fn append(&mut self, other: Self) {
        self.tracks.extend(other.tracks);
        self.points.extend(other.points);
        self.buildings.extend(other.buildings);
        self.water.extend(other.water);
        self.vegetation.extend(other.vegetation);
        self.roads.extend(other.roads);
        self.paved_areas.extend(other.paved_areas);
        self.coastlines.extend(other.coastlines);
        self.gradients.extend(other.gradients);
        self.curves.extend(other.curves);
        self.line_shapes.extend(other.line_shapes);
        self.skipped.extend(other.skipped);
    }
}

pub fn import_features(
    downloader: &Downloader,
    source: &Source,
    route: &Projection,
    area: &Area,
) -> anyhow::Result<ImportedFeatures> {
    import(downloader, source, route, area).with_context(|| format!("source `{}`", source.id))
}

fn import(
    downloader: &Downloader,
    source: &Source,
    route: &Projection,
    area: &Area,
) -> anyhow::Result<ImportedFeatures> {
    let converter = Converter::new(source.projection, route)?;
    let bounding_box = converter.source_bounds(area)?.placeholder_values();
    match source.kind {
        SourceKind::Overpass => downloader.fetch(source, &bounding_box, |bytes| {
            overpass::parse(bytes, source, &converter, area)
        }),
        SourceKind::GeoJson { content } => downloader
            .fetch(source, &bounding_box, |bytes| {
                geojson::parse(bytes, source, content, &converter, area)
            })
            .map(|page| page.features),
        SourceKind::Wfs {
            content,
            features_per_request,
        } => {
            let mut features = ImportedFeatures::default();
            let mut start = 0;
            for _ in 0..MOST_PAGES {
                let mut values = bounding_box.to_vec();
                values.push(("start", start.to_string()));
                values.push(("count", features_per_request.to_string()));
                let page = downloader.fetch(source, &values, |bytes| {
                    geojson::parse(bytes, source, content, &converter, area)
                })?;
                features.append(page.features);
                start += page.feature_count;
                if page.feature_count == 0 || page.matched_count.is_some_and(|count| start >= count)
                {
                    return Ok(features);
                }
            }
            bail!("area: still incomplete after {MOST_PAGES} requests, expected a smaller area")
        }
        _ => bail!("kind: expected vector data"),
    }
}

/// Removes the repeated last point.
pub(crate) fn ring(mut points: Vec<DVec2>) -> anyhow::Result<Vec<DVec2>> {
    ensure!(
        points.len() >= 4 && points.first() == points.last(),
        "expected a closed outline of 3 corners or more"
    );
    points.pop();
    Ok(points)
}

/// The first piece of a feature keeps its identifier.
pub(crate) fn piece_identifier(identifier: &str, index: usize) -> String {
    match index {
        0 => identifier.to_owned(),
        _ => format!("{identifier}/{index}"),
    }
}

/// Without the leading zeros, which some sources drop.
pub(crate) fn line_code(text: &str) -> String {
    text.trim_start_matches('0').to_owned()
}
