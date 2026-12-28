//! Loads terrain tiles on several threads, the nearest ones first.

use std::collections::{BTreeSet, VecDeque};
use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread;

use anyhow::anyhow;
use glam::DVec2;

use super::{GroundTrack, LoadedTile, TILE_SIZE, TerrainSource, TileCoordinates};
use crate::processor_cores::{give_way, loading_thread_count};

/// Threads stop by themselves once the queue is empty, which dropping the job makes happen.
struct Job {
    queue: Arc<Mutex<VecDeque<TileCoordinates>>>,
    tiles: mpsc::Receiver<anyhow::Result<LoadedTile>>,
    expected_count: usize,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }
}

pub struct TerrainLoader {
    directory: PathBuf,
    track: Arc<GroundTrack>,
    source: Arc<TerrainSource>,
    /// Tiles asked for and not received yet. A change of the track may ask for them again.
    missing: BTreeSet<TileCoordinates>,
    job: Option<Job>,
}

impl TerrainLoader {
    /// Starts loading the whole terrain.
    pub fn new(directory: PathBuf, track: Arc<GroundTrack>, viewer: DVec2) -> anyhow::Result<Self> {
        let source = TerrainSource::open(directory.clone(), &track)?;
        let mut loader = Self {
            directory,
            track,
            missing: source.tiles().collect(),
            source: Arc::new(source),
            job: None,
        };
        loader.start(viewer);
        Ok(loader)
    }

    /// Only computes again the tiles that the change touches, from `GroundTrack::changed_tiles`.
    pub fn change_track(
        &mut self,
        track: Arc<GroundTrack>,
        changed: BTreeSet<TileCoordinates>,
        viewer: DVec2,
    ) -> anyhow::Result<()> {
        self.track = track;
        if changed.is_empty() {
            return Ok(());
        }
        // Reading the list of tiles again takes too long during a drag.
        if self.source.is_flat() {
            let source = TerrainSource::open(self.directory.clone(), &self.track)?;
            self.source = Arc::new(source);
        }
        self.missing.extend(changed);
        let existing: BTreeSet<TileCoordinates> = self.source.tiles().collect();
        self.missing.retain(|tile| existing.contains(tile));
        self.start(viewer);
        Ok(())
    }

    /// Loads these tiles again.
    pub fn request(&mut self, tiles: Vec<TileCoordinates>, viewer: DVec2) {
        self.missing.extend(tiles);
        self.start(viewer);
    }

    fn start(&mut self, viewer: DVec2) {
        let mut tiles: Vec<TileCoordinates> = self.missing.iter().copied().collect();
        tiles.sort_by(|first, second| {
            let distance =
                |tile: &TileCoordinates| (tile.corner() + TILE_SIZE / 2.0).distance_squared(viewer);
            distance(first).total_cmp(&distance(second))
        });
        let expected_count = tiles.len();
        let queue = Arc::new(Mutex::new(VecDeque::from(tiles)));
        let thread_count = loading_thread_count().min(expected_count);
        // Tiles take tens of megabytes: the threads wait for those that are ready to be taken.
        let (sender, receiver) = mpsc::sync_channel(thread_count);
        for _ in 0..thread_count {
            let (queue, source, track, sender) = (
                Arc::clone(&queue),
                Arc::clone(&self.source),
                Arc::clone(&self.track),
                sender.clone(),
            );
            thread::spawn(move || {
                give_way();
                loop {
                    let next = queue
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .pop_front();
                    let Some(tile) = next else { break };
                    // The editor would wait forever for a tile whose thread is gone.
                    let loaded =
                        panic::catch_unwind(AssertUnwindSafe(|| source.load(tile, &track)))
                            .unwrap_or_else(|_| Err(anyhow!("its preparation stopped")));
                    if sender.send(loaded).is_err() {
                        break;
                    }
                }
            });
        }
        self.job = Some(Job {
            queue,
            tiles: receiver,
            expected_count,
        });
    }

    /// The tiles ready since the last call, at most `largest_count`, without waiting.
    pub fn take_ready(&mut self, largest_count: usize) -> Vec<LoadedTile> {
        let Some(job) = &mut self.job else {
            return Vec::new();
        };
        let mut ready = Vec::new();
        while ready.len() < largest_count
            && let Ok(result) = job.tiles.try_recv()
        {
            job.expected_count -= 1;
            match result {
                Ok(tile) => ready.push(tile),
                Err(error) => log::error!("a terrain tile is missing: {error:#}"),
            }
        }
        if job.expected_count == 0 {
            self.job = None;
        }
        for tile in &ready {
            self.missing.remove(&tile.displayed.coordinates);
        }
        ready
    }

    pub fn is_loading(&self) -> bool {
        self.job.is_some()
    }

    /// Whether a new version of this tile is on its way.
    pub fn is_expected(&self, tile: TileCoordinates) -> bool {
        self.is_loading() && self.missing.contains(&tile)
    }
}
