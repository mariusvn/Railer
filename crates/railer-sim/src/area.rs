//! The part of a network that is simulated, around the player. It changes while the trains run: the next
//! one is made on another thread, then takes the place of the present one between two steps.
//!
//! What leaves it is kept as it was: its standing trains sleep, and its switches stay as they were left.
//! An area goes much further than what a train can see or hold, so a train runs the same as on the
//! whole track.

use std::sync::Arc;

use anyhow::{Context, ensure};

use crate::format::signalling::SignallingFile;
use crate::format::track::{NodeId, SegmentEnd};
use crate::level_crossing::LevelCrossing;
use crate::signals::{SavedInterlocking, Signalling, SwitchPosition, SwitchState};
use crate::track::{Path, Track, TrackPosition};
use crate::train::{Train, TrainId};
use crate::world::World;

/// Metres from the tip of a switch out of the area, within which a vehicle keeps it from moving.
const SWITCH_REACH: f64 = 40.0;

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

    /// How a switch is set, in the area or not. Missing when there is no such switch.
    pub fn switch_setting(&self, node: NodeId) -> Option<SwitchPosition> {
        if let Some(state) = self.signalling.switch_position(node) {
            return Some(state.position);
        }
        if let Some(state) = self.far_switches.get(&node) {
            return Some(state.position);
        }
        let mut switches = self.network.switches().iter();
        switches
            .any(|known| known.id == node)
            .then_some(SwitchPosition::Through)
    }

    /// Out of the area, where nothing moves.
    pub(crate) fn throw_far_switch(&mut self, node: NodeId) -> anyhow::Result<SwitchPosition> {
        let mut switches = self.network.switches().iter();
        let found = switches.find(|known| known.id == node);
        let ends = found
            .context("there is no such switch")?
            .kind
            .segment_ends();
        let is_occupied = self.sleeping_trains.values().any(|train| {
            let path = train.body_path();
            train.vehicles.iter().any(|vehicle| {
                let front = vehicle.front_distance;
                [front, front - vehicle.shape.length]
                    .map(|distance| path.locate(&self.network, distance).0)
                    .iter()
                    .any(|place| ends.iter().any(|&end| self.is_near_end(place, end)))
            })
        });
        ensure!(!is_occupied, "A vehicle stands on this switch");
        let position = match self.switch_setting(node) {
            Some(SwitchPosition::Diverging) => SwitchPosition::Through,
            _ => SwitchPosition::Diverging,
        };
        // In place by the time anyone gets there.
        let state = SwitchState {
            position,
            moved_share: 1.0,
            is_locked: false,
        };
        self.far_switches.insert(node, state);
        Ok(position)
    }

    fn is_near_end(&self, place: &TrackPosition, end: SegmentEnd) -> bool {
        let (SegmentEnd::Start(segment) | SegmentEnd::End(segment)) = end;
        let Some(geometry) = self.network.segment(segment) else {
            return false;
        };
        let metres = match end {
            SegmentEnd::Start(_) => place.distance,
            SegmentEnd::End(_) => geometry.length() - place.distance,
        };
        place.segment == segment && metres < SWITCH_REACH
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
