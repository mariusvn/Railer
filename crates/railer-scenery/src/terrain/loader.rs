//! Loads terrain tiles on several threads, the nearest ones first.

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;

use anyhow::anyhow;
use glam::DVec2;
use railer_sim::format::roads::RoadsFile;

use super::{GroundTrack, LoadedTile, TILE_SIZE, TerrainLayers, TerrainSource, TileCoordinates};
use crate::processor_cores::{give_way, loading_thread_count};

/// What tiles are computed from.
#[derive(Clone)]
struct Ground {
    /// Grows with each change.
    number: u64,
    source: Arc<TerrainSource>,
    track: Arc<GroundTrack>,
    layers: Arc<TerrainLayers>,
}

struct Orders {
    /// Nearest first.
    waiting: Vec<TileCoordinates>,
    /// By a thread. A tile is never computed by two at once.
    taken: BTreeSet<TileCoordinates>,
    ground: Ground,
    is_closed: bool,
}

impl Orders {
    fn next(&self) -> Option<usize> {
        self.waiting
            .iter()
            .position(|tile| !self.taken.contains(tile))
    }
}

struct SharedOrders {
    orders: Mutex<Orders>,
    changed: Condvar,
}

impl SharedOrders {
    fn lock(&self) -> MutexGuard<'_, Orders> {
        self.orders.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for a tile to compute. Nothing once the loader is dropped.
    fn take(&self) -> Option<(TileCoordinates, Ground)> {
        let mut orders = self
            .changed
            .wait_while(self.lock(), |orders| {
                !orders.is_closed && orders.next().is_none()
            })
            .unwrap_or_else(PoisonError::into_inner);
        if orders.is_closed {
            return None;
        }
        let index = orders.next()?;
        let tile = orders.waiting.remove(index);
        orders.taken.insert(tile);
        Some((tile, orders.ground.clone()))
    }

    fn give_back(&self, tile: TileCoordinates) {
        self.lock().taken.remove(&tile);
        self.changed.notify_all();
    }
}

struct Loaded {
    tile: TileCoordinates,
    /// Of the ground it was computed from.
    number: u64,
    result: anyhow::Result<LoadedTile>,
}

#[derive(Default)]
struct Missing {
    /// The number of the oldest ground that is up to date for this tile.
    required: u64,
    /// The number of the ground of the last version received.
    received: u64,
}

fn open_source(
    directory: &Path,
    track: &GroundTrack,
    roads: Option<&RoadsFile>,
) -> anyhow::Result<TerrainSource> {
    let mut source = TerrainSource::open(directory.to_owned(), track)?;
    if let Some(roads) = roads {
        source.add_roads(roads);
    }
    Ok(source)
}

/// Its threads stop by themselves once it is dropped.
pub struct TerrainLoader {
    directory: PathBuf,
    /// Those written by hand.
    roads: Option<RoadsFile>,
    shared: Arc<SharedOrders>,
    loaded: mpsc::Receiver<Loaded>,
    /// Tiles asked for whose up to date version has not come yet.
    missing: BTreeMap<TileCoordinates, Missing>,
}

impl Drop for TerrainLoader {
    fn drop(&mut self) {
        self.shared.lock().is_closed = true;
        self.shared.changed.notify_all();
    }
}

impl TerrainLoader {
    /// Loads nothing until `request`.
    pub fn new(
        directory: PathBuf,
        track: Arc<GroundTrack>,
        layers: Arc<TerrainLayers>,
        roads: Option<RoadsFile>,
    ) -> anyhow::Result<Self> {
        let source = Arc::new(open_source(&directory, &track, roads.as_ref())?);
        let shared = Arc::new(SharedOrders {
            orders: Mutex::new(Orders {
                waiting: Vec::new(),
                taken: BTreeSet::new(),
                ground: Ground {
                    number: 1,
                    source,
                    track,
                    layers,
                },
                is_closed: false,
            }),
            changed: Condvar::new(),
        });
        let thread_count = loading_thread_count();
        // Tiles take tens of megabytes: the threads wait for those that are ready to be taken.
        let (sender, loaded) = mpsc::sync_channel(thread_count);
        for _ in 0..thread_count {
            let (shared, sender) = (Arc::clone(&shared), sender.clone());
            thread::spawn(move || {
                give_way();
                while let Some((tile, ground)) = shared.take() {
                    // The editor would wait forever for a tile whose thread is gone.
                    let result = panic::catch_unwind(AssertUnwindSafe(|| {
                        ground.source.load(tile, &ground.track, &ground.layers)
                    }))
                    .unwrap_or_else(|_| Err(anyhow!("its preparation stopped")));
                    shared.give_back(tile);
                    let number = ground.number;
                    if sender
                        .send(Loaded {
                            tile,
                            number,
                            result,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            });
        }
        Ok(Self {
            directory,
            roads,
            shared,
            loaded,
            missing: BTreeMap::new(),
        })
    }

    /// Of the last ground asked for.
    pub fn source(&self) -> Arc<TerrainSource> {
        Arc::clone(&self.shared.lock().ground.source)
    }

    /// Every tile of the terrain of the route.
    pub fn tiles(&self) -> Vec<TileCoordinates> {
        let source = Arc::clone(&self.shared.lock().ground.source);
        source.tiles().collect()
    }

    /// Only computes again the tiles of `changed`, from `GroundTrack::changed_tiles`,
    /// `TerrainLayers::reshaped_tiles` and `TerrainLayers::repainted_tiles`.
    pub fn change_ground(
        &mut self,
        track: Arc<GroundTrack>,
        layers: Arc<TerrainLayers>,
        mut changed: BTreeSet<TileCoordinates>,
        viewer: DVec2,
    ) -> anyhow::Result<()> {
        let source = Arc::clone(&self.shared.lock().ground.source);
        // Reading the list of tiles again takes too long during a drag.
        let source = if source.is_flat() && !changed.is_empty() {
            let source = Arc::new(open_source(&self.directory, &track, self.roads.as_ref())?);
            let existing: BTreeSet<TileCoordinates> = source.tiles().collect();
            changed.retain(|tile| existing.contains(tile));
            self.keep_only(&existing);
            source
        } else {
            source
        };
        {
            let mut orders = self.shared.lock();
            orders.ground = Ground {
                number: orders.ground.number + 1,
                source,
                track,
                layers,
            };
        }
        self.request(changed, viewer);
        Ok(())
    }

    /// Loads these tiles, again for those already loaded. All that wait are sorted from `viewer`.
    pub fn request(&mut self, tiles: impl IntoIterator<Item = TileCoordinates>, viewer: DVec2) {
        let mut orders = self.shared.lock();
        let number = orders.ground.number;
        let mut waiting: BTreeSet<TileCoordinates> = orders.waiting.drain(..).collect();
        for tile in tiles {
            self.missing.entry(tile).or_default().required = number;
            waiting.insert(tile);
        }
        orders.waiting = waiting.into_iter().collect();
        orders.waiting.sort_by(|first, second| {
            let distance =
                |tile: &TileCoordinates| (tile.corner() + TILE_SIZE / 2.0).distance_squared(viewer);
            distance(first).total_cmp(&distance(second))
        });
        drop(orders);
        self.shared.changed.notify_all();
    }

    /// Gives up on the other tiles.
    pub fn keep_only(&mut self, tiles: &BTreeSet<TileCoordinates>) {
        self.missing.retain(|tile, _| tiles.contains(tile));
        self.shared
            .lock()
            .waiting
            .retain(|tile| tiles.contains(tile));
    }

    /// The tiles ready since the last call, at most `largest_count`, without waiting. One that changed
    /// while it was computed is given too, and again later: a drag would otherwise show nothing.
    pub fn take_ready(&mut self, largest_count: usize) -> Vec<LoadedTile> {
        let mut ready = Vec::new();
        while ready.len() < largest_count
            && let Ok(loaded) = self.loaded.try_recv()
        {
            // Given up, or a newer version came first.
            let Some(missing) = self.missing.get_mut(&loaded.tile) else {
                continue;
            };
            if loaded.number < missing.received {
                continue;
            }
            missing.received = loaded.number;
            if loaded.number >= missing.required {
                self.missing.remove(&loaded.tile);
            }
            match loaded.result {
                Ok(tile) => ready.push(tile),
                Err(error) => log::error!("a terrain tile is missing: {error:#}"),
            }
        }
        ready
    }

    pub fn is_loading(&self) -> bool {
        !self.missing.is_empty()
    }

    /// Whether a new version of this tile is on its way.
    pub fn is_expected(&self, tile: TileCoordinates) -> bool {
        self.missing.contains_key(&tile)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::terrain::test_support::test_route;

    fn loaded_tiles(loader: &mut TerrainLoader) -> Vec<TileCoordinates> {
        let mut tiles = Vec::new();
        while loader.is_loading() {
            let ready = loader.take_ready(usize::MAX);
            tiles.extend(ready.iter().map(|tile| tile.displayed.coordinates));
            thread::sleep(Duration::from_millis(1));
        }
        tiles.sort();
        tiles
    }

    #[test]
    fn only_the_tiles_asked_for_are_loaded() {
        let (_, _, track) = test_route();
        let track = Arc::new(track);
        let layers = Arc::new(TerrainLayers::default());
        let directory = PathBuf::from("no_terrain_here");
        let mut loader =
            TerrainLoader::new(directory, Arc::clone(&track), Arc::clone(&layers), None).unwrap();
        assert!(!loader.is_loading());

        let mut asked = loader.tiles();
        asked.truncate(3);
        loader.request(asked.clone(), DVec2::ZERO);
        assert_eq!(loaded_tiles(&mut loader), asked);

        let changed = BTreeSet::from([asked[0]]);
        loader
            .change_ground(track, layers, changed, DVec2::ZERO)
            .unwrap();
        assert_eq!(loaded_tiles(&mut loader), asked[..1]);
    }
}
