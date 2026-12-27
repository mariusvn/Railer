//! The threads that prepare tiles, the most urgent ones first.

use std::collections::BTreeSet;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;

use anyhow::anyhow;

use super::tile::{TileRequest, TileSource, TileVersion};
use crate::background_thread::give_way;
use crate::terrain::{TileCoordinates, stay_on_one_core};

/// Leaves room for the simulation, the sound and the images.
const SPARE_THREADS: usize = 4;
/// While driving. Each one prepares several tiles per second, and 400 km/h needs one every 3 seconds.
const DRIVING_THREADS: usize = 3;

pub struct PreparedTile {
    pub tile: TileCoordinates,
    pub versions: anyhow::Result<Vec<TileVersion>>,
}

struct Queue {
    /// The most urgent one is the last.
    requests: Vec<TileRequest>,
    /// Until `take_ready` returns them.
    in_progress: BTreeSet<TileCoordinates>,
    active_count: usize,
    largest_active_count: usize,
    is_closed: bool,
}

struct SharedQueue {
    queue: Mutex<Queue>,
    changed: Condvar,
}

/// Threads stop by themselves when this is dropped.
pub struct Workers {
    shared: Arc<SharedQueue>,
    thread_count: usize,
    prepared: mpsc::Receiver<PreparedTile>,
}

impl SharedQueue {
    fn queue(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for something to do. Returns nothing once the queue is closed.
    fn next(&self) -> Option<TileRequest> {
        let mut queue = self
            .changed
            .wait_while(self.queue(), |queue| {
                let is_idle =
                    queue.requests.is_empty() || queue.active_count >= queue.largest_active_count;
                is_idle && !queue.is_closed
            })
            .unwrap_or_else(PoisonError::into_inner);
        if queue.is_closed {
            return None;
        }
        let request = queue.requests.pop()?;
        queue.active_count += 1;
        queue.in_progress.insert(request.tile);
        Some(request)
    }

    fn finish(&self) {
        self.queue().active_count -= 1;
        self.changed.notify_all();
    }
}

impl Workers {
    pub fn start(source: &Arc<TileSource>) -> Self {
        let thread_count = thread::available_parallelism()
            .map_or(1, |count| count.get().saturating_sub(SPARE_THREADS).max(1));
        let shared = Arc::new(SharedQueue {
            queue: Mutex::new(Queue {
                requests: Vec::new(),
                in_progress: BTreeSet::new(),
                active_count: 0,
                largest_active_count: DRIVING_THREADS,
                is_closed: false,
            }),
            changed: Condvar::new(),
        });
        let (sender, prepared) = mpsc::channel();
        for _ in 0..thread_count {
            let (shared, source, sender) =
                (Arc::clone(&shared), Arc::clone(source), sender.clone());
            thread::spawn(move || {
                give_way();
                stay_on_one_core();
                while let Some(request) = shared.next() {
                    // The game would wait forever for a tile whose thread is gone.
                    let versions =
                        panic::catch_unwind(AssertUnwindSafe(|| source.prepare(request)))
                            .unwrap_or_else(|_| Err(anyhow!("its preparation stopped")));
                    shared.finish();
                    let prepared = PreparedTile {
                        tile: request.tile,
                        versions,
                    };
                    if sender.send(prepared).is_err() {
                        break;
                    }
                }
            });
        }
        Self {
            shared,
            thread_count,
            prepared,
        }
    }

    /// All the threads work while the game waits for them, and only a few behind it.
    pub fn set_hurried(&self, is_hurried: bool) {
        self.shared.queue().largest_active_count = if is_hurried {
            self.thread_count
        } else {
            DRIVING_THREADS
        };
        self.shared.changed.notify_all();
    }

    /// Replaces the requests that no thread has started. Those in progress are left out. The first
    /// one is the most urgent.
    pub fn request(&self, mut requests: Vec<TileRequest>) {
        requests.reverse();
        let mut queue = self.shared.queue();
        requests.retain(|request| !queue.in_progress.contains(&request.tile));
        queue.requests = requests;
        drop(queue);
        self.shared.changed.notify_all();
    }

    /// Waiting and in progress.
    pub fn waiting_count(&self) -> usize {
        let queue = self.shared.queue();
        queue.requests.len() + queue.in_progress.len()
    }

    pub fn take_ready(&self) -> Option<PreparedTile> {
        let prepared = self.prepared.try_recv().ok()?;
        self.shared.queue().in_progress.remove(&prepared.tile);
        Some(prepared)
    }
}

impl Drop for Workers {
    fn drop(&mut self) {
        self.shared.queue().is_closed = true;
        self.shared.changed.notify_all();
    }
}
