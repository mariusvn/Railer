//! Loads terrain tiles on several threads, the nearest ones first.

use std::collections::{BTreeSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread;

use glam::DVec2;

use super::{GroundTrack, LoadedTile, TILE_SIZE, TerrainSource, TileCoordinates};
use crate::background_thread::give_way;

/// Leaves room for the simulation, the sound and the images.
const SPARE_THREADS: usize = 4;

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
    pub fn new(directory: PathBuf, track: GroundTrack, viewer: DVec2) -> anyhow::Result<Self> {
        let source = TerrainSource::open(directory.clone(), &track)?;
        let mut loader = Self {
            directory,
            track: Arc::new(track),
            missing: source.tiles().collect(),
            source: Arc::new(source),
            job: None,
        };
        loader.start(viewer);
        Ok(loader)
    }

    /// Only computes again the tiles that the change touches.
    pub fn change_track(&mut self, track: GroundTrack, viewer: DVec2) -> anyhow::Result<()> {
        let changed = self.track.changed_tiles(&track);
        self.track = Arc::new(track);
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
        let (sender, receiver) = mpsc::channel();
        let thread_count = thread::available_parallelism()
            .map_or(1, |count| count.get().saturating_sub(SPARE_THREADS).max(1))
            .min(expected_count);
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
                    if sender.send(source.load(tile, &track)).is_err() {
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
}
