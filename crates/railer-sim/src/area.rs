//! The part of a network that is simulated, around the player. It changes while the trains run: the next
//! one is made on another thread, then takes the place of the present one between two steps.
//!
//! What leaves it is kept as it was: its standing trains sleep, and its switches stay as they were left.
//! An area goes much further than what a train can see or hold, so a train runs the same as on the
//! whole track.

use std::sync::Arc;

use anyhow::ensure;

use crate::format::signalling::SignallingFile;
use crate::level_crossing::LevelCrossing;
use crate::signals::{SavedInterlocking, Signalling};
use crate::track::{Path, Track};
use crate::train::{Train, TrainId};
use crate::world::World;

pub struct Area {
    track: Arc<Track>,
    signalling: Signalling,
}

impl Area {
    /// Slow. Any thread can do it. With the rules of the present area, and whether the player sets its
    /// switches.
    pub fn new(track: Arc<Track>, rules: Option<SignallingFile>, is_by_hand: bool) -> Self {
        let mut signalling = Signalling::new(&track, rules);
        if is_by_hand {
            signalling.set_by_hand(&track);
        }
        Self { signalling, track }
    }
}

impl World {
    /// Between two steps. Its level crossings come from the scenery: see `replace_level_crossings`. Refused when a train with a driver would leave the area, or while a
    /// dispatcher orders the trains.
    // shortcut: no dispatcher, which needs the same sections from one area to the next. See the free
    // drive in the roadmap of the network.
    pub fn change_area(&mut self, area: Area) -> anyhow::Result<()> {
        ensure!(
            !self.signalling.is_dispatching(),
            "the area cannot change under a dispatcher"
        );
        let Area {
            track,
            mut signalling,
        } = area;
        for (id, train) in &self.trains {
            ensure!(
                !train.has_driver() || is_inside(train, &track),
                "train {} is not in the next area",
                id.0
            );
        }

        self.sort_trains(&track);
        let mut saved = self.signalling.save();
        if let Some(saved) = &mut saved {
            self.sort_signalling(saved, &track);
        }
        signalling.restore(&track, saved)?;
        self.signalling = signalling;
        self.track = track;
        // The paths of the trains may now go further.
        self.followed_switch_changes = None;
        Ok(())
    }
}

/// The trains wherever they are, those that sleep included.
impl World {
    /// `track` is the area around the player, and `network` the whole, simplified.
    pub fn in_network(
        track: Arc<Track>,
        network: Arc<Track>,
        rules: Option<SignallingFile>,
    ) -> Self {
        let mut world = match rules {
            Some(rules) => Self::with_signalling(track, rules),
            None => Self::new(track),
        };
        world.network = network;
        world
    }

    /// Which trains are awake on this track.
    pub(crate) fn sort_trains(&mut self, track: &Track) {
        let trains = std::mem::take(&mut self.trains);
        let all = trains
            .into_iter()
            .chain(std::mem::take(&mut self.sleeping_trains));
        (self.trains, self.sleeping_trains) =
            all.partition(|(_, train): &(TrainId, Train)| is_inside(train, track));
    }

    /// What was saved on another area, made to fit this track, once its trains are sorted.
    pub(crate) fn sort_signalling(&mut self, saved: &mut SavedInterlocking, track: &Track) {
        saved.keep_trains(|id| self.trains.contains_key(&id));
        saved.add_switches(&self.far_switches);
        self.far_switches = saved.switches_out_of(track);
    }

    /// Before the next step after a change of area. Those that stay keep their lights and arms.
    pub fn replace_level_crossings(&mut self, mut level_crossings: Vec<LevelCrossing>) {
        for crossing in &mut level_crossings {
            let known = self
                .level_crossings
                .iter()
                .find(|old| old.id == crossing.id);
            if let Some(known) = known {
                crossing.restore(&known.save());
            }
        }
        self.level_crossings = level_crossings;
    }

    /// Whether there is more than the area.
    pub fn has_area(&self) -> bool {
        !Arc::ptr_eq(&self.track, &self.network)
    }

    pub fn every_train(&self) -> impl Iterator<Item = (TrainId, &Train)> {
        let trains = self.trains.iter().chain(&self.sleeping_trains);
        trains.map(|(&id, train)| (id, train))
    }

    pub fn train(&self, id: TrainId) -> Option<&Train> {
        self.trains
            .get(&id)
            .or_else(|| self.sleeping_trains.get(&id))
    }

    pub fn train_mut(&mut self, id: TrainId) -> Option<&mut Train> {
        self.trains
            .get_mut(&id)
            .or_else(|| self.sleeping_trains.get_mut(&id))
    }

    /// After its path has changed: it falls asleep out of the area, and wakes up in it.
    pub(crate) fn settle_train(&mut self, id: TrainId) {
        let Some(train) = self.train(id) else {
            return;
        };
        let is_awake = is_inside(train, &self.track);
        let (from, to) = if is_awake {
            (&mut self.sleeping_trains, &mut self.trains)
        } else {
            (&mut self.trains, &mut self.sleeping_trains)
        };
        if let Some(train) = from.remove(&id) {
            to.insert(id, train);
        }
    }
}

/// Whether the whole path of a train is on this track.
fn is_inside(train: &Train, track: &Track) -> bool {
    is_on(train.travel_path(), track)
}

pub(crate) fn is_on(path: &Path, track: &Track) -> bool {
    path.segments()
        .all(|run| track.segment(run.segment).is_some())
}
