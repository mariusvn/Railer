//! Imports real data on a background thread. Nothing is contacted before `ImportJob::start`, which
//! only takes a plan the author has seen.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;

use anyhow::{Context, ensure};
use glam::{DVec2, Vec2, dvec2};
use railer_import::{
    Area, Converter, Downloader, ElevationContent, ElevationGrid, FeatureContent, ImportedFeatures,
    LandCover, Source, SourceFile, SourceKind, Surface, import_elevation, import_features,
    import_image, import_land_cover, is_downloaded, raster_addresses,
};
use railer_sim::format::read_file;
use railer_sim::format::route::Projection;
use serde::Serialize;
use serde_json::Value;

use super::layers::{Layer, LayerData, found_text, short_reason};
use super::workspace::ImportRequest;
use railer_play::simulation::ensure_content_name;
use railer_scenery::terrain::{
    Elevation, FINEST_INTERVALS, GroundSurface, KnownTree, LAND_SIDE, LandKind, PavedArea,
    PavedSource, Road, TILE_SIZE, TerrainFolder, TileCoordinates, TileLand, WaterShapes,
    build_natural_tiles,
};

const SOURCE_FOLDER: &str = "content/sources";
const DOWNLOAD_FOLDER: &str = "content-packs/editor/downloads";
const WGS84: u16 = 4326;
/// Square kilometres. The first section, from Vic-Mireval to Sète, takes 120.
const LARGEST_AREA: f64 = 200.0;
const SMALLEST_MARGIN: f64 = 100.0;
const LARGEST_CORRIDOR: f64 = 3000.0;
const LARGEST_HORIZON: f64 = 30_000.0;
/// Each one takes up to 40 MB on the graphics card. The first section has 61.
const MOST_DETAILED_TILES: usize = 150;

/// Metres from the track. The finest ground, the best photos, and what stands on the ground, are
/// only read there.
const TRACKSIDE: f64 = 300.0;
/// Metres from the track, up to which distant tiles have more details. Farther away, only the shape
/// of the hills matters.
const NEAR_DISTANCE: f64 = 2500.0;
/// Between two places from which the distance of the tiles is measured, in metres.
const TRACK_STEP: f64 = 50.0;
/// Elevations with larger pixels, in metres, are read as far as the horizon.
const LARGEST_DETAILED_PIXEL: f64 = 0.9;
/// Tiles along one side of the squares in which distant data is read together.
const BLOCK_SIDE: i32 = 8;
/// Read at the same time. Each one sends up to 4 requests at once.
const PLACES_AT_ONCE: usize = 4;

/// Measured around Frontignan, only to announce a size. Megabytes per square kilometre.
const BUILDINGS_SIZE: f64 = 0.22;
const WATER_SIZE: f64 = 0.004;
const VEGETATION_SIZE: f64 = 0.075;
const WETLANDS_SIZE: f64 = 0.0008;
const ROADS_SIZE: f64 = 0.055;
const CAR_PARKS_SIZE: f64 = 0.0004;
const PAVED_AREAS_SIZE: f64 = 0.0025;
const TRACKS_SIZE: f64 = 0.02;
const COASTLINE_SIZE: f64 = 0.0002;
const OTHER_FEATURES_SIZE: f64 = 0.01;
/// From the importance that the IGN gives to roads, 1 being the highest.
const MAIN_ROAD_IMPORTANCE: u8 = 3;
const OLD_ROAD_IMPORTANCE: u8 = 5;
/// Bytes per pixel.
const ELEVATION_SIZE: f64 = 4.0;
const IMAGE_SIZE: f64 = 0.22;
/// A few flat colours compress well.
const LAND_COVER_SIZE: f64 = 0.05;
/// Metres above the ground. Lower is not a tree, higher is a mast or a crane.
const TREE_HEIGHTS: std::ops::RangeInclusive<f32> = 1.2..=35.0;
/// Metres. A top that differs this little from all around it is a roof or a bridge deck.
const FLAT_DIFFERENCE: f32 = 0.25;
/// Radius of the crown of the plant models, as a share of their height, and its limits in metres.
const CROWN_SHARE: f32 = 0.45;
const SMALLEST_CROWN: f32 = 2.0;
const LARGEST_CROWN: f32 = 5.5;
/// Real crowns can be this many times wider, with lower edges.
const CROWN_EDGE: f64 = 1.5;
/// Before the track is laid, tiles are counted along a straight line, which is shorter.
const STRAIGHT_LINE_EXCESS: f64 = 1.2;

/// What an import would do, to be shown before anything is sent.
pub struct ImportPlan {
    /// To confirm this plan and no other.
    pub number: u32,
    pub request: ImportRequest,
    pub area: Area,
    pub projection: Projection,
    pub sources: Vec<PlannedSource>,
    /// The terrain tiles, with the distance from each one to the track, in metres.
    tiles: BTreeMap<TileCoordinates, f64>,
    /// Places along the tracks of the route, `TRACK_STEP` apart at most.
    laid_places: Vec<DVec2>,
    /// Otherwise, the import looks for the tracks of the sources.
    is_track_laid: bool,
}

pub struct PlannedSource {
    pub source: Source,
    /// Nothing for a file of this computer.
    pub host: Option<String>,
    /// `None` when the source file does not say.
    pub estimated_megabytes: Option<f64>,
    /// Already downloaded: the server will not be contacted.
    pub is_on_disk: bool,
}

/// One of the sources being imported.
#[derive(Clone, Debug, Serialize)]
pub struct SourceProgress {
    pub id: String,
    pub name: String,
    pub estimated_megabytes: Option<f64>,
    pub state: SourceState,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceState {
    Waiting,
    /// From 0 to 1. Data that comes in one piece stays at 0.
    Reading {
        progress: f64,
    },
    Done {
        found: String,
        skipped: Vec<Skipped>,
    },
    Failed {
        error: String,
    },
}

#[derive(Clone, Debug, Serialize)]
pub struct Skipped {
    pub identifier: String,
    /// In a few words.
    pub reason: String,
    pub detail: String,
}

enum JobEvent {
    State(usize, SourceState),
    Layer(Arc<Layer>),
    /// Something that belongs to no source went wrong.
    Error(String),
}

pub struct ImportJob {
    pub request: ImportRequest,
    pub area: Area,
    pub sources: Vec<SourceProgress>,
    pub errors: Vec<String>,
    /// Reads the data of an earlier import again, without any network access.
    pub is_offline: bool,
    pub is_finished: bool,
    cancelled: Arc<AtomicBool>,
    events: mpsc::Receiver<JobEvent>,
}

/// The centre of the route for an area, rounded to something readable.
pub fn central_projection(request: &ImportRequest) -> Projection {
    let middle = |axis: usize| {
        let middle = f64::midpoint(request.first_point[axis], request.second_point[axis]);
        (middle * 100.0).round() / 100.0
    };
    Projection {
        central_latitude_degrees: middle(0),
        central_longitude_degrees: middle(1),
    }
}

pub fn check_request(request: &ImportRequest) -> anyhow::Result<()> {
    for (name, [latitude, longitude]) in [
        ("first_point", request.first_point),
        ("second_point", request.second_point),
    ] {
        ensure!(
            latitude.abs() < 90.0 && longitude.abs() <= 180.0,
            "{name}: expected latitude, then longitude, in degrees"
        );
    }
    ensure!(
        request.margin_metres.is_finite() && request.margin_metres >= SMALLEST_MARGIN,
        "margin_metres: expected at least {SMALLEST_MARGIN}, got {}",
        request.margin_metres
    );
    ensure!(
        (TRACKSIDE..=LARGEST_CORRIDOR).contains(&request.corridor_metres),
        "corridor_metres: expected {TRACKSIDE} to {LARGEST_CORRIDOR}, got {}",
        request.corridor_metres
    );
    ensure!(
        (request.corridor_metres..=LARGEST_HORIZON).contains(&request.horizon_metres),
        "horizon_metres: expected {} to {LARGEST_HORIZON}, got {}",
        request.corridor_metres,
        request.horizon_metres
    );
    Ok(())
}

impl ImportPlan {
    /// Only reads files of this computer. `laid_tracks` is empty before the track is laid.
    pub fn new(
        number: u32,
        request: ImportRequest,
        projection: Projection,
        laid_tracks: Vec<Vec<DVec2>>,
    ) -> anyhow::Result<Self> {
        check_request(&request)?;
        ensure_content_name(&request.source_file).context("source_file")?;
        let source_path = Path::new(SOURCE_FOLDER)
            .join(&request.source_file)
            .with_extension("ron");
        let source_file: SourceFile = read_file(&source_path)?;

        let converter = Converter::new(WGS84, &projection)?;
        let place =
            |[latitude, longitude]: [f64; 2]| converter.source_to_route(dvec2(longitude, latitude));
        let (first, second) = (place(request.first_point)?, place(request.second_point)?);
        let margin = DVec2::splat(request.margin_metres);
        let (minimum, maximum) = (first.min(second) - margin, first.max(second) + margin);
        let area = Area {
            west: minimum.x,
            south: minimum.y,
            east: maximum.x,
            north: maximum.y,
        };
        let size = square_kilometres(&area);
        ensure!(
            size <= LARGEST_AREA,
            "the area is {size:.0} km², the largest is {LARGEST_AREA} km²"
        );

        let laid_places: Vec<DVec2> = laid_tracks.iter().flat_map(|track| places(track)).collect();
        let is_track_laid = [first, second].iter().all(|point| {
            laid_places
                .iter()
                .any(|place| place.distance(*point) <= request.corridor_metres)
        });
        let straight_line = if is_track_laid {
            Vec::new()
        } else {
            places(&[first, second])
        };
        let tiles = surrounding_tiles(&[&laid_places, &straight_line], &area, &request);
        let detailed_count = tiles_within(&tiles, TRACKSIDE).len();
        ensure!(
            detailed_count <= MOST_DETAILED_TILES,
            "{detailed_count} km² around the track would be detailed, the most is {MOST_DETAILED_TILES}: choose points closer to each other"
        );
        let downloaded_names = downloaded_sources(Path::new(DOWNLOAD_FOLDER));

        if let Some(chosen) = &request.sources {
            for id in chosen {
                ensure!(
                    source_file.sources.iter().any(|source| source.id == *id),
                    "sources: {id:?} is not in {}",
                    source_path.display()
                );
            }
        }
        let sources: Vec<PlannedSource> = source_file
            .sources
            .into_iter()
            .filter(|source| {
                request
                    .sources
                    .as_ref()
                    .is_none_or(|chosen| chosen.contains(&source.id))
            })
            .map(|source| {
                let is_whole_file = !source.address.contains('{');
                let reads = raster_reads(&source, &tiles, request.corridor_metres);
                let estimated_megabytes =
                    if is_whole_file && downloaded_names.contains(&source.name) {
                        Some(0.0)
                    } else if is_wms(&source) {
                        let excess = if is_track_laid {
                            1.0
                        } else {
                            STRAIGHT_LINE_EXCESS
                        };
                        Some(raster_megabytes(&source, &projection, &reads)? * excess)
                    } else {
                        features_megabytes(&source, &feature_area(&source, &area, &request))
                    };
                Ok(PlannedSource {
                    host: host(&source.address),
                    is_on_disk: estimated_megabytes == Some(0.0) && host(&source.address).is_some(),
                    estimated_megabytes,
                    source,
                })
            })
            .collect::<anyhow::Result<_>>()?;
        ensure!(!sources.is_empty(), "sources: expected at least one");
        Ok(Self {
            number,
            request,
            area,
            projection,
            sources,
            tiles,
            laid_places,
            is_track_laid,
        })
    }

    /// Square kilometres of terrain, and how many of them are detailed.
    pub fn terrain_size(&self) -> (usize, usize) {
        let detailed = tiles_within(&self.tiles, TRACKSIDE);
        (self.tiles.len(), detailed.len())
    }

    /// Those that will receive a request, with what each one is expected to send.
    pub fn hosts(&self) -> BTreeMap<&str, f64> {
        let mut hosts = BTreeMap::new();
        for planned in self.sources.iter().filter(|planned| !planned.is_on_disk) {
            if let Some(host) = &planned.host {
                *hosts.entry(host.as_str()).or_default() +=
                    planned.estimated_megabytes.unwrap_or(0.0);
            }
        }
        hosts
    }
}

fn square_kilometres(area: &Area) -> f64 {
    area.width() * area.height() / 1e6
}

/// Of a network address.
fn host(address: &str) -> Option<String> {
    let (_, after_scheme) = address.split_once("://")?;
    let end = after_scheme.find(['/', '?']).unwrap_or(after_scheme.len());
    Some(after_scheme[..end].to_owned())
}

/// Names of the sources in the download cache, which describes each file it holds.
fn downloaded_sources(cache: &Path) -> BTreeSet<String> {
    let Ok(entries) = fs::read_dir(cache) else {
        return BTreeSet::new();
    };
    entries
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let is_description = path.extension()? == "json";
            if !is_description || !path.with_extension("data").exists() {
                return None;
            }
            let description: Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
            Some(description["source"].as_str()?.to_owned())
        })
        .collect()
}

fn is_wms(source: &Source) -> bool {
    matches!(
        source.kind,
        SourceKind::WmsImage { .. }
            | SourceKind::WmsLandCover { .. }
            | SourceKind::WmsElevation { .. }
    )
}

fn is_image(source: &Source) -> bool {
    matches!(
        source.kind,
        SourceKind::WmsImage { .. } | SourceKind::GeoTiffImage
    )
}

fn is_raster(source: &Source) -> bool {
    !matches!(
        source.kind,
        SourceKind::Wfs { .. } | SourceKind::Overpass | SourceKind::GeoJson { .. }
    )
}

fn is_detailed_elevation(source: &Source) -> bool {
    matches!(source.kind, SourceKind::WmsElevation { pixel_size, .. } if pixel_size < LARGEST_DETAILED_PIXEL)
}

/// Along one side of a tile, for the maps that are written to its land file.
fn land_steps(source: &Source) -> Option<usize> {
    match source.kind {
        SourceKind::WmsLandCover { .. } => Some(LAND_SIDE),
        SourceKind::WmsElevation { .. } | SourceKind::GeoTiffElevation
            if source.elevation == ElevationContent::HeightAboveGround =>
        {
            Some(FINEST_INTERVALS)
        }
        _ => None,
    }
}

/// Of data that is downloaded in one piece or by pages. `None` when nothing tells.
fn features_megabytes(source: &Source, area: &Area) -> Option<f64> {
    if source.approximate_megabytes.is_some() {
        return source.approximate_megabytes;
    }
    if host(&source.address).is_none() {
        return Some(0.0);
    }
    let size = match source.kind {
        SourceKind::Overpass if source.reaches_horizon => COASTLINE_SIZE,
        SourceKind::Overpass if !source.vegetation.is_empty() => WETLANDS_SIZE,
        SourceKind::Overpass if !source.paving.is_empty() => PAVED_AREAS_SIZE,
        SourceKind::Overpass => TRACKS_SIZE,
        SourceKind::Wfs {
            content: FeatureContent::Water,
            ..
        } => WATER_SIZE,
        SourceKind::Wfs {
            content: FeatureContent::Vegetation,
            ..
        } => VEGETATION_SIZE,
        SourceKind::Wfs {
            content: FeatureContent::Roads,
            ..
        } => ROADS_SIZE,
        SourceKind::Wfs {
            content: FeatureContent::PavedAreas,
            ..
        } => CAR_PARKS_SIZE,
        SourceKind::Wfs { .. } => BUILDINGS_SIZE,
        SourceKind::GeoJson { .. } if source.address.contains('{') => OTHER_FEATURES_SIZE,
        _ => return None,
    };
    Some(size * square_kilometres(area))
}

/// Counts the requests that are not in the download cache.
fn raster_megabytes(
    source: &Source,
    projection: &Projection,
    reads: &[RasterRead],
) -> anyhow::Result<f64> {
    let (SourceKind::WmsImage { tile_pixels, .. }
    | SourceKind::WmsLandCover { tile_pixels, .. }
    | SourceKind::WmsElevation { tile_pixels, .. }) = source.kind
    else {
        return Ok(0.0);
    };
    let mut addresses = BTreeSet::new();
    for read in reads {
        addresses.extend(raster_addresses(
            source,
            projection,
            &enclosing_area(&read.tiles),
            read.spacing(),
        )?);
    }
    let cache = Path::new(DOWNLOAD_FOLDER);
    addresses.retain(|address| !is_downloaded(cache, address));
    let bytes_per_pixel = if is_image(source) {
        IMAGE_SIZE
    } else if matches!(source.kind, SourceKind::WmsLandCover { .. }) {
        LAND_COVER_SIZE
    } else {
        ELEVATION_SIZE
    };
    Ok(addresses.len() as f64 * f64::from(tile_pixels).powi(2) * bytes_per_pixel / 1e6)
}

/// Where the features of a source are asked for. It only depends on the request, so that the answer
/// is found again in the cache once the track is laid.
fn feature_area(source: &Source, area: &Area, request: &ImportRequest) -> Area {
    let margin = if source.reaches_horizon {
        request.horizon_metres + TILE_SIZE
    } else {
        0.0
    };
    Area {
        west: area.west - margin,
        south: area.south - margin,
        east: area.east + margin,
        north: area.north + margin,
    }
}

/// Along a line, `TRACK_STEP` apart at most.
fn places(line: &[DVec2]) -> Vec<DVec2> {
    line.windows(2)
        .flat_map(|pair| {
            let step_count = (pair[0].distance(pair[1]) / TRACK_STEP).ceil().max(1.0);
            (0..=step_count as usize)
                .map(move |step| pair[0].lerp(pair[1], step as f64 / step_count))
        })
        .collect()
}

/// The terrain tiles up to the horizon of the tracks inside the area, with the distance from each
/// one to the nearest track. Those outside the area count too: what another import detailed around
/// them must not be replaced by distant data.
fn surrounding_tiles(
    tracks: &[&[DVec2]],
    area: &Area,
    request: &ImportRequest,
) -> BTreeMap<TileCoordinates, f64> {
    let is_inside = |place: &DVec2| {
        (area.west..=area.east).contains(&place.x) && (area.south..=area.north).contains(&place.y)
    };
    let mut distances: BTreeMap<TileCoordinates, f64> = BTreeMap::new();
    let (inside, outside): (Vec<DVec2>, Vec<DVec2>) = tracks
        .iter()
        .flat_map(|places| places.iter().copied())
        .partition(is_inside);
    for place in inside {
        // From here, positions are east and south, like those of the tiles.
        let place = DVec2::new(place.x, -place.y);
        let first = TileCoordinates::containing(place - request.horizon_metres);
        let last = TileCoordinates::containing(place + request.horizon_metres);
        for south in first.south..=last.south {
            for east in first.east..=last.east {
                let tile = TileCoordinates { east, south };
                let distance = distance_to_tile(tile, place);
                if distance <= request.horizon_metres {
                    let nearest = distances.entry(tile).or_insert(distance);
                    *nearest = nearest.min(distance);
                }
            }
        }
    }
    for place in outside {
        let place = DVec2::new(place.x, -place.y);
        for (tile, nearest) in &mut distances {
            *nearest = nearest.min(distance_to_tile(*tile, place));
        }
    }
    distances
}

fn distance_to_tile(tile: TileCoordinates, place: DVec2) -> f64 {
    let corner = tile.corner();
    place.distance(place.clamp(corner, corner + TILE_SIZE))
}

fn tiles_within(
    tiles: &BTreeMap<TileCoordinates, f64>,
    largest_distance: f64,
) -> Vec<TileCoordinates> {
    tiles
        .iter()
        .filter(|(_, distance)| **distance <= largest_distance)
        .map(|(tile, _)| *tile)
        .collect()
}

/// Tiles whose data is read together, with the same details.
struct RasterRead {
    tiles: Vec<TileCoordinates>,
    /// Along one side of a tile.
    steps_per_tile: usize,
}

impl RasterRead {
    fn spacing(&self) -> f64 {
        TILE_SIZE / self.steps_per_tile as f64
    }
}

/// Everything the terrain needs from an image, a map or an elevation, the most detailed first.
fn raster_reads(
    source: &Source,
    tiles: &BTreeMap<TileCoordinates, f64>,
    corridor: f64,
) -> Vec<RasterRead> {
    if !is_raster(source) {
        return Vec::new();
    }
    let one_per_tile = land_steps(source)
        .map(|steps_per_tile| (corridor, steps_per_tile))
        .or_else(|| is_detailed_elevation(source).then_some((TRACKSIDE, FINEST_INTERVALS)));
    if let Some((largest_distance, steps_per_tile)) = one_per_tile {
        return tiles_within(tiles, largest_distance)
            .into_iter()
            .map(|tile| RasterRead {
                tiles: vec![tile],
                steps_per_tile,
            })
            .collect();
    }
    let is_image = is_image(source);
    let mut blocks: BTreeMap<_, Vec<TileCoordinates>> = BTreeMap::new();
    for (&tile, &distance) in tiles {
        let steps_per_tile = if is_image {
            image_side(distance, corridor)
        } else {
            distant_intervals(distance, corridor)
        };
        let block_side = if is_image && distance <= TRACKSIDE {
            1
        } else {
            BLOCK_SIDE
        };
        let block = (
            Reverse(steps_per_tile),
            tile.east.div_euclid(block_side),
            tile.south.div_euclid(block_side),
        );
        blocks.entry(block).or_default().push(tile);
    }
    blocks
        .into_iter()
        .map(|((Reverse(steps_per_tile), ..), tiles)| RasterRead {
            tiles,
            steps_per_tile,
        })
        .collect()
}

/// What the levels of detail of the terrain still show at this distance.
fn distant_intervals(distance: f64, corridor: f64) -> usize {
    if distance <= corridor {
        256
    } else if distance <= NEAR_DISTANCE {
        128
    } else {
        64
    }
}

/// In pixels.
fn image_side(distance: f64, corridor: f64) -> usize {
    if distance <= TRACKSIDE {
        2048
    } else if distance <= corridor {
        512
    } else if distance <= NEAR_DISTANCE {
        256
    } else {
        128
    }
}

fn tile_area(tile: TileCoordinates) -> Area {
    let corner = tile.corner();
    Area {
        west: corner.x,
        south: -corner.y - TILE_SIZE,
        east: corner.x + TILE_SIZE,
        north: -corner.y,
    }
}

impl ImportJob {
    /// The only place from which a server can be contacted. `terrain_folder` receives the natural
    /// terrain; without it, layers are only read again.
    pub fn start(plan: ImportPlan, is_offline: bool, terrain_folder: Option<PathBuf>) -> Self {
        let sources = plan
            .sources
            .iter()
            .map(|planned| SourceProgress {
                id: planned.source.id.clone(),
                name: planned.source.name.clone(),
                estimated_megabytes: planned.estimated_megabytes,
                state: SourceState::Waiting,
            })
            .collect();
        let cancelled = Arc::new(AtomicBool::new(false));
        let (sender, events) = mpsc::channel();
        let (request, area) = (plan.request.clone(), plan.area);
        let downloader = Downloader::new(
            PathBuf::from(DOWNLOAD_FOLDER),
            PathBuf::from(SOURCE_FOLDER),
            is_offline,
            Arc::clone(&cancelled),
        );
        let worker = Worker {
            plan,
            downloader,
            is_offline,
            terrain_folder: terrain_folder.map(|path| TerrainFolder { path }),
            cancelled: Arc::clone(&cancelled),
            sender,
        };
        thread::spawn(move || worker.run());
        Self {
            request,
            area,
            sources,
            errors: Vec::new(),
            is_offline,
            is_finished: false,
            cancelled,
            events,
        }
    }

    /// Finished sources are kept.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    /// The layers that arrived since the last call.
    pub fn take_layers(&mut self) -> Vec<Arc<Layer>> {
        let mut layers = Vec::new();
        loop {
            match self.events.try_recv() {
                Ok(JobEvent::State(index, state)) => self.sources[index].state = state,
                Ok(JobEvent::Layer(layer)) => layers.push(layer),
                Ok(JobEvent::Error(error)) => self.errors.push(error),
                Err(mpsc::TryRecvError::Empty) => return layers,
                // The worker is done, or it panicked.
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.is_finished = true;
                    for source in &mut self.sources {
                        if let SourceState::Reading { .. } = source.state {
                            source.state = SourceState::Failed {
                                error: "the import stopped unexpectedly".to_owned(),
                            };
                        }
                    }
                    return layers;
                }
            }
        }
    }
}

struct Worker {
    plan: ImportPlan,
    downloader: Downloader,
    is_offline: bool,
    terrain_folder: Option<TerrainFolder>,
    cancelled: Arc<AtomicBool>,
    sender: mpsc::Sender<JobEvent>,
}

impl Worker {
    /// Tracks come first: the detailed sources are read around them.
    fn run(mut self) {
        let mut order: Vec<usize> = (0..self.plan.sources.len()).collect();
        order.sort_by_key(|&index| is_raster(&self.plan.sources[index].source));

        let mut found_tracks: Vec<Vec<DVec2>> = Vec::new();
        let mut water = WaterShapes::default();
        let mut grounds = Vec::new();
        let mut paved_sources = BTreeMap::new();
        for index in order {
            if self.cancelled.load(Ordering::Relaxed) {
                return;
            }
            let source = self.plan.sources[index].source.clone();
            if is_raster(&source) && !self.plan.is_track_laid && !found_tracks.is_empty() {
                let found_places: Vec<DVec2> = found_tracks
                    .drain(..)
                    .flat_map(|track| places(&track))
                    .collect();
                self.follow_tracks(&found_places);
            }
            self.send(JobEvent::State(
                index,
                SourceState::Reading { progress: 0.0 },
            ));
            let data = match self.read(index, &source) {
                Ok(data) => data,
                Err(_) if self.cancelled.load(Ordering::Relaxed) => {
                    return self.send(JobEvent::State(index, SourceState::Waiting));
                }
                Err(error) => {
                    self.send(JobEvent::State(
                        index,
                        SourceState::Failed {
                            error: format!("{error:#}"),
                        },
                    ));
                    continue;
                }
            };
            let mut skipped = Vec::new();
            if let LayerData::Features(features) = &data {
                let main_tracks = features
                    .tracks
                    .iter()
                    .filter(|track| source.kind == SourceKind::Overpass && track.service.is_none());
                found_tracks.extend(main_tracks.map(|track| track.shape.clone()));
                for body in &features.water {
                    let rings: Vec<Vec<DVec2>> = std::iter::once(&body.outline)
                        .chain(&body.holes)
                        .cloned()
                        .collect();
                    water.add_body(&rings);
                }
                for coastline in &features.coastlines {
                    water.add_coastline(coastline);
                }
                if !features.roads.is_empty() || !features.paved_areas.is_empty() {
                    paved_sources.insert(source.id.clone(), paved_source(features));
                }
                skipped.extend(features.skipped.iter().map(|feature| Skipped {
                    identifier: feature.identifier.clone(),
                    reason: short_reason(&feature.reason),
                    detail: feature.reason.clone(),
                }));
            }
            let found = found_text(&data);
            let is_ground = matches!(data, LayerData::Elevation(_))
                && source.elevation == ElevationContent::Ground;
            let layer = Arc::new(Layer { source, data });
            if is_ground {
                grounds.push(Arc::clone(&layer));
            }
            self.send(JobEvent::Layer(layer));
            self.send(JobEvent::State(index, SourceState::Done { found, skipped }));
        }

        if let Some(folder) = &self.terrain_folder
            && !paved_sources.is_empty()
            && let Err(error) = write_paving(folder, &self.plan.area, paved_sources)
        {
            self.send(JobEvent::Error(format!("roads and paved areas: {error:#}")));
        }
        if let Some(folder) = &self.terrain_folder
            && !grounds.is_empty()
            && let Err(error) = write_natural_terrain(
                folder,
                &self.plan.tiles,
                self.plan.request.corridor_metres,
                &grounds,
                &water,
            )
        {
            self.send(JobEvent::Error(format!("natural terrain: {error:#}")));
        }
    }

    /// Around the tracks of the sources, now that they are known, and those already laid.
    fn follow_tracks(&mut self, found_places: &[DVec2]) {
        let plan = &mut self.plan;
        let tiles = surrounding_tiles(
            &[&plan.laid_places, found_places],
            &plan.area,
            &plan.request,
        );
        if !tiles.is_empty() {
            plan.tiles = tiles;
        }
    }

    /// Fails only when the editor is closed: the import then ends for nobody.
    fn send(&self, event: JobEvent) {
        let _ = self.sender.send(event);
    }

    fn read(&self, index: usize, source: &Source) -> anyhow::Result<LayerData> {
        let ImportPlan {
            projection,
            area,
            tiles,
            request,
            ..
        } = &self.plan;
        if !is_raster(source) {
            return Ok(LayerData::Features(Box::new(import_features(
                &self.downloader,
                source,
                projection,
                &feature_area(source, area, request),
            )?)));
        }
        let reads = raster_reads(source, tiles, request.corridor_metres);
        if is_image(source) {
            self.read_all(index, &reads, |read| self.read_images(source, read))?;
            return Ok(LayerData::Images(tiles.keys().copied().collect()));
        }
        if matches!(source.kind, SourceKind::WmsLandCover { .. }) {
            let mapped = self.read_all(index, &reads, |read| self.read_land_cover(source, read))?;
            return Ok(LayerData::LandCover(
                mapped.into_iter().filter(|&is_mapped| is_mapped).count(),
            ));
        }
        if land_steps(source).is_some() {
            let tree_counts = self.read_all(index, &reads, |read| self.read_trees(source, read))?;
            return Ok(LayerData::Trees {
                tile_count: tree_counts.iter().flatten().count(),
                tree_count: tree_counts.iter().flatten().sum(),
            });
        }
        let grids = self.read_all(index, &reads, |read| {
            import_elevation(
                &self.downloader,
                source,
                projection,
                &enclosing_area(&read.tiles),
                read.spacing(),
            )
        })?;
        Ok(LayerData::Elevation(grids))
    }

    fn read_images(&self, source: &Source, read: &RasterRead) -> anyhow::Result<()> {
        // Already in the terrain when nothing has to be written.
        let Some(folder) = &self.terrain_folder else {
            return Ok(());
        };
        let area = enclosing_area(&read.tiles);
        let image = import_image(
            &self.downloader,
            source,
            &self.plan.projection,
            &area,
            read.spacing(),
        )?;
        let side = read.steps_per_tile;
        for &tile in &read.tiles {
            let corner = tile_area(tile);
            let first_column = ((corner.west - area.west) / image.pixel_size).round() as usize;
            let first_row = ((area.north - corner.north) / image.pixel_size).round() as usize;
            let pixels: Vec<[u8; 4]> = (first_row..first_row + side)
                .flat_map(|row| &image.pixels[row * image.columns + first_column..][..side])
                .copied()
                .collect();
            folder.write_image(tile, side as u32, &pixels)?;
        }
        Ok(())
    }

    /// Whether the map says something of the tile. Assumed when nothing has to be written.
    fn read_land_cover(&self, source: &Source, read: &RasterRead) -> anyhow::Result<bool> {
        let Some(folder) = &self.terrain_folder else {
            return Ok(true);
        };
        let tile = read.tiles[0];
        let grid = import_land_cover(
            &self.downloader,
            source,
            &self.plan.projection,
            &tile_area(tile),
            read.spacing(),
        )?;
        let is_mapped = grid.pixels.iter().any(Option::is_some);
        let kinds = if is_mapped {
            grid.pixels.into_iter().map(land_kind).collect()
        } else {
            Vec::new()
        };
        let existing = folder.read_land(tile)?;
        if is_mapped || existing.is_some() {
            let land = TileLand {
                kinds,
                ..existing.unwrap_or_default()
            };
            folder.write_land(tile, &land)?;
        }
        Ok(is_mapped)
    }

    /// The number of trees of the tile, `None` when its heights are mostly unknown.
    fn read_trees(&self, source: &Source, read: &RasterRead) -> anyhow::Result<Option<usize>> {
        let Some(folder) = &self.terrain_folder else {
            return Ok(Some(0));
        };
        let tile = read.tiles[0];
        let grid = import_elevation(
            &self.downloader,
            source,
            &self.plan.projection,
            &tile_area(tile),
            read.spacing(),
        )?;
        let hole_count = grid.heights.iter().filter(|height| height.is_nan()).count();
        if hole_count > grid.heights.len() / 2 {
            return Ok(None);
        }
        let trees = find_trees(&grid);
        let tree_count = trees.len();
        let land = TileLand {
            trees: Some(trees),
            ..folder.read_land(tile)?.unwrap_or_default()
        };
        folder.write_land(tile, &land)?;
        Ok(Some(tree_count))
    }

    /// Several places at once, so that one slow answer does not hold back all the others.
    fn read_all<T: Send>(
        &self,
        index: usize,
        reads: &[RasterRead],
        read_one: impl Fn(&RasterRead) -> anyhow::Result<T> + Sync,
    ) -> anyhow::Result<Vec<T>> {
        let next = AtomicUsize::new(0);
        let read_count = AtomicUsize::new(0);
        let has_failed = AtomicBool::new(false);
        let work = || -> anyhow::Result<Vec<(usize, T)>> {
            let mut contents = Vec::new();
            while !has_failed.load(Ordering::Relaxed) {
                let place = next.fetch_add(1, Ordering::Relaxed);
                let Some(read) = reads.get(place) else {
                    break;
                };
                match read_one(read) {
                    Ok(content) => contents.push((place, content)),
                    // The track moved since the import: this place was not needed then.
                    Err(error) if self.is_offline => log::info!("place left out: {error:#}"),
                    Err(error) => {
                        has_failed.store(true, Ordering::Relaxed);
                        return Err(error);
                    }
                }
                let read_count = read_count.fetch_add(1, Ordering::Relaxed) + 1;
                let progress = read_count as f64 / reads.len() as f64;
                self.send(JobEvent::State(index, SourceState::Reading { progress }));
            }
            Ok(contents)
        };
        let mut contents = thread::scope(|scope| {
            let workers: Vec<_> = (0..PLACES_AT_ONCE).map(|_| scope.spawn(work)).collect();
            workers
                .into_iter()
                .map(|worker| worker.join().expect("a reading thread panicked"))
                .collect::<anyhow::Result<Vec<_>>>()
        })?
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
        contents.sort_by_key(|(place, _)| *place);
        let contents: Vec<T> = contents.into_iter().map(|(_, content)| content).collect();
        ensure!(
            !contents.is_empty(),
            "nothing on this computer, import it again"
        );
        Ok(contents)
    }
}

fn enclosing_area(tiles: &[TileCoordinates]) -> Area {
    tiles
        .iter()
        .map(|&tile| tile_area(tile))
        .reduce(|first, second| Area {
            west: first.west.min(second.west),
            south: first.south.min(second.south),
            east: first.east.max(second.east),
            north: first.north.max(second.north),
        })
        .expect("data is read for one tile or more")
}

fn land_kind(cover: Option<LandCover>) -> LandKind {
    match cover {
        None => LandKind::Unknown,
        Some(LandCover::Crop) => LandKind::Crop,
        Some(LandCover::PloughedField) => LandKind::PloughedField,
        Some(LandCover::Grass) => LandKind::Grass,
        Some(LandCover::Vineyard) => LandKind::Vineyard,
        Some(LandCover::Scrub) => LandKind::Scrub,
        Some(LandCover::Broadleaved) => LandKind::Broadleaved,
        Some(LandCover::Conifer) => LandKind::Conifer,
        Some(LandCover::BareGround) => LandKind::BareGround,
        Some(LandCover::Sealed) => LandKind::Sealed,
        Some(LandCover::Water) => LandKind::Water,
    }
}

/// Enough trees for their crowns to cover what stands above the ground of one tile, the highest
/// first. The tops alone would leave gaps: the crowns of a real wood are wider than those of the
/// models.
// shortcut: a crown cut by an edge of the tile can give a second tree in the next one; read a margin
// around the tile if it shows.
fn find_trees(grid: &ElevationGrid) -> Vec<KnownTree> {
    let (columns, rows) = (grid.columns, grid.rows);
    let height_at = |index: usize| {
        let height = grid.heights[index];
        if TREE_HEIGHTS.contains(&height) {
            height
        } else {
            0.0
        }
    };
    let [one_metre, two_metres] =
        [1.0, 2.0].map(|metres: f64| (metres / grid.spacing).round().max(1.0) as isize);
    // Roofs and bridge decks.
    let is_flat = |column: usize, row: usize, top: f32| {
        [one_metre, two_metres].into_iter().all(|reach| {
            [(-reach, 0), (reach, 0), (0, -reach), (0, reach)]
                .into_iter()
                .all(|(across, down)| {
                    let near_column = column.saturating_add_signed(across).min(columns - 1);
                    let near_row = row.saturating_add_signed(down).min(rows - 1);
                    (height_at(near_row * columns + near_column) - top).abs() < FLAT_DIFFERENCE
                })
        })
    };

    // The east and south edges belong to the next tiles.
    let mut candidates: Vec<usize> = (0..rows - 1)
        .flat_map(|row| (0..columns - 1).map(move |column| row * columns + column))
        .filter(|&index| height_at(index) > 0.0)
        .collect();
    candidates.sort_by(|&first, &second| {
        height_at(second)
            .total_cmp(&height_at(first))
            .then(first.cmp(&second))
    });
    let mut is_covered = vec![false; grid.heights.len()];
    let mut trees = Vec::new();
    for index in candidates {
        if is_covered[index] {
            continue;
        }
        let (row, column) = (index / columns, index % columns);
        let top = height_at(index);
        let is_plate = is_flat(column, row, top);
        let crown =
            f64::from((CROWN_SHARE * top).clamp(SMALLEST_CROWN, LARGEST_CROWN)) / grid.spacing;
        let reach = (crown * CROWN_EDGE) as usize;
        let mut touches_plate = false;
        for near_row in row.saturating_sub(reach)..(row + reach + 1).min(rows) {
            for near_column in column.saturating_sub(reach)..(column + reach + 1).min(columns) {
                let near = near_row * columns + near_column;
                let (across, down) = (near_column.abs_diff(column), near_row.abs_diff(row));
                let distance = ((across * across + down * down) as f64).sqrt();
                // The low edge of a wide crown is not another tree.
                if distance <= crown
                    || distance <= crown * CROWN_EDGE && height_at(near) < 0.6 * top
                {
                    is_covered[near] = true;
                }
                // The corner of a roof is not flat: the flat places near it tell.
                touches_plate |= distance <= crown * CROWN_EDGE
                    && (height_at(near) - top).abs() < FLAT_DIFFERENCE
                    && is_flat(near_column, near_row, top);
            }
        }
        if !is_plate && !touches_plate {
            trees.push(KnownTree {
                position: Vec2::new(column as f32, row as f32) * grid.spacing as f32,
                height: top,
            });
        }
    }
    trees
}

/// In the axes of the world.
fn paved_source(features: &ImportedFeatures) -> PavedSource {
    let to_world = |points: &[DVec2]| -> Vec<DVec2> {
        points
            .iter()
            .map(|point| dvec2(point.x, -point.y))
            .collect()
    };
    let to_ground = |surface: Surface| match surface {
        Surface::Asphalt => GroundSurface::Asphalt,
        Surface::OldAsphalt => GroundSurface::OldAsphalt,
        Surface::Concrete => GroundSurface::Concrete,
        Surface::PavingStones => GroundSurface::PavingStones,
        Surface::Gravel => GroundSurface::Gravel,
    };
    PavedSource {
        roads: features
            .roads
            .iter()
            .map(|road| Road {
                shape: to_world(&road.shape),
                surface: match (road.surface, road.importance) {
                    // Side streets are seldom made new.
                    (Surface::Asphalt, Some(OLD_ROAD_IMPORTANCE..)) => GroundSurface::OldAsphalt,
                    (surface, _) => to_ground(surface),
                },
                width: road.width,
                lane_count: road.lane_count.unwrap_or(1),
                is_main: road
                    .importance
                    .is_some_and(|importance| importance <= MAIN_ROAD_IMPORTANCE),
            })
            .collect(),
        areas: features
            .paved_areas
            .iter()
            .map(|area| PavedArea {
                surface: to_ground(area.surface),
                rings: std::iter::once(&area.outline)
                    .chain(&area.holes)
                    .map(|ring| to_world(ring))
                    .collect(),
            })
            .collect(),
    }
}

/// Keeps the other sources, and what the same ones gave outside the area.
fn write_paving(
    folder: &TerrainFolder,
    area: &Area,
    sources: BTreeMap<String, PavedSource>,
) -> anyhow::Result<()> {
    let mut paving = folder.read_paving().unwrap_or_else(|error| {
        log::warn!("the roads of the earlier imports are lost: {error:#}");
        Default::default()
    });
    let low = dvec2(area.west, -area.north);
    let high = dvec2(area.east, -area.south);
    for (id, source) in sources {
        paving.replace(id, low, high, source);
    }
    folder.write_paving(&paving)
}

/// Detailed ground where it was read, distant one elsewhere and in its holes.
fn write_natural_terrain(
    folder: &TerrainFolder,
    tiles: &BTreeMap<TileCoordinates, f64>,
    corridor: f64,
    layers: &[Arc<Layer>],
    water: &WaterShapes,
) -> anyhow::Result<()> {
    let mut grids: Vec<&ElevationGrid> = layers
        .iter()
        .filter_map(|layer| match &layer.data {
            LayerData::Elevation(grids) => Some(grids),
            _ => None,
        })
        .flatten()
        .collect();
    grids.sort_by(|first, second| first.spacing.total_cmp(&second.spacing));
    let finest_spacing = TILE_SIZE / FINEST_INTERVALS as f64;
    let detailed: BTreeSet<TileCoordinates> = grids
        .iter()
        .take_while(|grid| grid.spacing <= finest_spacing)
        .map(|grid| TileCoordinates::containing(dvec2(grid.west, -grid.north) + 1.0))
        .collect();
    let wanted = tiles
        .iter()
        .map(|(&tile, &distance)| {
            let intervals = if detailed.contains(&tile) {
                FINEST_INTERVALS
            } else {
                distant_intervals(distance, corridor)
            };
            (tile, intervals)
        })
        .collect();
    let elevations: Vec<Elevation<'_>> = grids
        .into_iter()
        .map(|grid| Elevation {
            west: grid.west,
            north: grid.north,
            spacing: grid.spacing,
            columns: grid.columns,
            rows: grid.rows,
            heights: &grid.heights,
        })
        .collect();
    build_natural_tiles(&elevations, water, &wanted, |tile, content| {
        folder.write_natural(tile, &content)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trees_are_found_and_roofs_are_not() {
        let side = 25;
        let heights = (0..side * side)
            .map(|index| {
                let place = dvec2((index % side) as f64, (index / side) as f64);
                let crown = 8.0 - 1.5 * place.distance(dvec2(5.0, 5.0));
                if (12.0..=20.0).contains(&place.x) && (12.0..=20.0).contains(&place.y) {
                    6.0
                } else if place == dvec2(20.0, 4.0) {
                    50.0
                } else if place == dvec2(4.0, 20.0) {
                    f32::NAN
                } else {
                    crown.max(0.0) as f32
                }
            })
            .collect();
        let grid = ElevationGrid {
            west: 0.0,
            north: 0.0,
            spacing: 1.0,
            columns: side,
            rows: side,
            heights,
        };
        let tree = KnownTree {
            position: Vec2::new(5.0, 5.0),
            height: 8.0,
        };
        assert_eq!(find_trees(&grid), [tree]);
    }
}
