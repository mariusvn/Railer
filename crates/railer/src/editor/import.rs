//! Imports real data on a background thread. Nothing is contacted before `ImportJob::start`, which
//! only takes a plan the author has seen.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;

use anyhow::{Context, ensure};
use glam::{DVec2, dvec2};
use railer_import::{
    Area, Converter, Downloader, ElevationContent, ElevationGrid, Source, SourceFile, SourceKind,
    import_elevation, import_features, import_image,
};
use railer_sim::format::read_file;
use railer_sim::format::route::Projection;
use serde::Serialize;
use serde_json::Value;

use super::layers::{Layer, LayerData, found_text, short_reason};
use super::workspace::ImportRequest;
use crate::simulation::ensure_content_name;
use crate::terrain::{
    Elevation, FINEST_INTERVALS, NaturalTile, TILE_SIZE, TerrainFolder, TileCoordinates,
    build_natural_tiles,
};

const SOURCE_FOLDER: &str = "content/sources";
const DOWNLOAD_FOLDER: &str = "content-packs/editor/downloads";
const WGS84: u16 = 4326;
/// Square kilometres. The first section, from Vic-Mireval to Sète, takes 130.
const LARGEST_AREA: f64 = 200.0;
const SMALLEST_MARGIN: f64 = 100.0;
/// Detailed sources are only read this far from the track, in metres.
const CORRIDOR: f64 = 300.0;
const CORRIDOR_STEP: f64 = 50.0;
/// Sources with larger pixels, in metres, are read over the whole area.
const LARGEST_DETAILED_PIXEL: f64 = 0.9;
const DISTANT_INTERVALS: usize = 128;
const IMAGE_PIXELS: usize = 2048;

/// Measured around Frontignan, only to announce a size. Megabytes per square kilometre.
const BUILDINGS_SIZE: f64 = 0.22;
const TRACKS_SIZE: f64 = 0.02;
const OTHER_FEATURES_SIZE: f64 = 0.01;
/// Bytes per pixel.
const ELEVATION_SIZE: f64 = 4.0;
const IMAGE_SIZE: f64 = 0.35;
/// Servers send whole tiles, which go beyond the corridor.
const TILE_EXCESS: f64 = 1.3;

/// What an import would do, to be shown before anything is sent.
pub struct ImportPlan {
    /// To confirm this plan and no other.
    pub number: u32,
    pub request: ImportRequest,
    pub area: Area,
    pub projection: Projection,
    pub sources: Vec<PlannedSource>,
    /// Tracks around which detailed sources are read, unless the import finds better.
    corridor: Vec<Vec<DVec2>>,
    is_corridor_laid: bool,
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
    Layer(Box<Layer>),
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

        let is_corridor_laid = !laid_tracks.is_empty();
        let corridor = if is_corridor_laid {
            laid_tracks
        } else {
            vec![vec![first, second]]
        };
        let detailed_tile_count = corridor_tiles(&corridor, &area).len();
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
                let is_on_disk = is_whole_file && downloaded_names.contains(&source.name);
                PlannedSource {
                    host: host(&source.address),
                    estimated_megabytes: if is_on_disk {
                        Some(0.0)
                    } else {
                        estimated_megabytes(&source, size, detailed_tile_count)
                    },
                    is_on_disk,
                    source,
                }
            })
            .collect();
        ensure!(!sources.is_empty(), "sources: expected at least one");
        Ok(Self {
            number,
            request,
            area,
            projection,
            sources,
            corridor,
            is_corridor_laid,
        })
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

fn is_detailed(source: &Source) -> bool {
    match source.kind {
        SourceKind::WmsImage { pixel_size, .. } | SourceKind::WmsElevation { pixel_size, .. } => {
            pixel_size < LARGEST_DETAILED_PIXEL
        }
        SourceKind::GeoTiffImage => true,
        _ => false,
    }
}

fn estimated_megabytes(
    source: &Source,
    square_kilometres: f64,
    detailed_tile_count: usize,
) -> Option<f64> {
    if source.approximate_megabytes.is_some() {
        return source.approximate_megabytes;
    }
    let raster = |pixel_size: f64, spacing: f64, bytes_per_pixel: f64| {
        // Services are asked for larger pixels when the details would be skipped.
        let enlargement = ((spacing / pixel_size).log2() + 0.05)
            .floor()
            .max(0.0)
            .exp2();
        let covered = if is_detailed(source) {
            detailed_tile_count as f64 * TILE_SIZE * TILE_SIZE / 1e6
        } else {
            square_kilometres
        };
        covered * bytes_per_pixel / (pixel_size * enlargement).powi(2) * TILE_EXCESS
    };
    match source.kind {
        SourceKind::WmsImage { pixel_size, .. } => Some(raster(
            pixel_size,
            TILE_SIZE / IMAGE_PIXELS as f64,
            IMAGE_SIZE,
        )),
        SourceKind::WmsElevation { pixel_size, .. } => Some(raster(
            pixel_size,
            elevation_spacing(source),
            ELEVATION_SIZE,
        )),
        SourceKind::Overpass => Some(TRACKS_SIZE * square_kilometres),
        SourceKind::Wfs { .. } => Some(BUILDINGS_SIZE * square_kilometres),
        SourceKind::GeoJson { .. } if source.address.contains('{') => {
            Some(OTHER_FEATURES_SIZE * square_kilometres)
        }
        _ if host(&source.address).is_none() => Some(0.0),
        _ => None,
    }
}

fn elevation_spacing(source: &Source) -> f64 {
    let intervals = if is_detailed(source) {
        FINEST_INTERVALS
    } else {
        DISTANT_INTERVALS
    };
    TILE_SIZE / intervals as f64
}

/// The terrain tiles that touch the area.
fn area_tiles(area: &Area) -> BTreeSet<TileCoordinates> {
    let first = TileCoordinates::containing(dvec2(area.west, -area.north));
    let last = TileCoordinates::containing(dvec2(area.east, -area.south));
    (first.south..=last.south)
        .flat_map(|south| (first.east..=last.east).map(move |east| TileCoordinates { east, south }))
        .collect()
}

/// Those of the area that are close to a track.
fn corridor_tiles(tracks: &[Vec<DVec2>], area: &Area) -> BTreeSet<TileCoordinates> {
    let mut tiles = BTreeSet::new();
    for pair in tracks.iter().flat_map(|track| track.windows(2)) {
        let step_count = (pair[0].distance(pair[1]) / CORRIDOR_STEP).ceil().max(1.0);
        for step in 0..=step_count as usize {
            let place = pair[0].lerp(pair[1], step as f64 / step_count);
            for (east, north) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                let corner = place + CORRIDOR * dvec2(east, north);
                tiles.insert(TileCoordinates::containing(dvec2(corner.x, -corner.y)));
            }
        }
    }
    let area_tiles = area_tiles(area);
    tiles.retain(|tile| area_tiles.contains(tile));
    tiles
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
    pub fn take_layers(&mut self) -> Vec<Layer> {
        let mut layers = Vec::new();
        loop {
            match self.events.try_recv() {
                Ok(JobEvent::State(index, state)) => self.sources[index].state = state,
                Ok(JobEvent::Layer(layer)) => layers.push(*layer),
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
        let is_raster = |source: &Source| {
            !matches!(
                source.kind,
                SourceKind::Wfs { .. } | SourceKind::Overpass | SourceKind::GeoJson { .. }
            )
        };
        let mut order: Vec<usize> = (0..self.plan.sources.len()).collect();
        order.sort_by_key(|&index| is_raster(&self.plan.sources[index].source));

        let mut found_tracks = Vec::new();
        let mut distant_ground = None;
        let mut detailed_ground = Vec::new();
        for index in order {
            if self.cancelled.load(Ordering::Relaxed) {
                return;
            }
            let source = self.plan.sources[index].source.clone();
            if is_raster(&source) && !self.plan.is_corridor_laid && !found_tracks.is_empty() {
                self.plan.corridor = std::mem::take(&mut found_tracks);
                self.plan.is_corridor_laid = true;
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
            match &data {
                LayerData::Features(features) => {
                    if source.kind == SourceKind::Overpass {
                        found_tracks.extend(
                            features
                                .tracks
                                .iter()
                                .filter(|track| track.service.is_none())
                                .map(|track| track.shape.clone()),
                        );
                    }
                    skipped.extend(features.skipped.iter().map(|feature| Skipped {
                        identifier: feature.identifier.clone(),
                        reason: short_reason(&feature.reason),
                        detail: feature.reason.clone(),
                    }));
                }
                LayerData::Elevation(grids)
                    if self.terrain_folder.is_some()
                        && source.elevation == ElevationContent::Ground =>
                {
                    if is_detailed(&source) {
                        detailed_ground.clone_from(grids);
                    } else {
                        distant_ground = grids.first().cloned();
                    }
                }
                _ => {}
            }
            let found = found_text(&data);
            self.send(JobEvent::Layer(Box::new(Layer { source, data })));
            self.send(JobEvent::State(index, SourceState::Done { found, skipped }));
        }

        if let Some(folder) = &self.terrain_folder
            && (distant_ground.is_some() || !detailed_ground.is_empty())
        {
            let write = || {
                for (coordinates, tile) in natural_tiles(distant_ground, &detailed_ground)? {
                    folder.write_natural(coordinates, &tile)?;
                }
                anyhow::Ok(())
            };
            if let Err(error) = write() {
                self.send(JobEvent::Error(format!("natural terrain: {error:#}")));
            }
        }
    }

    /// Fails only when the editor is closed: the import then ends for nobody.
    fn send(&self, event: JobEvent) {
        let _ = self.sender.send(event);
    }

    fn read(&self, index: usize, source: &Source) -> anyhow::Result<LayerData> {
        let ImportPlan {
            projection, area, ..
        } = &self.plan;
        let detailed_tiles = || corridor_tiles(&self.plan.corridor, area);
        match source.kind {
            SourceKind::WmsElevation { .. } | SourceKind::GeoTiffElevation => {
                let spacing = elevation_spacing(source);
                let import = |area: &Area| {
                    import_elevation(&self.downloader, source, projection, area, spacing)
                };
                let grids = if is_detailed(source) {
                    self.read_tiles(index, &detailed_tiles(), |tile| import(&tile_area(tile)))?
                } else {
                    vec![import(&enclosing_area(&area_tiles(area)))?]
                };
                Ok(LayerData::Elevation(grids))
            }
            SourceKind::WmsImage { .. } | SourceKind::GeoTiffImage => {
                let tiles = self.read_tiles(index, &detailed_tiles(), |tile| {
                    // Already in the terrain when nothing has to be written.
                    if let Some(folder) = &self.terrain_folder {
                        let image = import_image(
                            &self.downloader,
                            source,
                            projection,
                            &tile_area(tile),
                            TILE_SIZE / IMAGE_PIXELS as f64,
                        )?;
                        folder.write_image(tile, IMAGE_PIXELS as u32, &image.pixels)?;
                    }
                    Ok(tile)
                })?;
                Ok(LayerData::Images(tiles))
            }
            _ => Ok(LayerData::Features(import_features(
                &self.downloader,
                source,
                projection,
                area,
            )?)),
        }
    }

    fn read_tiles<T>(
        &self,
        index: usize,
        tiles: &BTreeSet<TileCoordinates>,
        read: impl Fn(TileCoordinates) -> anyhow::Result<T>,
    ) -> anyhow::Result<Vec<T>> {
        let mut contents = Vec::with_capacity(tiles.len());
        for &tile in tiles {
            match read(tile) {
                Ok(content) => contents.push(content),
                // The track moved since the import: this tile was not needed then.
                Err(error) if self.is_offline => log::info!("tile left out: {error:#}"),
                Err(error) => return Err(error),
            }
            let progress = contents.len() as f64 / tiles.len() as f64;
            self.send(JobEvent::State(index, SourceState::Reading { progress }));
        }
        ensure!(
            !contents.is_empty(),
            "nothing on this computer, import it again"
        );
        Ok(contents)
    }
}

fn enclosing_area(tiles: &BTreeSet<TileCoordinates>) -> Area {
    tiles
        .iter()
        .map(|&tile| tile_area(tile))
        .reduce(|first, second| Area {
            west: first.west.min(second.west),
            south: first.south.min(second.south),
            east: first.east.max(second.east),
            north: first.north.max(second.north),
        })
        .expect("an area always touches a tile")
}

fn elevation_of(grid: ElevationGrid) -> Elevation {
    Elevation {
        west: grid.west,
        north: grid.north,
        spacing: grid.spacing,
        columns: grid.columns,
        rows: grid.rows,
        heights: grid.heights,
    }
}

/// Detailed tiles near the track, distant ones elsewhere. Bodies of water span several tiles, so
/// the detailed ones are put together first.
// shortcut: this takes 8 MB per square kilometre of the box around the detailed tiles. Split the
// route in pieces when an import covers much more than one section.
fn natural_tiles(
    distant: Option<ElevationGrid>,
    detailed: &[ElevationGrid],
) -> anyhow::Result<BTreeMap<TileCoordinates, NaturalTile>> {
    let mut tiles = BTreeMap::new();
    if !detailed.is_empty() {
        let coordinates_of =
            |grid: &ElevationGrid| TileCoordinates::containing(dvec2(grid.west, -grid.north) + 1.0);
        let known: BTreeSet<TileCoordinates> = detailed.iter().map(coordinates_of).collect();
        let mosaic = mosaic(&enclosing_area(&known), detailed, distant.as_ref());
        tiles.extend(
            build_natural_tiles(mosaic, FINEST_INTERVALS)?
                .into_iter()
                .filter(|(coordinates, _)| known.contains(coordinates)),
        );
    }
    if let Some(distant) = distant {
        for (coordinates, tile) in build_natural_tiles(elevation_of(distant), DISTANT_INTERVALS)? {
            tiles.entry(coordinates).or_insert(tile);
        }
    }
    Ok(tiles)
}

/// The holes of the detailed ground stay: they are water. Places outside its tiles come from the
/// distant one.
fn mosaic(area: &Area, detailed: &[ElevationGrid], distant: Option<&ElevationGrid>) -> Elevation {
    let spacing = TILE_SIZE / FINEST_INTERVALS as f64;
    let columns = (area.width() / spacing).round() as usize + 1;
    let rows = (area.height() / spacing).round() as usize + 1;
    let mut heights = vec![f32::NAN; columns * rows];
    if let Some(distant) = distant {
        for (index, height) in heights.iter_mut().enumerate() {
            let east = area.west + (index % columns) as f64 * spacing;
            let north = area.north - (index / columns) as f64 * spacing;
            let column = ((east - distant.west) / distant.spacing).round() as usize;
            let row = ((distant.north - north) / distant.spacing).round() as usize;
            if column < distant.columns && row < distant.rows {
                *height = distant.heights[row * distant.columns + column];
            }
        }
    }
    for grid in detailed {
        let first_column = ((grid.west - area.west) / spacing).round() as usize;
        let first_row = ((area.north - grid.north) / spacing).round() as usize;
        for (row, content) in grid.heights.chunks(grid.columns).enumerate() {
            let start = (first_row + row) * columns + first_column;
            heights[start..start + grid.columns].copy_from_slice(content);
        }
    }
    Elevation {
        west: area.west,
        north: area.north,
        spacing,
        columns,
        rows,
        heights,
    }
}
