//! The part of a network that is simulated, around the player. It changes while the trains run: the next
//! one is made on another thread, then takes the place of the present one between two steps.
//!
//! What leaves it is kept as it was: its standing trains sleep, and its switches stay as they were left.
//! An area goes much further than what a train can see or hold, so a train runs the same as on the
//! whole track.

use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::ensure;

use crate::format::signalling::SignallingFile;
use crate::format::track::SegmentId;
use crate::level_crossing::LevelCrossing;
use crate::signals::Signalling;
use crate::track::Track;
use crate::train::Train;
use crate::world::World;

pub struct Area {
    track: Arc<Track>,
    signalling: Signalling,
    level_crossings: Vec<LevelCrossing>,
}

impl Area {
    /// Slow. Any thread can do it. With the rules of the present area, whether the player sets its
    /// switches, and the crossings of this one.
    pub fn new(
        track: Arc<Track>,
        rules: Option<SignallingFile>,
        is_by_hand: bool,
        level_crossings: Vec<LevelCrossing>,
    ) -> Self {
        let mut signalling = Signalling::new(&track, rules);
        if is_by_hand {
            signalling.set_by_hand(&track);
        }
        Self {
            signalling,
            track,
            level_crossings,
        }
    }
}

impl World {
    /// Between two steps. Refused when a train with a driver would leave the area, or while a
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
            mut level_crossings,
        } = area;
        for (id, train) in &self.trains {
            ensure!(
                !train.has_driver() || is_inside(train, &track),
                "train {} is not in the next area",
                id.0
            );
        }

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

        let falling_asleep: Vec<_> = self
            .trains
            .iter()
            .filter(|(_, train)| !is_inside(train, &track))
            .map(|(&id, _)| id)
            .collect();
        for id in falling_asleep {
            if let Some(train) = self.trains.remove(&id) {
                self.sleeping_trains.insert(id, train);
            }
        }
        let (waking, sleeping): (BTreeMap<_, _>, _) = std::mem::take(&mut self.sleeping_trains)
            .into_iter()
            .partition(|(_, train)| is_inside(train, &track));
        self.trains.extend(waking);
        self.sleeping_trains = sleeping;

        let mut saved = self.signalling.save();
        if let Some(saved) = &mut saved {
            saved.keep_trains(|id| self.trains.contains_key(&id));
            saved.add_switches(&self.far_switches);
            self.far_switches = saved.switches_out_of(&track);
        }
        signalling.restore(&track, saved)?;
        self.signalling = signalling;
        self.track = track;
        // The paths of the trains may now go further.
        self.followed_switch_changes = None;
        Ok(())
    }
}

/// Whether the whole path of a train is on this track.
fn is_inside(train: &Train, track: &Track) -> bool {
    let is_known = |segment: SegmentId| track.segment(segment).is_some();
    train
        .travel_path()
        .segments()
        .all(|run| is_known(run.segment))
}
