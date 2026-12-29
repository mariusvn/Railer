//! The buildings of the editor near the place looked at, one batch of meshes by tile. Other threads
//! find the tiles that changed and build them, nearest first, and the one of the frames only chooses
//! them and sends them to the graphics card.

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc::{self, TryRecvError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use glam::{DVec2, DVec3};
use railer_sim::format::scenery::{GeneratedBuilding, SceneryFile};

use super::are_same;
use super::ground::{EditorGround, GroundViewer};
use super::layers::Layers;
use super::survey::Survey;
use railer_play::streaming::{buildings_around, share_buildings};
use railer_renderer::{MeshBatch, Renderer, StaticMeshGroup};
use railer_scenery::building_mesh::{build_some_buildings, track_points};
use railer_scenery::mesh::PreparedMesh;
use railer_scenery::processor_cores::{give_way, loading_thread_count};
use railer_scenery::terrain::{TILE_SIZE, TileCoordinates};

/// Metres from the place looked at up to which tiles have their buildings.
const BUILDING_RANGE: f64 = 3000.0;
const TEST_DRIVE_RANGE: f64 = 4000.0;
/// Beyond the range times this, they lose them. More than 1, so that a tile is not built at each step
/// back and forth.
const FORGOTTEN_RANGE_FACTOR: f64 = 1.3;
/// Metres. When a point of the screen covers more, nothing new is built: the map draws the outlines.
const LARGEST_BUILT_POINT: f64 = 4.0;
/// Spent on uploads at each frame, beyond the first tile.
const UPLOAD_BUDGET: Duration = Duration::from_millis(4);

type BuildingsByTile = BTreeMap<TileCoordinates, Vec<Arc<GeneratedBuilding>>>;
type PointsByTile = BTreeMap<TileCoordinates, Vec<DVec3>>;

#[derive(Default)]
pub struct EditorBuildings {
    /// The last version that was asked for.
    asked: Option<Version>,
    preparation: Option<mpsc::Receiver<Preparation>>,
    /// What the tiles are built from.
    prepared: Option<Arc<Prepared>>,
    workers: Option<Workers>,
    last_order: u64,
    /// Tiles whose meshes are those of `prepared`, or on their way.
    requested: BTreeSet<TileCoordinates>,
    /// Order of the last job of each tile, until its result is shown.
    expected: BTreeMap<TileCoordinates, u64>,
    /// Order of what the graphics card has.
    shown: BTreeMap<TileCoordinates, u64>,
}

/// A state of the route. Cheap to clone.
#[derive(Clone)]
pub struct Version {
    pub scenery: Arc<SceneryFile>,
    pub layers: Layers,
    pub survey: Arc<Survey>,
    /// Changes when imported ground arrives.
    pub layers_revision: u64,
}

struct Prepared {
    version: Version,
    /// Of the whole route, without those that are cleared.
    buildings: Arc<BuildingsByTile>,
    track_points: Arc<PointsByTile>,
}

struct Preparation {
    prepared: Prepared,
    changed: BTreeSet<TileCoordinates>,
}

impl EditorBuildings {
    /// Once per frame.
    pub fn update(
        &mut self,
        version: Version,
        ground: &EditorGround,
        viewer: &GroundViewer,
        renderer: &mut Renderer,
    ) {
        if self.asked.is_none() {
            // Of the last trip, or of the route that was edited before.
            renderer.clear_static_meshes(StaticMeshGroup::Buildings);
        }
        if let Some(workers) = &self.workers {
            workers.queue.lock().focus = viewer.focus;
        }
        self.collect_preparation(renderer);
        let is_asked = self.asked.as_ref().is_some_and(|asked| {
            Arc::ptr_eq(&asked.scenery, &version.scenery)
                && Arc::ptr_eq(&asked.layers.terrain_layers, &version.layers.terrain_layers)
                && Arc::ptr_eq(&asked.survey, &version.survey)
                && asked.layers_revision == version.layers_revision
        });
        // One preparation at a time: the next one is for the last of the versions that came meanwhile.
        if !is_asked && self.preparation.is_none() {
            self.asked = Some(version.clone());
            self.preparation = Some(prepare(version, self.prepared.clone()));
        }
        self.follow_viewer(ground, viewer, renderer);
        self.upload(renderer);
    }

    /// The buildings near the place looked at are not those of the last version yet.
    pub fn is_busy(&self) -> bool {
        self.preparation.is_some() || !self.expected.is_empty()
    }

    fn collect_preparation(&mut self, renderer: &mut Renderer) {
        let Some(preparation) = &self.preparation else {
            return;
        };
        let Preparation { prepared, changed } = match preparation.try_recv() {
            Ok(preparation) => preparation,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                log::error!("the buildings do not follow the last change of the route");
                self.preparation = None;
                return;
            }
        };
        self.preparation = None;
        for tile in changed {
            if !prepared.buildings.contains_key(&tile) {
                self.forget(tile, renderer);
                continue;
            }
            self.requested.remove(&tile);
            // A waiting job is out of date.
            if let Some(workers) = &self.workers
                && workers.queue.lock().jobs.remove(&tile).is_some()
            {
                self.expected.remove(&tile);
            }
        }
        let old = self.prepared.replace(Arc::new(prepared));
        // Freeing what a long route takes is too long for a frame.
        thread::spawn(move || drop(old));
    }

    fn forget(&mut self, tile: TileCoordinates, renderer: &mut Renderer) {
        self.requested.remove(&tile);
        self.expected.remove(&tile);
        if let Some(workers) = &self.workers {
            workers.queue.lock().jobs.remove(&tile);
        }
        if self.shown.remove(&tile).is_some() {
            renderer.remove_mesh_batch(StaticMeshGroup::Buildings, batch(tile));
        }
    }

    /// Asks for the tiles that are wanted once their ground is known, and drops those that are too far.
    fn follow_viewer(
        &mut self,
        ground: &EditorGround,
        viewer: &GroundViewer,
        renderer: &mut Renderer,
    ) {
        let focus = viewer.focus;
        // Zero during a test drive.
        let range = if viewer.metres_per_point == 0.0 {
            TEST_DRIVE_RANGE
        } else {
            BUILDING_RANGE
        };
        let far: Vec<TileCoordinates> = self
            .shown
            .keys()
            .chain(&self.requested)
            .copied()
            .filter(|tile| tile.distance_to(focus) > range * FORGOTTEN_RANGE_FACTOR)
            .collect();
        for tile in far {
            self.forget(tile, renderer);
        }
        if let Some(workers) = &self.workers {
            workers.queue.lock().jobs.retain(|tile, _| {
                let is_wanted = tile.distance_to(focus) <= range;
                if !is_wanted {
                    self.requested.remove(tile);
                    self.expected.remove(tile);
                }
                is_wanted
            });
        }
        if viewer.metres_per_point > LARGEST_BUILT_POINT {
            return;
        }
        let Some(prepared) = &self.prepared else {
            return;
        };
        let missing: Vec<TileCoordinates> = prepared
            .buildings
            .keys()
            .copied()
            .filter(|tile| tile.distance_to(focus) <= range && !self.requested.contains(tile))
            .filter(|tile| around(*tile).all(|near| ground.is_ground_settled(near)))
            .collect();
        if missing.is_empty() {
            return;
        }
        self.last_order += 1;
        let workers = self.workers.get_or_insert_with(|| Workers::start(focus));
        let mut waiting = workers.queue.lock();
        for tile in missing {
            self.requested.insert(tile);
            self.expected.insert(tile, self.last_order);
            let job = (self.last_order, Arc::clone(prepared));
            waiting.jobs.insert(tile, job);
        }
        drop(waiting);
        workers.queue.has_jobs.notify_all();
    }

    fn upload(&mut self, renderer: &mut Renderer) {
        let Some(workers) = &self.workers else {
            return;
        };
        let start = Instant::now();
        while let Ok(built) = workers.results.try_recv() {
            let tile = built.tile;
            let Some(&expected) = self.expected.get(&tile) else {
                // Forgotten since.
                continue;
            };
            if expected == built.order {
                self.expected.remove(&tile);
            }
            // Another thread may have been faster with a newer version.
            let is_newer = self
                .shown
                .get(&tile)
                .is_none_or(|shown| *shown < built.order);
            if let Some(meshes) = built.meshes
                && is_newer
            {
                self.shown.insert(tile, built.order);
                renderer.remove_mesh_batch(StaticMeshGroup::Buildings, batch(tile));
                for mesh in meshes {
                    renderer.add_batch_mesh(StaticMeshGroup::Buildings, batch(tile), mesh);
                }
            }
            if start.elapsed() >= UPLOAD_BUDGET {
                break;
            }
        }
    }
}

fn batch(tile: TileCoordinates) -> MeshBatch {
    MeshBatch {
        tile,
        is_detailed: true,
    }
}

/// Nothing comes, and the channel closes, if the preparation fails.
fn prepare(version: Version, old: Option<Arc<Prepared>>) -> mpsc::Receiver<Preparation> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        give_way();
        // The editor may be closed.
        let _ = sender.send(Preparation::new(version, old.as_deref()));
    });
    receiver
}

impl Preparation {
    fn new(version: Version, old: Option<&Prepared>) -> Self {
        let terrain_layers = &version.layers.terrain_layers;
        let old_buildings = old.filter(|old| {
            let old_layers = &old.version.layers.terrain_layers;
            are_same(&old.version.scenery.buildings, &version.scenery.buildings)
                && (Arc::ptr_eq(old_layers, terrain_layers)
                    || old_layers.repainted_tiles(terrain_layers).is_empty())
        });
        let buildings = match old_buildings {
            Some(old) => Arc::clone(&old.buildings),
            None => {
                let shown = terrain_layers.shown_buildings(&version.scenery.buildings);
                Arc::new(share_buildings(&shown))
            }
        };
        let points = match old.filter(|old| Arc::ptr_eq(&old.version.survey, &version.survey)) {
            Some(old) => Arc::clone(&old.track_points),
            None => {
                let mut points = PointsByTile::new();
                for point in track_points(&version.survey.track) {
                    let tile = TileCoordinates::containing(DVec2::new(point.x, point.z));
                    points.entry(tile).or_default().push(point);
                }
                Arc::new(points)
            }
        };
        let prepared = Prepared {
            version,
            buildings,
            track_points: points,
        };
        let changed = match old {
            Some(old) => prepared.changed_since(old),
            None => prepared.buildings.keys().copied().collect(),
        };
        Self { prepared, changed }
    }
}

impl Prepared {
    /// Tiles whose meshes can differ, among those that have or had buildings.
    fn changed_since(&self, old: &Self) -> BTreeSet<TileCoordinates> {
        let all_tiles = || old.buildings.keys().chain(self.buildings.keys()).copied();
        if old.version.layers_revision != self.version.layers_revision {
            return all_tiles().collect();
        }
        // These also change their neighbours: shared walls, and the track close to them.
        let mut spreading = BTreeSet::new();
        if !Arc::ptr_eq(&old.buildings, &self.buildings) {
            let is_changed = |tile: &TileCoordinates| {
                let list = |all: &BuildingsByTile| all.get(tile).cloned().unwrap_or_default();
                !are_same(&list(&old.buildings), &list(&self.buildings))
            };
            spreading.extend(all_tiles().filter(is_changed));
        }
        // shortcut: far from any track, the height of the rails is only used where the ground is
        // unknown, and a change of the track does not update it there.
        if !Arc::ptr_eq(&old.track_points, &self.track_points) {
            let tiles = old.track_points.keys().chain(self.track_points.keys());
            spreading.extend(
                tiles
                    .filter(|tile| old.track_points.get(tile) != self.track_points.get(tile))
                    .copied(),
            );
        }
        let mut changed: BTreeSet<TileCoordinates> =
            spreading.into_iter().flat_map(around).collect();
        let old_layers = &old.version.layers.terrain_layers;
        let new_layers = &self.version.layers.terrain_layers;
        if !Arc::ptr_eq(old_layers, new_layers) {
            changed.extend(old_layers.reshaped_tiles(new_layers));
        }
        changed
            .retain(|tile| old.buildings.contains_key(tile) || self.buildings.contains_key(tile));
        changed
    }

    /// Those of the tile and of its neighbours, or else the nearest one.
    fn track_points_near(&self, tile: TileCoordinates) -> Vec<DVec3> {
        let near: Vec<DVec3> = around(tile)
            .filter_map(|neighbour| self.track_points.get(&neighbour))
            .flatten()
            .copied()
            .collect();
        if !near.is_empty() {
            return near;
        }
        let middle = tile.corner() + TILE_SIZE / 2.0;
        let distance = |point: &DVec3| middle.distance_squared(DVec2::new(point.x, point.z));
        let nearest = self
            .track_points
            .values()
            .flatten()
            .min_by(|first, second| distance(first).total_cmp(&distance(second)));
        nearest.copied().into_iter().collect()
    }

    fn build(&self, tile: TileCoordinates) -> Vec<PreparedMesh> {
        let (buildings, drawn_count) = buildings_around(&self.buildings, tile);
        let layers = &self.version.layers;
        build_some_buildings(
            &buildings,
            drawn_count,
            &self.track_points_near(tile),
            true,
            |east, north| layers.ground_height(DVec2::new(east, north)),
        )
        .into_iter()
        .filter_map(PreparedMesh::new)
        .collect()
    }
}

/// The tile and its 8 neighbours.
fn around(tile: TileCoordinates) -> impl Iterator<Item = TileCoordinates> {
    (-1..=1).flat_map(move |south| {
        (-1..=1).map(move |east| TileCoordinates {
            east: tile.east + east,
            south: tile.south + south,
        })
    })
}

struct BuiltTile {
    tile: TileCoordinates,
    order: u64,
    /// Nothing when its thread failed.
    meshes: Option<Vec<PreparedMesh>>,
}

/// Threads stop by themselves when this is dropped.
struct Workers {
    queue: Arc<Queue>,
    results: mpsc::Receiver<BuiltTile>,
}

struct Queue {
    waiting: Mutex<Waiting>,
    has_jobs: Condvar,
}

struct Waiting {
    jobs: BTreeMap<TileCoordinates, (u64, Arc<Prepared>)>,
    /// As x and z in the world.
    focus: DVec2,
    is_closed: bool,
}

impl Queue {
    fn lock(&self) -> MutexGuard<'_, Waiting> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for the nearest job. Nothing once the queue is closed.
    fn take(&self) -> Option<(TileCoordinates, u64, Arc<Prepared>)> {
        let mut waiting = self.lock();
        loop {
            if waiting.is_closed {
                return None;
            }
            let focus = waiting.focus;
            let nearest = waiting.jobs.keys().copied().min_by(|first, second| {
                first
                    .distance_to(focus)
                    .total_cmp(&second.distance_to(focus))
            });
            if let Some(tile) = nearest
                && let Some((order, prepared)) = waiting.jobs.remove(&tile)
            {
                return Some((tile, order, prepared));
            }
            waiting = self
                .has_jobs
                .wait(waiting)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

impl Workers {
    fn start(focus: DVec2) -> Self {
        let queue = Arc::new(Queue {
            waiting: Mutex::new(Waiting {
                jobs: BTreeMap::new(),
                focus,
                is_closed: false,
            }),
            has_jobs: Condvar::new(),
        });
        let (sender, results) = mpsc::channel();
        for _ in 0..loading_thread_count() {
            let (queue, sender) = (Arc::clone(&queue), sender.clone());
            thread::spawn(move || {
                give_way();
                while let Some((tile, order, prepared)) = queue.take() {
                    let meshes =
                        panic::catch_unwind(AssertUnwindSafe(|| prepared.build(tile))).ok();
                    if meshes.is_none() {
                        log::error!(
                            "the buildings of tile {} {} are not up to date",
                            tile.east,
                            tile.south
                        );
                    }
                    let built = BuiltTile {
                        tile,
                        order,
                        meshes,
                    };
                    if sender.send(built).is_err() {
                        break;
                    }
                }
            });
        }
        Self { queue, results }
    }
}

impl Drop for Workers {
    fn drop(&mut self) {
        let mut waiting = self.queue.lock();
        waiting.is_closed = true;
        waiting.jobs.clear();
        drop(waiting);
        self.queue.has_jobs.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use railer_sim::format::scenery::SceneryId;

    use super::super::test_support::sample_content;
    use super::*;

    fn building(id: u32, east: f64) -> Arc<GeneratedBuilding> {
        Arc::new(GeneratedBuilding {
            id: SceneryId(id),
            footprint: vec![[east, 0.0], [east + 10.0, 0.0], [east + 10.0, -10.0]],
            holes: Vec::new(),
            height: 6.0,
            usage: None,
            source: None,
            is_edited: false,
        })
    }

    #[test]
    fn only_the_tiles_around_a_change_are_built_again() {
        let content = sample_content("Test");
        let version_of = |buildings: Vec<Arc<GeneratedBuilding>>| {
            let mut scenery = content.scenery.as_ref().clone();
            scenery.buildings = buildings.into();
            Version {
                scenery: Arc::new(scenery),
                layers: Layers::default(),
                survey: Arc::new(Survey::new(&content.track).unwrap()),
                layers_revision: 0,
            }
        };
        let (near, far) = (building(1, 0.0), building(2, 50_000.0));
        let version = version_of(vec![Arc::clone(&near), far]);
        let first = Preparation::new(version.clone(), None);
        assert_eq!(first.changed.len(), 2);

        let same = Preparation::new(version, Some(&first.prepared));
        assert!(same.changed.is_empty());

        let edited = version_of(vec![near, building(2, 50_010.0)]);
        let second = Preparation::new(edited, Some(&first.prepared));
        let tile = TileCoordinates::containing(DVec2::new(50_000.0, 0.0));
        assert_eq!(second.changed, BTreeSet::from([tile]));
    }
}
