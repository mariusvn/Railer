//! Loads the surroundings of a route while the train runs. A simplified version of the tiles around the
//! camera stays in memory, and the details follow the path of the train, or the camera when it goes
//! elsewhere.
//!
//! Tiles are swapped where both versions look the same: the details of the ground only show closer
//! than `DISTANT_RANGE`, those of the plants than `LOW_PLANT_RANGE`, and they arrive long before. The
//! track is streamed by blocks, as far as the ground.

mod cache;
mod plan;
mod tile;
mod track;
mod workers;

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use glam::{DVec2, DVec3, Vec2};
use railer_sim::format::read_file;
use railer_sim::format::scenery::SceneryFile;
use railer_sim::format::track::TrackFile;
use railer_sim::track::Track;
use serde::Serialize;

pub use plan::{Viewer, Way};
use railer_scenery::sky_visibility::SkyGrid;

use crate::road_traffic::{CarParks, RoadNetwork, survey_roads};
use crate::scenery_objects::{
    LoadedObject, RoadPiece, add_floors_along, add_solids_near, place_objects,
};
use cache::RouteCache;
use plan::{DISTANT_LOAD_RADIUS, horizontal, keeps_distant, needed_tiles, tiles_to_forget};
use railer_renderer::scene::ModelInstance;
use railer_renderer::{
    MeshBatch, PlantUploader, PlantedTile, Renderer, SKY_RANGE, StaticMeshGroup, TileUploader,
    UploadBudget, UploadedTile,
};
use railer_scenery::building_mesh;
use railer_scenery::signal_placement::SightLine;
use railer_scenery::terrain::{
    DISTANT_RANGE, DisplayedTile, EarthworkSlopes, GroundTrack, Terrain, TerrainLayers,
    TerrainSource, TileCoordinates, terrain_directory,
};
use railer_scenery::track_mesh::TrackBlocks;
use railer_scenery::vegetation::{GrassField, Obstacles, Planter};
use tile::{
    TileRequest, TileSource, TileVersion, add_walls_near, list_tunnel_points, paved_outline,
};
pub use tile::{buildings_around, share_buildings};
use track::TrackStream;
use workers::Workers;

/// Metres to go. Closer, a needed tile is loaded even over the budget.
const URGENT_DISTANCE: f64 = 1000.0;
const PLAN_INTERVAL: Duration = Duration::from_millis(100);
/// Metres around a place where everything is there before the game shows it: what a platform and the
/// first seconds of a trip show. The rest comes into view while the train leaves.
const START_RANGES: Ranges = Ranges {
    details: 200.0,
    everything: 1200.0,
    track: 4000.0,
};
/// The same after a jump of the camera, which may look far along the track.
const JUMP_RANGES: Ranges = Ranges {
    track: 12_000.0,
    ..START_RANGES
};
/// Until the tiles are there up to this distance, more threads work.
const SETTLED_RANGES: Ranges = Ranges {
    details: DISTANT_RANGE,
    everything: 4000.0,
    track: 0.0,
};
/// For an image that must not show anything missing.
const WHOLE_RANGES: Ranges = Ranges {
    track: DISTANT_LOAD_RADIUS,
    ..SETTLED_RANGES
};
/// Of a frame of the loading screen, which stays alive meanwhile.
const HURRIED_TIME_PER_FRAME: Duration = Duration::from_millis(8);
/// Largest share of a frame spent on sending meshes, which happens on the thread of the frames.
const MESH_BYTES_PER_FRAME: u64 = 4 << 20;
const MESH_TIME_PER_FRAME: Duration = Duration::from_micros(1500);

/// Metres around a place.
#[derive(Clone, Copy, PartialEq)]
struct Ranges {
    /// Of the detailed tiles.
    details: f64,
    /// Of at least the distant ones.
    everything: f64,
    track: f64,
}

/// Everything within these ranges of at least one place is waited for.
#[derive(PartialEq)]
struct Hurry {
    /// As x and z in the world.
    places: Vec<DVec2>,
    ranges: Ranges,
}

impl Hurry {
    /// Of the nearest place, from what `distance` gives for each one.
    fn distance_to(&self, distance: impl Fn(DVec2) -> f64) -> f64 {
        self.places
            .iter()
            .map(|place| distance(*place))
            .fold(f64::INFINITY, f64::min)
    }

    fn distance_to_tile(&self, tile: TileCoordinates) -> f64 {
        self.distance_to(|place| tile.distance_to(place))
    }
}

/// A version that is not shown yet, because some of its meshes still have to be sent.
struct ArrivingVersion {
    tile: TileCoordinates,
    version: TileVersion,
    byte_count: u64,
}

struct Details {
    byte_count: u64,
    sky: Option<SkyGrid>,
}

#[derive(Default)]
struct StreamedTile {
    /// Missing until it is loaded, and again once the camera is far.
    distant: Option<DisplayedTile>,
    /// Kept aside while the detailed ground is drawn.
    distant_ground: Option<UploadedTile>,
    distant_plants: Option<PlantedTile>,
    details: Option<Details>,
    /// Its details can already be seen, and they are not there.
    is_late: bool,
    has_failed: bool,
}

/// What the threads that prepare tiles need of the renderer.
pub struct TileUploaders {
    ground: TileUploader,
    plants: PlantUploader,
}

/// What the surroundings are made from.
pub struct StreamedRoute<'a> {
    pub name: &'a str,
    pub file: &'a TrackFile,
    pub track: &'a Track,
    pub scenery: &'a SceneryFile,
    pub objects: Vec<LoadedObject>,
    /// Of its signals.
    pub sight_lines: &'a [SightLine],
    pub blocks: TrackBlocks,
}

/// Ready to be streamed. Any thread can make it.
pub struct Surroundings {
    source: Arc<TileSource>,
    tiles: Vec<TileCoordinates>,
    blocks: TrackBlocks,
    road_network: Arc<RoadNetwork>,
    car_parks: Arc<CarParks>,
}

impl Surroundings {
    /// Slow for a long route.
    pub fn new(route: StreamedRoute<'_>, uploaders: TileUploaders) -> anyhow::Result<Self> {
        let StreamedRoute {
            name,
            file,
            track,
            scenery,
            objects,
            sight_lines,
            blocks,
        } = route;
        let ground_track = GroundTrack::new(file, track, EarthworkSlopes::default());
        let mut terrain = TerrainSource::open(terrain_directory(name), &ground_track)?;
        terrain.pave_structures(objects.iter().filter_map(paved_outline));
        let roads_file = Path::new("content/routes").join(name).join("roads.ron");
        if roads_file.is_file() {
            terrain.add_roads(&read_file(&roads_file)?);
        }
        let (road_network, car_parks) = survey_roads(&terrain, file, track, &objects);
        let tiles = terrain.tiles().collect();
        let terrain_layers = Arc::new(TerrainLayers::new(scenery));
        let obstacles = Obstacles::with_sight_lines(file, track, scenery, sight_lines);
        let planter =
            Planter::new(&scenery.vegetation, obstacles).with_layers(Arc::clone(&terrain_layers));
        let source = Arc::new(TileSource {
            terrain,
            terrain_layers,
            tunnels: list_tunnel_points(file, track, &ground_track),
            ground_track,
            track_points: building_mesh::track_points(track),
            buildings: share_buildings(&scenery.buildings),
            planter,
            objects,
            cache: RouteCache::new(name),
            uploader: uploaders.ground,
            plant_uploader: uploaders.plants,
            budget: Arc::new(UploadBudget::new()),
        });
        Ok(Self {
            source,
            tiles,
            blocks,
            road_network: Arc::new(road_network),
            car_parks: Arc::new(car_parks),
        })
    }
}

impl TileSource {
    fn start_workers(self: &Arc<Self>) -> Workers<TileRequest, Vec<TileVersion>> {
        let source = Arc::clone(self);
        Workers::start(move |request| source.prepare(request))
    }
}

pub struct Streaming {
    source: Arc<TileSource>,
    /// Where the cars drive.
    road_network: Arc<RoadNetwork>,
    car_parks: Arc<CarParks>,
    workers: Workers<TileRequest, Vec<TileVersion>>,
    track: TrackStream,
    tiles: BTreeMap<TileCoordinates, StreamedTile>,
    arriving: VecDeque<ArrivingVersion>,
    grass_field: GrassField,
    last_plan: Option<Instant>,
    /// The game waits for the tiles behind a loading screen.
    hurry: Option<Hurry>,
    /// No tile is late before: the game starts without waiting for all of them.
    has_settled: bool,
    late_tile_count: usize,
    sent_mesh_bytes: u64,
    longest_update: Cell<Duration>,
}

/// For the control API. Late tiles are counted since the route was loaded.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct StreamingFigures {
    pub tiles: usize,
    pub distant_tiles_loaded: usize,
    pub detailed_tiles_loaded: usize,
    pub tiles_waiting: usize,
    pub late_tiles: usize,
    pub late_tiles_since_start: usize,
    pub failed_tiles: usize,
    /// Of about 1 km each.
    pub track_blocks: usize,
    pub track_blocks_loaded: usize,
    pub sent_megabytes: f64,
    pub detailed_megabytes: f64,
    /// On the thread of the frames, since the last time it was read.
    pub longest_update_ms: f64,
}

impl TileUploaders {
    pub fn of(renderer: &Renderer) -> Self {
        Self {
            ground: renderer.tile_uploader(),
            plants: renderer.plant_uploader(),
        }
    }
}

impl Streaming {
    pub fn new(surroundings: Surroundings) -> Self {
        let Surroundings {
            source,
            tiles,
            blocks,
            road_network,
            car_parks,
        } = surroundings;
        let tiles = tiles
            .into_iter()
            .map(|tile| (tile, StreamedTile::default()));
        Self {
            workers: source.start_workers(),
            tiles: tiles.collect(),
            source,
            track: TrackStream::new(blocks),
            road_network,
            car_parks,
            arriving: VecDeque::new(),
            grass_field: GrassField::default(),
            last_plan: None,
            hurry: None,
            has_settled: false,
            late_tile_count: 0,
            sent_mesh_bytes: 0,
            longest_update: Cell::default(),
        }
    }

    /// Goes on from another part of the same network. What both parts have stays as it is shown: it is
    /// made the same from either, away from their edges.
    pub fn follow(
        &mut self,
        surroundings: Surroundings,
        terrain: &mut Terrain,
        renderer: &mut Renderer,
    ) {
        let Surroundings {
            source,
            tiles,
            blocks,
            road_network,
            car_parks,
        } = surroundings;
        let tiles: BTreeSet<TileCoordinates> = tiles.into_iter().collect();
        self.arriving
            .retain(|arriving| tiles.contains(&arriving.tile));
        let gone: Vec<TileCoordinates> = self
            .tiles
            .keys()
            .filter(|tile| !tiles.contains(tile))
            .copied()
            .collect();
        for tile in gone {
            let state = &self.tiles[&tile];
            if state.distant.is_some() || state.details.is_some() {
                self.forget_tile(tile, terrain, renderer);
            }
            self.tiles.remove(&tile);
        }
        for tile in tiles {
            self.tiles.entry(tile).or_default();
        }
        self.track.follow(blocks, renderer);
        self.road_network = road_network;
        self.car_parks = car_parks;
        // Lets the threads of the last one finish what they are sending.
        self.source.budget.set_unlimited(true);
        self.workers = source.start_workers();
        self.source = source;
        self.last_plan = None;
    }

    /// For a loading screen: loads as fast as possible what a trip that starts anywhere between these
    /// places shows first, and nothing else.
    pub fn hurry_for_start(&mut self, places: &[DVec3]) {
        self.hurry(places, START_RANGES);
    }

    fn hurry(&mut self, places: &[DVec3], ranges: Ranges) {
        let places = places.iter().map(|place| horizontal(*place)).collect();
        let hurry = Some(Hurry { places, ranges });
        if self.hurry != hurry {
            self.hurry = hurry;
            self.last_plan = None;
            self.source.budget.set_unlimited(true);
            self.workers.set_hurried(true);
            self.track.set_hurried(true);
        }
    }

    /// Back to a little during each frame.
    pub fn stop_hurrying(&mut self) {
        if self.hurry.take().is_some() {
            self.last_plan = None;
            self.source.budget.set_unlimited(false);
        }
    }

    /// Tiles and blocks of track still to come before the end of the hurry.
    pub fn hurried_count(&self) -> usize {
        self.hurry.as_ref().map_or(0, |hurry| {
            self.missing_count(hurry) + self.track.missing_count(hurry)
        })
    }

    /// Runs once per frame. Returns true when the ground changed somewhere.
    pub fn update(
        &mut self,
        viewer: &Viewer<'_>,
        terrain: &mut Terrain,
        renderer: &mut Renderer,
    ) -> bool {
        let start = Instant::now();
        self.source.budget.begin_frame();
        self.receive(renderer);
        let has_ground_changed = self.show_arriving(terrain, renderer);
        let hurried_time = self.hurry.is_some().then_some(HURRIED_TIME_PER_FRAME);
        self.track.show_arriving(hurried_time, renderer);
        let is_plan_old = self
            .last_plan
            .is_none_or(|last_plan| last_plan.elapsed() > PLAN_INTERVAL);
        if is_plan_old {
            self.last_plan = Some(start);
            let is_settled = self.is_settled(viewer.camera);
            let is_hurried = self.hurry.is_some() || !is_settled;
            self.workers.set_hurried(is_hurried);
            self.track.set_hurried(is_hurried);
            self.has_settled |= is_settled;
            self.plan(viewer, terrain, renderer);
            let camera = horizontal(viewer.camera);
            self.track.plan(camera, self.hurry.as_ref(), renderer);
        }
        if self.hurry.is_some() {
            renderer.flush_uploads();
        } else {
            let longest = self.longest_update.get().max(start.elapsed());
            self.longest_update.set(longest);
        }
        has_ground_changed
    }

    /// After a jump of the camera: the game waits on purpose, rather than showing a simplified ground.
    /// `is_whole` waits for all that can be seen, up to the horizon of the details, and not only for what
    /// is near. Returns false when everything was already there.
    pub fn load_around(
        &mut self,
        is_whole: bool,
        viewer: &Viewer<'_>,
        terrain: &mut Terrain,
        renderer: &mut Renderer,
    ) -> bool {
        let ranges = if is_whole { WHOLE_RANGES } else { JUMP_RANGES };
        self.hurry(&[viewer.camera], ranges);
        let is_loading = self.hurried_count() > 0;
        while self.hurried_count() > 0 {
            if !self.update(viewer, terrain, renderer) {
                thread::sleep(Duration::from_millis(1));
            }
        }
        self.stop_hurrying();
        is_loading
    }

    /// Whether everything that can be seen from a place is there, up to the horizon of its details.
    pub fn is_settled(&self, place: DVec3) -> bool {
        let whole_view = Hurry {
            places: vec![horizontal(place)],
            ranges: SETTLED_RANGES,
        };
        self.missing_count(&whole_view) == 0
    }

    /// Must agree with what `plan` asks for: the game waits for them.
    fn missing_count(&self, hurry: &Hurry) -> usize {
        self.tiles
            .iter()
            .filter(|(tile, state)| {
                let distance = hurry.distance_to_tile(**tile);
                !state.has_failed
                    && ((distance < hurry.ranges.everything && state.distant.is_none())
                        || (distance < hurry.ranges.details && state.details.is_none()))
            })
            .count()
    }

    /// Adds the triangles of the objects and the walls of the buildings within `reach` metres of a
    /// place, in the world. `objects` are those that `place_objects` gave.
    pub fn add_solids_near(
        &self,
        objects: &[ModelInstance],
        terrain: &Terrain,
        place: DVec3,
        reach: f64,
        solids: &mut Vec<[DVec3; 3]>,
    ) {
        for (object, instance) in self.source.objects.iter().zip(objects) {
            add_solids_near(&object.shape, instance, place, reach, solids);
        }
        let tile = TileCoordinates::containing(horizontal(place));
        for (east, south) in (-1..=1).flat_map(|east| (-1..=1).map(move |south| (east, south))) {
            let neighbour = TileCoordinates {
                east: tile.east + east,
                south: tile.south + south,
            };
            for building in self.source.buildings.get(&neighbour).into_iter().flatten() {
                add_walls_near(building, terrain, place, reach, solids);
            }
        }
    }

    /// Adds the floors of the objects along a road, in the world. No car drives on a building.
    pub fn add_floors_along(
        &self,
        objects: &[ModelInstance],
        road: &RoadPiece<'_>,
        floors: &mut Vec<[DVec3; 3]>,
    ) {
        for (object, instance) in self.source.objects.iter().zip(objects) {
            add_floors_along(&object.shape, instance, road, floors);
        }
    }

    pub fn place_objects(&self, terrain: &Terrain) -> Vec<ModelInstance> {
        place_objects(&self.source.objects, terrain)
    }

    /// From 0, deep in a tunnel, to 1, where nothing hides the sky or the details are not loaded.
    pub fn sky_openness(&self, position: DVec3) -> f64 {
        self.sky_at(position)
            .map_or(1.0, |(sky, place)| sky.openness(place, position.y))
    }

    /// From 0 to 1, in a tunnel or a station under a slab.
    pub fn darkness(&self, position: DVec3) -> f64 {
        self.sky_at(position)
            .map_or(0.0, |(sky, place)| sky.darkness(place, position.y))
    }

    /// With the place in the tile.
    fn sky_at(&self, position: DVec3) -> Option<(&SkyGrid, Vec2)> {
        let place = horizontal(position);
        let tile = TileCoordinates::containing(place);
        let sky = self.tiles.get(&tile)?.details.as_ref()?.sky.as_ref()?;
        Some((sky, (place - tile.corner()).as_vec2()))
    }

    /// Where the grass grows on the detailed tiles.
    pub fn grass_field(&self) -> &GrassField {
        &self.grass_field
    }

    pub fn road_network(&self) -> &Arc<RoadNetwork> {
        &self.road_network
    }

    pub fn car_parks(&self) -> &Arc<CarParks> {
        &self.car_parks
    }

    pub fn ground_track(&self) -> &GroundTrack {
        &self.source.ground_track
    }

    pub fn figures(&self) -> StreamingFigures {
        let count = |is_counted: fn(&StreamedTile) -> bool| {
            self.tiles.values().filter(|tile| is_counted(tile)).count()
        };
        let megabytes = |bytes: u64| bytes as f64 / f64::from(1 << 20);
        StreamingFigures {
            tiles: self.tiles.len(),
            distant_tiles_loaded: count(|tile| tile.distant.is_some()),
            detailed_tiles_loaded: count(|tile| tile.details.is_some()),
            tiles_waiting: self.workers.waiting_count() + self.arriving.len(),
            late_tiles: count(|tile| tile.is_late),
            late_tiles_since_start: self.late_tile_count,
            failed_tiles: count(|tile| tile.has_failed),
            track_blocks: self.track.count(),
            track_blocks_loaded: self.track.shown_count(),
            sent_megabytes: megabytes(self.source.budget.sent_bytes() + self.sent_mesh_bytes),
            detailed_megabytes: megabytes(self.detail_bytes()),
            longest_update_ms: self.longest_update.take().as_secs_f64() * 1000.0,
        }
    }

    pub fn late_tile_count(&self) -> usize {
        self.late_tile_count
    }

    pub fn detail_bytes(&self) -> u64 {
        self.tiles
            .values()
            .filter_map(|tile| Some(tile.details.as_ref()?.byte_count))
            .sum()
    }

    fn receive(&mut self, renderer: &mut Renderer) {
        while let Some((tile, versions)) = self.workers.take_ready() {
            match versions {
                Ok(versions) => {
                    for version in versions {
                        let batch = MeshBatch {
                            tile,
                            is_detailed: version.is_detailed,
                        };
                        renderer.show_mesh_batch(StaticMeshGroup::Buildings, batch, false);
                        let meshes = version.buildings.iter();
                        self.arriving.push_back(ArrivingVersion {
                            tile,
                            byte_count: version.ground.byte_count()
                                + version.plants.byte_count()
                                + meshes.map(|mesh| mesh.byte_count()).sum::<u64>(),
                            version,
                        });
                    }
                }
                Err(error) => {
                    log::error!("a tile is missing: {error:#}");
                    self.tiles.entry(tile).or_default().has_failed = true;
                }
            }
        }
    }

    fn show_arriving(&mut self, terrain: &mut Terrain, renderer: &mut Renderer) -> bool {
        let start = Instant::now();
        let mut sent_bytes = 0;
        let mut has_ground_changed = false;
        let (longest, most_bytes) = if self.hurry.is_some() {
            (HURRIED_TIME_PER_FRAME, u64::MAX)
        } else {
            (MESH_TIME_PER_FRAME, MESH_BYTES_PER_FRAME)
        };
        while sent_bytes < most_bytes && start.elapsed() < longest {
            let Some(mut arriving) = self.arriving.pop_front() else {
                break;
            };
            if let Some(mesh) = arriving.version.buildings.pop() {
                let batch = MeshBatch {
                    tile: arriving.tile,
                    is_detailed: arriving.version.is_detailed,
                };
                sent_bytes += mesh.byte_count();
                renderer.add_batch_mesh(StaticMeshGroup::Buildings, batch, mesh);
                self.arriving.push_front(arriving);
            } else {
                self.show(arriving, terrain, renderer);
                has_ground_changed = true;
            }
        }
        self.sent_mesh_bytes += sent_bytes;
        has_ground_changed
    }

    /// Takes the place of the other version.
    fn show(&mut self, arriving: ArrivingVersion, terrain: &mut Terrain, renderer: &mut Renderer) {
        let ArrivingVersion {
            tile,
            version,
            byte_count,
        } = arriving;
        let state = self.tiles.entry(tile).or_default();
        // The details came back first: the distant version waits behind them.
        if !version.is_detailed && state.details.is_some() {
            state.distant_ground = Some(version.ground);
            state.distant_plants = Some(version.plants);
            state.distant = Some(version.displayed);
            return;
        }
        let previous_ground = renderer.replace_terrain_tile(version.ground);
        let previous_plants = renderer.replace_tile_plants(version.plants);
        self.grass_field.insert(tile, version.grass);
        let mut show_batch = |is_detailed, is_shown| {
            let batch = MeshBatch { tile, is_detailed };
            renderer.show_mesh_batch(StaticMeshGroup::Buildings, batch, is_shown);
        };
        show_batch(version.is_detailed, true);
        if version.is_detailed {
            show_batch(false, false);
            state.distant_ground = previous_ground;
            state.distant_plants = Some(previous_plants);
            state.details = Some(Details {
                byte_count,
                sky: version.sky,
            });
            state.is_late = false;
            terrain.insert(version.displayed);
        } else {
            terrain.insert(version.displayed.clone());
            state.distant = Some(version.displayed);
        }
    }

    /// Goes back to the distant version, or to nothing when it is not there.
    fn forget_details(
        &mut self,
        tile: TileCoordinates,
        terrain: &mut Terrain,
        renderer: &mut Renderer,
    ) {
        let Some(state) = self.tiles.get_mut(&tile) else {
            return;
        };
        if let (Some(ground), Some(distant)) = (state.distant_ground.take(), &state.distant) {
            renderer.replace_terrain_tile(ground);
            terrain.insert(distant.clone());
        } else if state.distant.is_none() {
            renderer.remove_terrain_tile(tile);
            terrain.remove(tile);
        }
        if let Some(plants) = state.distant_plants.take() {
            renderer.replace_tile_plants(plants);
        }
        self.grass_field.insert(tile, None);
        state.details = None;
        let batch = |is_detailed| MeshBatch { tile, is_detailed };
        renderer.remove_mesh_batch(StaticMeshGroup::Buildings, batch(true));
        renderer.show_mesh_batch(StaticMeshGroup::Buildings, batch(false), true);
    }

    /// Goes back to how it was before it was first loaded.
    fn forget_tile(
        &mut self,
        tile: TileCoordinates,
        terrain: &mut Terrain,
        renderer: &mut Renderer,
    ) {
        if self
            .tiles
            .get(&tile)
            .is_some_and(|state| state.details.is_some())
        {
            self.forget_details(tile, terrain, renderer);
        }
        renderer.remove_terrain_tile(tile);
        let batch = MeshBatch {
            tile,
            is_detailed: false,
        };
        renderer.remove_mesh_batch(StaticMeshGroup::Buildings, batch);
        terrain.remove(tile);
        if let Some(state) = self.tiles.get_mut(&tile) {
            state.distant = None;
        }
    }

    fn plan(&mut self, viewer: &Viewer<'_>, terrain: &mut Terrain, renderer: &mut Renderer) {
        let needed = needed_tiles(viewer);
        let memory_budget = renderer.quality().level().detail_memory_budget;
        let camera = horizontal(viewer.camera);

        let detailed: Vec<(TileCoordinates, u64)> = self
            .tiles
            .iter()
            .filter_map(|(tile, state)| Some((*tile, state.details.as_ref()?.byte_count)))
            .collect();
        for tile in tiles_to_forget(&detailed, &needed, camera, memory_budget) {
            self.forget_details(tile, terrain, renderer);
        }

        // Those that are arriving are forgotten once they are there, and the game waits for those of
        // a hurry.
        let arriving_tiles: BTreeSet<TileCoordinates> =
            self.arriving.iter().map(|arriving| arriving.tile).collect();
        let far_tiles: Vec<TileCoordinates> = self
            .tiles
            .iter()
            .filter(|(tile, state)| {
                (state.distant.is_some() || state.details.is_some())
                    && !keeps_distant(true, tile.distance_to(camera))
                    && !needed.contains_key(*tile)
                    && !arriving_tiles.contains(*tile)
                    && !self.hurry.as_ref().is_some_and(|hurry| {
                        hurry.distance_to_tile(**tile) < hurry.ranges.everything
                    })
            })
            .map(|(tile, _)| *tile)
            .collect();
        for tile in far_tiles {
            self.forget_tile(tile, terrain, renderer);
        }

        let has_room = self.detail_bytes() < memory_budget;
        let mut requests = Vec::new();
        for (tile, state) in &mut self.tiles {
            let distance = tile.distance_to(camera);
            if let Some(Details {
                sky: Some(grid), ..
            }) = &state.details
                && distance < SKY_RANGE
            {
                renderer.show_sky_grid(*tile, grid);
            }
            let metres_to_go = needed.get(tile).copied();
            let is_late = state.details.is_none() && !state.has_failed && distance < DISTANT_RANGE;
            if is_late && !state.is_late && self.hurry.is_none() && self.has_settled {
                self.late_tile_count += 1;
            }
            state.is_late = is_late;

            let hurried_distance = self
                .hurry
                .as_ref()
                .map(|hurry| hurry.distance_to_tile(*tile));
            // Whatever the budget, the game waits for them.
            let needs_details = state.details.is_none()
                && match (&self.hurry, hurried_distance) {
                    (Some(hurry), Some(distance)) => distance < hurry.ranges.details,
                    _ => metres_to_go.is_some_and(|metres| has_room || metres < URGENT_DISTANCE),
                };
            let is_hurried_for = self
                .hurry
                .as_ref()
                .zip(hurried_distance)
                .is_some_and(|(hurry, distance)| distance < hurry.ranges.everything);
            // The details need it to go back to.
            let needs_distant = state.distant.is_none()
                && (needs_details || is_hurried_for || keeps_distant(false, distance));
            let is_arriving = arriving_tiles.contains(tile);
            if (needs_distant || needs_details) && !state.has_failed && !is_arriving {
                let request = TileRequest {
                    tile: *tile,
                    needs_distant,
                    needs_details,
                };
                let urgency = hurried_distance.or(metres_to_go).unwrap_or(distance);
                requests.push((urgency, request));
            }
        }
        requests.sort_by(|(first, _), (second, _)| first.total_cmp(second));
        self.workers
            .request(requests.into_iter().map(|(_, request)| request).collect());
    }
}

impl Drop for Streaming {
    /// Lets the threads finish what they are sending.
    fn drop(&mut self) {
        self.source.budget.set_unlimited(true);
    }
}
