//! The threads that prepare tiles or blocks of track, the most urgent ones first.

use std::collections::BTreeSet;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;

use anyhow::anyhow;

use railer_scenery::processor_cores::{give_way, loading_thread_count};
use railer_scenery::terrain::stay_on_one_core;

/// While driving. Each one prepares several tiles per second, and 400 km/h needs one every 3 seconds.
const DRIVING_THREADS: usize = 3;

/// Something to prepare.
pub trait Job: Copy + Send + 'static {
    type Key: Copy + Ord + Send;

    /// Two jobs with the same key are never done at the same time.
    fn key(&self) -> Self::Key;
}

struct Queue<J: Job> {
    /// The most urgent one is the last.
    requests: Vec<J>,
    /// Until `take_ready` returns them.
    in_progress: BTreeSet<J::Key>,
    active_count: usize,
    largest_active_count: usize,
    is_closed: bool,
}

struct SharedQueue<J: Job> {
    queue: Mutex<Queue<J>>,
    changed: Condvar,
}

/// Threads stop by themselves when this is dropped.
pub struct Workers<J: Job, P> {
    shared: Arc<SharedQueue<J>>,
    thread_count: usize,
    prepared: mpsc::Receiver<(J::Key, anyhow::Result<P>)>,
}

impl<J: Job> SharedQueue<J> {
    fn queue(&self) -> MutexGuard<'_, Queue<J>> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for something to do. Returns nothing once the queue is closed.
    fn next(&self) -> Option<J> {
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
        queue.in_progress.insert(request.key());
        Some(request)
    }

    fn finish(&self) {
        self.queue().active_count -= 1;
        self.changed.notify_all();
    }
}

impl<J: Job, P: Send + 'static> Workers<J, P> {
    pub fn start(prepare: impl Fn(J) -> anyhow::Result<P> + Send + Sync + 'static) -> Self {
        let prepare = Arc::new(prepare);
        let thread_count = loading_thread_count();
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
            let (shared, prepare, sender) =
                (Arc::clone(&shared), Arc::clone(&prepare), sender.clone());
            thread::spawn(move || {
                give_way();
                stay_on_one_core();
                while let Some(request) = shared.next() {
                    // The game would wait forever for something whose thread is gone.
                    let prepared = panic::catch_unwind(AssertUnwindSafe(|| prepare(request)))
                        .unwrap_or_else(|_| Err(anyhow!("its preparation stopped")));
                    shared.finish();
                    if sender.send((request.key(), prepared)).is_err() {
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
        let count = if is_hurried {
            self.thread_count
        } else {
            DRIVING_THREADS
        };
        let known_count = &mut self.shared.queue().largest_active_count;
        if std::mem::replace(known_count, count) != count {
            self.shared.changed.notify_all();
        }
    }

    /// Replaces the requests that no thread has started. Those in progress are left out. The first
    /// one is the most urgent.
    pub fn request(&self, mut requests: Vec<J>) {
        requests.reverse();
        let mut queue = self.shared.queue();
        requests.retain(|request| !queue.in_progress.contains(&request.key()));
        queue.requests = requests;
        drop(queue);
        self.shared.changed.notify_all();
    }

    /// Waiting and in progress.
    pub fn waiting_count(&self) -> usize {
        let queue = self.shared.queue();
        queue.requests.len() + queue.in_progress.len()
    }

    pub fn take_ready(&self) -> Option<(J::Key, anyhow::Result<P>)> {
        let (key, prepared) = self.prepared.try_recv().ok()?;
        self.shared.queue().in_progress.remove(&key);
        Some((key, prepared))
    }
}

impl<J: Job, P> Drop for Workers<J, P> {
    fn drop(&mut self) {
        self.shared.queue().is_closed = true;
        self.shared.changed.notify_all();
    }
}
