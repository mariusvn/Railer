//! The terrain shown in the editor, around the place looked at: computed again where the track or the
//! terrain layers change, and after an import.
//!
//! Other threads prepare everything. The one of the frames orders the work, nearest tiles first, and
//! shows what is ready.

mod planting;
mod route;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use glam::{DVec2, DVec3};
use railer_sim::format::read_file;
use railer_sim::format::scenery::SceneryFile;

use super::saved_ground::SavedGround;
use super::survey::Survey;
use planting::{GroundToPlant, NewGround, PlantingOrder, PlantingThreads};
use railer_renderer::Renderer;
use railer_scenery::processor_cores::give_way;
use railer_scenery::terrain::{
    GroundTrack, TILE_SIZE, Terrain, TerrainLayers, TerrainLoader, TerrainSource, TileCoordinates,
};
use railer_scenery::vegetation::GrassField;
use route::{PreparedRoute, RouteChange, RouteVersion};

/// Uploads are spread over several frames.
const TILES_PER_FRAME: usize = 4;
/// Enough for the planting threads to always have work between two frames. Each one can take tens of
/// megabytes.
const MOST_TILES_IN_PROGRESS: usize = 16;
/// Metres from the place looked at within which tiles are loaded. Beyond, the map only has lines.
const GROUND_RANGE: f64 = 5000.0;
/// During a test drive, the driver sees the horizon.
const DRIVING_GROUND_RANGE: f64 = 12_000.0;
/// Of the range: beyond, a loaded tile is forgotten. Moving back and forth does not load it again.
const FORGOTTEN_RANGE_SHARE: f64 = 1.25;
/// Metres the place looked at moves before the tiles are chosen again.
const CHOICE_STEP: f64 = 250.0;
/// Of the ground of the tiles that are planted again: a detailed one, or many distant ones.
const HEIGHTS_COPIED_PER_FRAME: usize = 500_000;
/// Metres from the viewer up to which tiles get all their details, and beyond which they lose them.
const DETAIL_DISTANCE: f64 = 3000.0;
const FORGOTTEN_DETAIL_DISTANCE: f64 = 4000.0;
/// Metres. One texel of the photo of a distant tile, `DISTANT_IMAGE_SIDE` in terrain/distant.rs, and
/// half an interval of its ground: when a point of the screen covers more, details cannot be seen.
/// Zooming out does not remove them, so that zooming around this limit loads each tile only once.
const LARGEST_DETAILED_POINT: f64 = TILE_SIZE / 256.0;

#[derive(Default)]
pub struct EditorGround {
    pub terrain: Terrain,
    /// Of the loaded tiles.
    pub saved_ground: Arc<SavedGround>,
    grass_field: GrassField,
    tiles: BTreeMap<TileCoordinates, ShownTile>,
    /// Those that are loaded, or on their way.
    wanted: BTreeSet<TileCoordinates>,
    /// The place and the range that chose them.
    choice: Option<(DVec2, f64)>,
    /// Tiles whose plants are out of date.
    outdated: BTreeSet<TileCoordinates>,
    /// By order number, until their result is shown.
    in_progress: BTreeMap<u64, TileCoordinates>,
    last_order: u64,
    opening: Option<OpeningTerrain>,
    loader: Option<TerrainLoader>,
    planting: Option<PlantingThreads>,
    /// What the tiles follow now.
    route: Option<PreparedRoute>,
    /// The last version of the route that was asked for.
    asked: Option<RouteVersion>,
    preparation: Option<Receiver<RouteChange>>,
    was_importing: bool,
}

/// A loader on its way, and what it follows.
struct OpeningTerrain {
    track: Arc<GroundTrack>,
    layers: Arc<TerrainLayers>,
    result: Receiver<anyhow::Result<TerrainLoader>>,
    /// Not tried again before the next import.
    has_failed: bool,
}

#[derive(Default)]
struct ShownTile {
    /// Whether it has all its details.
    is_detailed: bool,
    /// The one that made it.
    order: u64,
}

pub struct FollowedTrack<'a> {
    pub survey: &'a Arc<Survey>,
    pub slope_degrees: f64,
    pub scenery: &'a Arc<SceneryFile>,
}

pub struct GroundViewer {
    pub position: DVec3,
    /// Of one point of the screen at the centre of the view. Zero during a test drive.
    pub metres_per_point: f64,
    /// The place looked at, as x and z in the world.
    pub focus: DVec2,
}

impl EditorGround {
    /// `directory` is that of the natural terrain, which an import writes.
    pub fn update(
        &mut self,
        [directory, roads_file]: [&Path; 2],
        followed: &FollowedTrack<'_>,
        is_importing: bool,
        viewer: &GroundViewer,
        renderer: &mut Renderer,
    ) {
        let is_import_over = self.was_importing && !is_importing;
        self.was_importing = is_importing;
        let position = DVec2::new(viewer.position.x, viewer.position.z);
        let shows_details = viewer.metres_per_point < LARGEST_DETAILED_POINT;
        if is_import_over || self.asked.is_none() {
            self.clear(renderer);
        }
        let range = if viewer.metres_per_point == 0.0 {
            DRIVING_GROUND_RANGE
        } else {
            GROUND_RANGE
        };
        self.follow(followed, viewer.focus);
        self.start_loading(directory, roads_file, renderer);
        self.choose_tiles(viewer.focus, range, renderer);
        self.show_finished(renderer);
        self.plant_outdated(position);
        self.plant_loaded(position, shows_details);
        if shows_details {
            self.change_details(position);
        }
    }

    /// The threads at work stop by themselves, and what they were making is lost.
    fn clear(&mut self, renderer: &mut Renderer) {
        renderer.clear_terrain();
        self.terrain = Terrain::default();
        self.saved_ground.clear();
        self.grass_field = GrassField::default();
        self.tiles.clear();
        self.wanted.clear();
        self.choice = None;
        self.outdated.clear();
        self.in_progress.clear();
        self.opening = None;
        self.loader = None;
        self.planting = None;
    }

    /// Prepares one version of the route at a time: the next one is the last of those that came
    /// meanwhile.
    fn follow(&mut self, followed: &FollowedTrack<'_>, focus: DVec2) {
        if let Some(preparation) = &self.preparation {
            match preparation.try_recv() {
                Ok(change) => {
                    self.preparation = None;
                    self.adopt(change, focus);
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    log::error!("the terrain does not follow the last change of the route");
                    self.preparation = None;
                }
            }
        }
        let is_asked = self
            .asked
            .as_mut()
            .is_some_and(|asked| asked.is_up_to_date(followed));
        if !is_asked && self.preparation.is_none() {
            let version = RouteVersion::new(followed);
            self.asked = Some(version.clone());
            self.preparation = Some(route::prepare(version, self.route.clone()));
        }
    }

    fn adopt(&mut self, change: RouteChange, focus: DVec2) {
        let RouteChange {
            route,
            reshaped,
            replanted,
        } = change;
        if let Some(loader) = &mut self.loader {
            let changed = reshaped.intersection(&self.wanted).copied().collect();
            if let Err(error) = loader.change_ground(
                Arc::clone(&route.ground_track),
                Arc::clone(&route.terrain_layers),
                changed,
                focus,
            ) {
                log::error!("terrain: {error:#}");
            }
            // The tiles of a route without terrain follow its track.
            self.choice = None;
        }
        let known_tiles = self.tiles.keys().chain(self.in_progress.values());
        self.outdated
            .extend(known_tiles.filter(|tile| replanted.contains(**tile)));
        let old = self.route.replace(route);
        // Freeing the outlines of a hundred thousand buildings takes too long for a frame.
        thread::spawn(move || drop(old));
    }

    /// Another thread lists the thousands of tiles and reads the roads of the route.
    fn start_loading(&mut self, directory: &Path, roads_file: &Path, renderer: &Renderer) {
        let Some(route) = &self.route else { return };
        if self.loader.is_some() {
            return;
        }
        let track = Arc::clone(&route.ground_track);
        let layers = Arc::clone(&route.terrain_layers);
        let Some(opening) = &mut self.opening else {
            let (sender, result) = mpsc::channel();
            self.opening = Some(OpeningTerrain {
                track: Arc::clone(&track),
                layers: Arc::clone(&layers),
                result,
                has_failed: false,
            });
            let directory = directory.to_owned();
            let roads_file = roads_file.to_owned();
            thread::spawn(move || {
                give_way();
                let roads = roads_file.is_file().then(|| read_file(&roads_file));
                let roads = roads.and_then(|roads| {
                    let problem = |error: &anyhow::Error| log::error!("{error:#}");
                    roads.inspect_err(problem).ok()
                });
                // The editor may be closed.
                let _ = sender.send(TerrainLoader::new(directory, track, layers, roads));
            });
            return;
        };
        if opening.has_failed {
            return;
        }
        match opening.result.try_recv() {
            Ok(Ok(loader)) => {
                let is_current =
                    Arc::ptr_eq(&opening.track, &track) && Arc::ptr_eq(&opening.layers, &layers);
                self.opening = None;
                // Otherwise the route changed meanwhile: the next frame opens it again.
                if is_current {
                    self.loader = Some(loader);
                    self.planting = Some(PlantingThreads::start(&renderer.plant_uploader()));
                }
            }
            Ok(Err(error)) => {
                log::error!("terrain: {error:#}");
                opening.has_failed = true;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                log::error!("terrain: its opening stopped unexpectedly");
                opening.has_failed = true;
            }
        }
    }

    /// Asks for the tiles that came within range, and forgets those that went far.
    fn choose_tiles(&mut self, focus: DVec2, range: f64, renderer: &mut Renderer) {
        let is_chosen = self.choice.is_some_and(|(chosen_focus, chosen_range)| {
            chosen_range == range && chosen_focus.distance(focus) < CHOICE_STEP
        });
        let Some(loader) = &mut self.loader else {
            return;
        };
        if is_chosen {
            return;
        }
        self.choice = Some((focus, range));
        let existing: BTreeSet<TileCoordinates> = loader.tiles().into_iter().collect();
        let forgotten: Vec<TileCoordinates> = self
            .wanted
            .iter()
            .copied()
            .filter(|tile| {
                !existing.contains(tile) || tile.distance_to(focus) > range * FORGOTTEN_RANGE_SHARE
            })
            .collect();
        for tile in &forgotten {
            self.wanted.remove(tile);
            self.tiles.remove(tile);
            self.outdated.remove(tile);
            self.terrain.remove(*tile);
            self.saved_ground.remove(*tile);
            self.grass_field.insert(*tile, None);
            renderer.remove_terrain_tile(*tile);
        }
        // What the planting threads are making for them is ignored.
        self.in_progress
            .retain(|_, tile| self.wanted.contains(tile));
        loader.keep_only(&self.wanted);
        let added: Vec<TileCoordinates> = existing
            .into_iter()
            .filter(|tile| tile.distance_to(focus) <= range && !self.wanted.contains(tile))
            .collect();
        self.wanted.extend(&added);
        loader.request(added, focus);
    }

    fn show_finished(&mut self, renderer: &mut Renderer) {
        let Some(planting) = &self.planting else {
            return;
        };
        for _ in 0..TILES_PER_FRAME {
            let Some(finished) = planting.take_finished() else {
                break;
            };
            let Some(coordinates) = self.in_progress.remove(&finished.number) else {
                continue;
            };
            let Some(content) = finished.content else {
                log::error!("a tile is not up to date: its preparation stopped");
                continue;
            };
            let shown = self.tiles.entry(coordinates).or_default();
            // Another thread was faster with a newer version.
            if shown.order > finished.number {
                continue;
            }
            shown.order = finished.number;
            if let Some(NewGround { tile, is_detailed }) = content.new_ground {
                shown.is_detailed = is_detailed;
                renderer.upload_terrain_tile(&tile);
                self.terrain.insert(tile.displayed);
            }
            renderer.replace_tile_plants(content.plants);
            self.grass_field.insert(coordinates, content.grass);
        }
    }

    /// A tile already on its way waits for its turn: its newer ground must not be lost.
    fn plant_outdated(&mut self, viewer: DVec2) {
        let mut copied_heights = 0;
        while self.in_progress.len() < MOST_TILES_IN_PROGRESS
            && copied_heights < HEIGHTS_COPIED_PER_FRAME
        {
            let is_on_its_way = |tile: TileCoordinates| {
                self.in_progress.values().any(|other| *other == tile)
                    || self
                        .loader
                        .as_ref()
                        .is_some_and(|loader| loader.is_expected(tile))
            };
            let nearest = self
                .outdated
                .iter()
                .copied()
                .filter(|tile| !is_on_its_way(*tile))
                .min_by(|first, second| {
                    let distance = |tile: &TileCoordinates| tile.distance_to(viewer);
                    distance(first).total_cmp(&distance(second))
                });
            let Some(coordinates) = nearest else { break };
            self.outdated.remove(&coordinates);
            if let Some(tile) = self.terrain.tile(coordinates) {
                copied_heights += tile.heights.len();
                let photo = self.grass_field.photo(coordinates);
                let ground = GroundToPlant::Shown(tile.clone(), photo);
                self.plant(coordinates, ground);
            }
        }
    }

    fn plant_loaded(&mut self, viewer: DVec2, shows_details: bool) {
        let room = MOST_TILES_IN_PROGRESS.saturating_sub(self.in_progress.len());
        let Some(loader) = &mut self.loader else {
            return;
        };
        for mut tile in loader.take_ready(room) {
            let coordinates = tile.displayed.coordinates;
            if let Some(natural) = tile.natural.take() {
                self.saved_ground.insert(coordinates, *natural);
            }
            let is_detailed = shows_details && coordinates.distance_to(viewer) < DETAIL_DISTANCE;
            self.outdated.remove(&coordinates);
            self.plant(
                coordinates,
                GroundToPlant::New(Box::new(NewGround { tile, is_detailed })),
            );
        }
    }

    /// With the current version of the route.
    fn plant(&mut self, tile: TileCoordinates, ground: GroundToPlant) {
        let (Some(route), Some(planting)) = (&self.route, &self.planting) else {
            return;
        };
        self.last_order += 1;
        let order = PlantingOrder {
            number: self.last_order,
            planter: Arc::clone(&route.planter),
            ground,
        };
        if planting.order(order) {
            self.in_progress.insert(self.last_order, tile);
        }
    }

    /// Loads again the tiles that came near the viewer, or went away.
    fn change_details(&mut self, viewer: DVec2) {
        if self.is_loading() {
            return;
        }
        let Some(loader) = &mut self.loader else {
            return;
        };
        let mut changed = Vec::new();
        for (tile, shown) in &mut self.tiles {
            let distance = tile.distance_to(viewer);
            let is_changed = if shown.is_detailed {
                distance > FORGOTTEN_DETAIL_DISTANCE
            } else {
                distance < DETAIL_DISTANCE
            };
            if is_changed {
                // Not asked for again if it fails.
                shown.is_detailed = !shown.is_detailed;
                changed.push(*tile);
            }
        }
        if !changed.is_empty() {
            loader.request(changed, viewer);
        }
    }

    /// Whether the natural ground of the tile is loaded, or will not come.
    pub fn is_ground_settled(&self, tile: TileCoordinates) -> bool {
        self.saved_ground.contains(tile)
            || self
                .loader
                .as_ref()
                .is_some_and(|loader| !loader.is_expected(tile))
    }

    /// The one that the tiles follow.
    pub fn ground_track(&self) -> Option<&Arc<GroundTrack>> {
        self.route.as_ref().map(|route| &route.ground_track)
    }

    /// The roads and the tiles of the route, once they are read.
    pub fn source(&self) -> Option<Arc<TerrainSource>> {
        self.loader.as_ref().map(TerrainLoader::source)
    }

    pub fn grass(&self) -> Option<(&Terrain, &GrassField)> {
        self.route.as_ref()?;
        Some((&self.terrain, &self.grass_field))
    }

    /// Until the terrain follows the route, and every tile within range is shown.
    pub fn is_loading(&self) -> bool {
        self.preparation.is_some()
            || self
                .opening
                .as_ref()
                .is_some_and(|opening| !opening.has_failed)
            || !self.in_progress.is_empty()
            || self.loader.as_ref().is_some_and(TerrainLoader::is_loading)
    }

    /// Loading, or planting what is loaded.
    pub fn is_busy(&self) -> bool {
        self.is_loading() || !self.outdated.is_empty()
    }
}
