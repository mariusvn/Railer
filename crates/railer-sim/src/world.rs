//! Everything the simulation knows. Modules read and change it, and never call one another.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use anyhow::{Context, ensure};

use crate::ai_driver::AiDriver;
use crate::format::signalling::{AspectIndex, SignallingFile};
use crate::format::track::{NodeId, SignId, SignalId};
use crate::level_crossing::{LevelCrossing, SavedCrossing};
use crate::modules::MODULES;
use crate::signals::{Signalling, SwitchPosition, SwitchState};
use crate::track::Track;
use crate::traffic::Traffic;
use crate::train::{Handling, Train, TrainId, is_same_place};
use crate::trip::Trip;

pub const STEP_SECONDS: f64 = 0.01;
/// Metres per second, below which a train may be given a trip or change cab.
pub(crate) const STANDSTILL_SPEED: f64 = 0.01;
/// Of dry rails, at rest.
pub const DRY_RAIL_ADHESION: f64 = 0.33;

/// Share of the weight that the rails can take at this speed, in metres per second. The curve of
/// docs/vehicles/z27500.md, section 4.
pub fn adhesion_at(rail_adhesion: f64, speed: f64) -> f64 {
    let kilometres_per_hour = speed.abs() * 3.6;
    rail_adhesion * (8.0 + 0.1 * kilometres_per_hour) / (8.0 + 0.2 * kilometres_per_hour)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// Axles are counted from the front of the train, starting at 0.
    AxleCrossedNode {
        train: TrainId,
        axle: usize,
        node: NodeId,
    },
    /// The front axle of a train that moves forward passed a signal facing it. Only with signalling
    /// rules.
    SignalPassed {
        train: TrainId,
        signal: SignalId,
        /// As the axle met it, before the signal closed behind it.
        aspect: AspectIndex,
    },
    /// The same for a sign, with or without signalling rules.
    SignPassed { train: TrainId, sign: SignId },
    /// It has just reached this position.
    SwitchMoved {
        node: NodeId,
        position: SwitchPosition,
    },
    /// The way of a train is locked from this signal on.
    RouteSet { train: TrainId, signal: SignalId },
    /// The buffers of two trains touch. Sent once for each of them.
    BuffersMet {
        train: TrainId,
        other: TrainId,
        /// Closing speed in metres per second, never negative.
        speed: f64,
    },
    /// The end of the track has stopped a moving vehicle. Only with switches set by hand.
    TrackEndHit {
        train: TrainId,
        /// Metres per second just before, never negative.
        speed: f64,
    },
}

pub struct World {
    /// Shared with the thread that plans.
    pub track: Arc<Track>,
    /// Everything there is, simplified, when `track` is only the area around the player: see
    /// `area.rs`. Otherwise the same.
    pub network: Arc<Track>,
    pub trains: BTreeMap<TrainId, Train>,
    /// What each train follows, if anything.
    pub trips: BTreeMap<TrainId, Trip>,
    /// The trains without one are driven from outside.
    pub ai_drivers: BTreeMap<TrainId, AiDriver>,
    pub traffic: Traffic,
    /// Since midnight, when the world was made.
    pub start_seconds: f64,
    step_count: u64,
    pub signalling: Signalling,
    /// Added from outside: they come from the scenery.
    pub level_crossings: Vec<LevelCrossing>,
    /// Those that stand out of the area, exactly as they were when it left them. See `area.rs`.
    pub sleeping_trains: BTreeMap<TrainId, Train>,
    /// The switches out of the area that are not set as they were at first.
    pub(crate) far_switches: BTreeMap<NodeId, SwitchState>,
    /// Of a save, until `restore_level_crossings`.
    pub(crate) saved_crossings: Vec<SavedCrossing>,
    /// Friction between wheels and rails at rest, as a share of the weight. Set from outside, before
    /// a step.
    pub rail_adhesion: f64,
    /// Of the overhead line, over every track. Set from outside, before a step.
    // shortcut: every track is electrified, until routes describe their overhead line.
    pub line_voltage_volts: f64,
    pub(crate) contacts: crate::modules::contact::Contacts,
    /// How many vehicles have been given a `VehicleId`.
    pub(crate) named_vehicle_count: u32,
    /// Of services that the player missed, until `DayTraffic` takes them back.
    pub(crate) returned_departures: Vec<usize>,
    /// `Signalling::switch_changes` when the paths last followed the switches. Missing before.
    pub(crate) followed_switch_changes: Option<u64>,
    /// Those whose hit of the end of the track has been told.
    pub(crate) trains_at_track_end: BTreeSet<TrainId>,
    /// Sent during the current step, in order.
    pub events: Vec<Event>,
}

impl World {
    /// Signals show nothing, and no switch moves.
    pub fn new(track: impl Into<Arc<Track>>) -> Self {
        let track = track.into();
        let signalling = Signalling::new(&track, None);
        Self::with(track, signalling)
    }

    pub fn with_signalling(track: impl Into<Arc<Track>>, rules: SignallingFile) -> Self {
        let track = track.into();
        let signalling = Signalling::new(&track, Some(rules));
        Self::with(track, signalling)
    }

    fn with(track: Arc<Track>, signalling: Signalling) -> Self {
        Self {
            network: Arc::clone(&track),
            track,
            signalling,
            level_crossings: Vec::new(),
            sleeping_trains: BTreeMap::new(),
            far_switches: BTreeMap::new(),
            saved_crossings: Vec::new(),
            trains: BTreeMap::new(),
            trips: BTreeMap::new(),
            ai_drivers: BTreeMap::new(),
            traffic: Traffic::default(),
            start_seconds: 0.0,
            step_count: 0,
            rail_adhesion: DRY_RAIL_ADHESION,
            line_voltage_volts: 1500.0,
            events: Vec::new(),
            contacts: Default::default(),
            named_vehicle_count: 0,
            returned_departures: Vec::new(),
            followed_switch_changes: None,
            trains_at_track_end: BTreeSet::new(),
        }
    }

    /// Advances by `STEP_SECONDS`. Modules always run in the same order, so the same situation
    /// always gives the same result.
    pub fn step(&mut self) {
        self.events.clear();
        for module in MODULES {
            module(self);
        }
        self.step_count += 1;
    }

    pub(crate) fn step_count(&self) -> u64 {
        self.step_count
    }

    pub(crate) fn set_step_count(&mut self, step_count: u64) {
        self.step_count = step_count;
    }

    pub fn elapsed_seconds(&self) -> f64 {
        self.step_count as f64 * STEP_SECONDS
    }

    /// Since midnight.
    pub fn clock_seconds(&self) -> f64 {
        self.start_seconds + self.elapsed_seconds()
    }

    /// The elapsed time starts again from 0.
    pub fn restart_clock(&mut self) {
        self.step_count = 0;
    }

    /// The player sets the switches: no route is asked, nothing waits. For good, and saved.
    pub fn set_by_hand(&mut self) {
        self.signalling.set_by_hand(&self.track);
    }

    pub fn is_by_hand(&self) -> bool {
        self.signalling.is_by_hand()
    }

    /// To the other position, however far it is. Refused under a vehicle. The error is for the player.
    pub fn throw_switch(&mut self, node: NodeId) -> anyhow::Result<SwitchPosition> {
        ensure!(self.is_by_hand(), "the switches are not set by hand");
        if self.signalling.switch_position(node).is_none() && self.has_area() {
            return self.throw_far_switch(node);
        }
        let is_occupied = self.trains.values().any(|train| {
            self.signalling.is_on_switch(
                node,
                train.travel_path(),
                train.rear_distance(),
                train.front_distance(),
            )
        });
        ensure!(!is_occupied, "A vehicle stands on this switch");
        self.signalling
            .throw_switch(node)
            .context("there is no such switch")
    }

    /// The train stays where it is, and from now on follows the path of this trip.
    /// `front_distance` is that of its front along this path.
    pub fn give_trip(
        &mut self,
        id: TrainId,
        trip: Trip,
        front_distance: f64,
    ) -> anyhow::Result<()> {
        let train = self.trains.get_mut(&id).context("there is no such train")?;
        ensure!(train.has_driver(), "this train has no driver");
        ensure!(
            train
                .vehicles
                .iter()
                .all(|vehicle| vehicle.speed.abs() < STANDSTILL_SPEED),
            "the train is moving"
        );
        let rear_distance = train.rear_distance() + front_distance - train.front_distance();
        ensure!(
            front_distance <= trip.path.length() && rear_distance >= 0.0,
            "the train does not fit on the path of the trip"
        );
        ensure!(
            is_same_place(
                &self.track,
                (train.travel_path(), train.front_distance()),
                (&trip.path, front_distance)
            ),
            "the trip does not start where the front of the train stands, in its direction"
        );
        ensure!(
            is_same_place(
                &self.track,
                (train.travel_path(), train.rear_distance()),
                (&trip.path, rear_distance)
            ),
            "the trip does not go back along the track under the train"
        );
        train.replace_path(trip.path.clone(), front_distance);
        self.trips.insert(id, trip);
        Ok(())
    }

    /// The driver goes to the cab at the other end, and the train has no trip any more. See
    /// `Train::change_cab`.
    pub fn change_cab(&mut self, id: TrainId, handling: Handling) -> anyhow::Result<()> {
        let train = self.trains.get_mut(&id).context("there is no such train")?;
        train.change_cab(handling)?;
        self.trips.remove(&id);
        Ok(())
    }

    /// The train has nowhere to go any more: it gives back the way it held ahead.
    pub fn cancel_trip(&mut self, id: TrainId) {
        self.trips.remove(&id);
        if let Some(train) = self.trains.get_mut(&id) {
            train.end_path_here();
        }
        self.review_soon();
    }

    pub fn remove_train(&mut self, id: TrainId) {
        self.trains.remove(&id);
        self.sleeping_trains.remove(&id);
        self.trips.remove(&id);
        self.ai_drivers.remove(&id);
        self.traffic.expected_arrivals.remove(&id);
        self.traffic.timetables.remove(&id);
    }
}
