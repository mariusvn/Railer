//! The order in which the trains are due on each section.

use crate::signals::sections::Branch;
use crate::train::TrainId;
use serde::{Deserialize, Serialize};

/// Kept between two trains that follow one another on the same way.
pub(super) const HEADWAY_SECONDS: f64 = 20.0;

/// The stay of a train on a section, in seconds of the world clock.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct Slot {
    pub train: TrainId,
    /// In `FollowedTrain::sections`.
    pub index: usize,
    pub branch: Option<Branch>,
    pub is_forward: bool,
    /// In the first block of its route.
    pub is_exclusive: bool,
    pub lock_seconds: f64,
    /// The front enters.
    pub pass_seconds: f64,
    /// The rear has left. Infinite where the train stays.
    pub release_seconds: f64,
    /// Held by the interlocking now.
    pub is_held: bool,
}

/// Whether the first train may have the section before the second one.
pub fn is_before(first: &Slot, second: &Slot) -> bool {
    if first.release_seconds.is_infinite() {
        return false;
    }
    let is_same_way = first.is_forward == second.is_forward && first.branch == second.branch;
    if is_same_way && !second.is_exclusive {
        first.lock_seconds <= second.lock_seconds
            && first.pass_seconds + HEADWAY_SECONDS <= second.pass_seconds
            && first.release_seconds + HEADWAY_SECONDS <= second.release_seconds
    } else {
        first.release_seconds <= second.lock_seconds
    }
}

#[derive(Clone, Deserialize, Serialize)]
pub struct SectionQueues {
    /// Per section, in the order of the trains.
    queues: Vec<Vec<Slot>>,
}

impl SectionQueues {
    pub fn new(section_count: usize) -> Self {
        Self {
            queues: vec![Vec::new(); section_count],
        }
    }

    pub fn section_count(&self) -> usize {
        self.queues.len()
    }

    pub fn queue(&self, section: usize) -> &[Slot] {
        &self.queues[section]
    }

    pub fn drop_train(&mut self, id: TrainId) {
        for queue in &mut self.queues {
            queue.retain(|slot| slot.train != id);
        }
    }

    /// Each slot comes with its section.
    pub fn replace_train(&mut self, id: TrainId, slots: Vec<(usize, Slot)>) {
        self.drop_train(id);
        for (section, slot) in slots {
            let queue = &mut self.queues[section];
            let place = queue.partition_point(|other| {
                other
                    .lock_seconds
                    .total_cmp(&slot.lock_seconds)
                    .then(other.pass_seconds.total_cmp(&slot.pass_seconds))
                    .is_le()
            });
            queue.insert(place, slot);
        }
    }

    /// Changes its times, not its place in the order. Returns whether they moved.
    pub fn retime(&mut self, section: usize, slot: &Slot) -> bool {
        let Some(known) = self.queues[section]
            .iter_mut()
            .find(|known| known.train == slot.train && known.index == slot.index)
        else {
            return false;
        };
        let is_same = |a: f64, b: f64| a == b || (a - b).abs() < 0.01;
        let has_moved = !is_same(known.lock_seconds, slot.lock_seconds)
            || !is_same(known.pass_seconds, slot.pass_seconds)
            || !is_same(known.release_seconds, slot.release_seconds);
        *known = Slot {
            is_held: known.is_held,
            ..*slot
        };
        has_moved
    }

    /// From a copy of these queues made a moment ago: only for the slots still there, of the trains
    /// that still have the same run.
    pub fn take_times(&mut self, copy: &Self, has_same_run: impl Fn(TrainId) -> bool) {
        for (queue, copied) in self.queues.iter_mut().zip(&copy.queues) {
            for slot in queue.iter_mut().filter(|slot| has_same_run(slot.train)) {
                let known = copied
                    .iter()
                    .find(|known| known.train == slot.train && known.index == slot.index);
                if let Some(known) = known {
                    slot.lock_seconds = known.lock_seconds;
                    slot.pass_seconds = known.pass_seconds;
                    slot.release_seconds = known.release_seconds;
                }
            }
        }
    }

    /// For a train that is on the section without having waited for its turn.
    pub fn force_first(&mut self, section: usize, slot: Slot) {
        let queue = &mut self.queues[section];
        queue.retain(|known| known.train != slot.train || known.index != slot.index);
        let place = queue.partition_point(|known| known.is_held);
        queue.insert(place, slot);
    }

    /// The train does not leave what it holds.
    pub fn stay(&mut self, id: TrainId) {
        let slots = self.queues.iter_mut().flatten();
        for slot in slots.filter(|slot| slot.train == id && slot.is_held) {
            slot.release_seconds = f64::INFINITY;
        }
    }

    pub fn remove(&mut self, id: TrainId, section: usize, index: usize) {
        self.queues[section].retain(|slot| slot.train != id || slot.index != index);
    }

    /// Whether the train is in the queue for it.
    pub fn mark_held(&mut self, id: TrainId, section: usize, index: usize) -> bool {
        let slot = self.queues[section]
            .iter_mut()
            .find(|slot| slot.train == id && slot.index == index);
        let is_known = slot.is_some();
        if let Some(slot) = slot {
            slot.is_held = true;
        }
        is_known
    }
}
