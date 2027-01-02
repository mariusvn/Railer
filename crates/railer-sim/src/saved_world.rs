//! A world as a saved game holds it: see "Saves" in docs/WORLD.md. A save only fits
//! the track and the signalling rules it was made with, which the fingerprints tell.

use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};

use crate::ai_driver::AiDriver;
use crate::format::signalling::SignallingFile;
use crate::format::track::{NodeId, TrackFile};
use crate::level_crossing::SavedCrossing;
use crate::modules::contact::Contacts;
use crate::signals::{SavedInterlocking, SwitchState};
use crate::track::Track;
use crate::traffic::SavedTraffic;
use crate::train::{SavedTrain, Train, TrainId};
use crate::trip::Trip;
use crate::world::World;

/// Everything the simulation needs to go on as if nothing had happened.
#[derive(Deserialize, Serialize)]
pub struct SavedWorld {
    trains: BTreeMap<TrainId, SavedTrain>,
    sleeping_trains: BTreeMap<TrainId, SavedTrain>,
    far_switches: BTreeMap<NodeId, SwitchState>,
    trips: BTreeMap<TrainId, Trip>,
    ai_drivers: BTreeMap<TrainId, AiDriver>,
    traffic: SavedTraffic,
    start_seconds: f64,
    step_count: u64,
    signalling: Option<SavedInterlocking>,
    level_crossings: Vec<SavedCrossing>,
    rail_adhesion: f64,
    line_voltage_volts: f64,
    contacts: Contacts,
    named_vehicle_count: u32,
    returned_departures: Vec<usize>,
}

/// Gives back a saved train: `Train::from_saved` with the vehicle files and the simulations of the
/// train of this number.
pub type TrainRestorer<'a> =
    dyn FnMut(TrainId, SavedTrain, &mut Vec<String>) -> anyhow::Result<Train> + 'a;

impl World {
    /// Changes nothing, and never waits for the planning thread.
    pub fn save(&self) -> SavedWorld {
        SavedWorld {
            trains: self
                .trains
                .iter()
                .map(|(&id, train)| (id, train.save()))
                .collect(),
            sleeping_trains: self
                .sleeping_trains
                .iter()
                .map(|(&id, train)| (id, train.save()))
                .collect(),
            far_switches: self.far_switches.clone(),
            trips: self.trips.clone(),
            ai_drivers: self.ai_drivers.clone(),
            traffic: self.save_traffic(),
            start_seconds: self.start_seconds,
            step_count: self.step_count(),
            signalling: self.signalling.save(),
            level_crossings: self
                .level_crossings
                .iter()
                .map(|crossing| crossing.save())
                .collect(),
            rail_adhesion: self.rail_adhesion,
            line_voltage_volts: self.line_voltage_volts,
            contacts: self.contacts.clone(),
            named_vehicle_count: self.named_vehicle_count,
            returned_departures: self.returned_departures.clone(),
        }
    }

    /// On the same track, with the same rules. Level crossings come from the scenery: add them, then
    /// call `restore_level_crossings`. Problems that did not prevent it go to `warnings`.
    pub fn from_saved(
        track: impl Into<Arc<Track>>,
        rules: Option<SignallingFile>,
        saved: SavedWorld,
        restore_train: &mut TrainRestorer,
        warnings: &mut Vec<String>,
    ) -> anyhow::Result<World> {
        let mut world = match rules {
            Some(rules) => World::with_signalling(track, rules),
            None => World::new(track),
        };
        let mut restore = |(id, train): (TrainId, SavedTrain)| {
            let train =
                restore_train(id, train, warnings).with_context(|| format!("train {}", id.0))?;
            anyhow::Ok((id, train))
        };
        world.trains = saved
            .trains
            .into_iter()
            .map(&mut restore)
            .collect::<anyhow::Result<_>>()?;
        world.sleeping_trains = saved
            .sleeping_trains
            .into_iter()
            .map(&mut restore)
            .collect::<anyhow::Result<_>>()?;
        world.far_switches = saved.far_switches;
        world.trips = saved.trips;
        world.ai_drivers = saved.ai_drivers;
        world.start_seconds = saved.start_seconds;
        world.set_step_count(saved.step_count);
        world.saved_crossings = saved.level_crossings;
        world.rail_adhesion = saved.rail_adhesion;
        world.line_voltage_volts = saved.line_voltage_volts;
        world.contacts = saved.contacts;
        world.named_vehicle_count = saved.named_vehicle_count;
        world.returned_departures = saved.returned_departures;
        // The area may not be the one of the save.
        let track = Arc::clone(&world.track);
        world.sort_trains(&track);
        ensure!(
            world
                .sleeping_trains
                .values()
                .all(|train| !train.has_driver()),
            "the train of the player is not on this track"
        );
        let mut signalling = saved.signalling;
        if let Some(saved) = &mut signalling {
            world.sort_signalling(saved, &track);
        }
        world.signalling.restore(&track, signalling)?;
        // After the signals: the pending searches need their sections.
        world.restore_traffic(saved.traffic)?;
        Ok(world)
    }

    /// Once the level crossings of the scenery are back, after `from_saved`.
    pub fn restore_level_crossings(&mut self) {
        for saved in self.saved_crossings.drain(..) {
            let crossing = self.level_crossings.iter_mut().find(|c| c.id == saved.id);
            if let Some(crossing) = crossing {
                crossing.restore(&saved);
            }
        }
    }
}

/// Of all that the simulation reads of a track file, its structures left out.
pub fn track_fingerprint(file: &TrackFile) -> u64 {
    // Every field is named, so that a new one cannot be forgotten.
    let TrackFile {
        version: _,
        segments,
        nodes,
        speed_limits,
        platforms,
        structures: _,
        signals,
        signs,
        open_ends: _,
    } = file;
    fingerprint(&(segments, nodes, speed_limits, platforms, signals, signs))
}

pub fn signalling_fingerprint(rules: &SignallingFile) -> u64 {
    fingerprint(rules)
}

/// FNV-1a of the content written out, the same from one build to the next.
fn fingerprint(content: &impl Serialize) -> u64 {
    // Plain numbers, lists and texts: writing them never fails.
    let text = ron::to_string(content).unwrap_or_default();
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}
