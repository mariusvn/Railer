//! Gives every section of track an agreed order of trains. See docs/WORLD.md.

pub mod planner;
pub mod slots;

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::Arc;

use anyhow::ensure;

use self::planner::{PlannedRun, PlannedStop, RunRequest, plan_run, project};
use self::slots::{SectionQueues, Slot};
use super::followed_train::FollowedTrain;
use crate::timetable::RunningProfile;
use crate::track::Path;
use crate::train::TrainId;

/// Metres from the end of a stop within which a train is at this stop.
const AT_STOP_DISTANCE: f64 = 6.0;
/// Another order is only worth it from this gain on.
const SMALLEST_GAIN_SECONDS: f64 = 60.0;
/// After one review: each one costs a search during a step.
const MOST_CHANGES: usize = 3;

/// What the dispatcher knows of the trip of a train.
#[derive(Clone)]
pub struct TrainRun {
    pub way: Arc<FollowedTrain>,
    pub profile: Arc<RunningProfile>,
    /// Those ahead of the train when it was planned.
    pub stops: Arc<Vec<PlannedStop>>,
}

/// Along the path of the run.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct TrainPosition {
    pub front_distance: f64,
    pub rear_distance: f64,
    pub first_axle_distance: f64,
    pub is_standing: bool,
}

#[derive(Clone)]
pub struct Dispatcher {
    queues: SectionQueues,
    runs: BTreeMap<TrainId, TrainRun>,
    /// Those that can never arrive as things are, such as at a platform where a train stays. They get
    /// no more way: they would only end nose to nose with what is there.
    stuck: BTreeSet<TrainId>,
}

#[derive(Deserialize, Serialize)]
pub struct SavedDispatcher {
    queues: SectionQueues,
    runs: BTreeMap<TrainId, SavedRun>,
    stuck: BTreeSet<TrainId>,
}

#[derive(Deserialize, Serialize)]
struct SavedRun {
    path: Path,
    profile: RunningProfile,
    stops: Vec<PlannedStop>,
}

/// What a look at all the trains gives.
pub struct Review {
    queues: SectionQueues,
    /// Of the runs looked at: it says nothing of a train that was given another one since.
    paths: BTreeMap<TrainId, Path>,
    /// Per train, its arrival at each stop still ahead, infinite when it can never get there.
    pub expected_arrivals: BTreeMap<TrainId, Vec<f64>>,
    /// Those that gain from another place in the order.
    changed_trains: Vec<TrainId>,
    /// At the last stop, before any change.
    previous_arrivals: BTreeMap<TrainId, f64>,
}

impl TrainRun {
    /// The stops still ahead, and the earliest second it can leave from where it is.
    fn remaining(&self, position: &TrainPosition, now_seconds: f64) -> (&[PlannedStop], f64) {
        let reached = self.stops.partition_point(|stop| {
            stop.end_distance <= position.front_distance + AT_STOP_DISTANCE
        });
        let departure_seconds = reached
            .checked_sub(1)
            .map(|index| &self.stops[index])
            .filter(|stop| {
                position.is_standing
                    && position.front_distance - stop.end_distance < AT_STOP_DISTANCE
            })
            .and_then(|stop| stop.earliest_departure_seconds)
            .unwrap_or(now_seconds);
        (&self.stops[reached..], departure_seconds.max(now_seconds))
    }
}

impl Dispatcher {
    pub fn new(section_count: usize) -> Self {
        Self {
            queues: SectionQueues::new(section_count),
            runs: BTreeMap::new(),
            stuck: BTreeSet::new(),
        }
    }

    pub fn save(&self) -> SavedDispatcher {
        SavedDispatcher {
            queues: self.queues.clone(),
            runs: self
                .runs
                .iter()
                .map(|(&id, run)| {
                    let saved = SavedRun {
                        path: run.way.path.clone(),
                        profile: (*run.profile).clone(),
                        stops: (*run.stops).clone(),
                    };
                    (id, saved)
                })
                .collect(),
            stuck: self.stuck.clone(),
        }
    }

    /// `way_along` is `DispatchSnapshot::way_along` on the same track.
    pub fn from_saved(
        saved: SavedDispatcher,
        section_count: usize,
        way_along: impl Fn(Path) -> FollowedTrain,
    ) -> anyhow::Result<Self> {
        ensure!(
            saved.queues.section_count() == section_count,
            "the saved order of the trains is not that of this track"
        );
        let runs = saved
            .runs
            .into_iter()
            .map(|(id, run)| {
                let run = TrainRun {
                    way: Arc::new(way_along(run.path)),
                    profile: Arc::new(run.profile),
                    stops: Arc::new(run.stops),
                };
                (id, run)
            })
            .collect();
        Ok(Self {
            queues: saved.queues,
            runs,
            stuck: saved.stuck,
        })
    }

    /// Whether the train was given a place in the order for this path.
    pub fn knows(&self, id: TrainId, path: &Path) -> bool {
        self.runs.get(&id).is_some_and(|run| run.way.path == *path)
    }

    /// The train stays where it is, for ever as far as the others know.
    pub fn stand(&mut self, id: TrainId, way: &FollowedTrain, now_seconds: f64) {
        self.runs.remove(&id);
        self.stuck.remove(&id);
        let slots = way
            .held_sections()
            .map(|index| {
                (
                    way.sections[index].section,
                    standing_slot(id, way, index, now_seconds),
                )
            })
            .collect();
        self.queues.replace_train(id, slots);
    }

    pub fn forget(&mut self, id: TrainId) {
        self.runs.remove(&id);
        self.stuck.remove(&id);
        self.queues.drop_train(id);
    }

    pub fn plan(
        &self,
        id: TrainId,
        run: &TrainRun,
        position: &TrainPosition,
        start_seconds: f64,
    ) -> Option<PlannedRun> {
        plan_run(
            &self.queues,
            &request(id, run, position, &run.stops, start_seconds, 0),
        )
    }

    pub fn commit(&mut self, id: TrainId, run: TrainRun, planned: &PlannedRun) {
        self.queues.replace_train(id, planned.slots.clone());
        self.runs.insert(id, run);
        self.stuck.remove(&id);
    }

    /// Whether the train still has the run that this review looked at.
    pub fn runs_as_in(&self, review: &Review, id: TrainId) -> bool {
        review
            .paths
            .get(&id)
            .is_some_and(|path| self.knows(id, path))
    }

    pub fn set_stuck(&mut self, stuck: BTreeSet<TrainId>) {
        self.stuck = stuck;
    }

    /// Whether no train holds a part of the way between two distances.
    pub fn is_free(&self, way: &FollowedTrain, from_distance: f64, to_distance: f64) -> bool {
        way.sections
            .iter()
            .filter(|met| met.end_distance > from_distance && met.start_distance < to_distance)
            .all(|met| {
                let queue = self.queues.queue(met.section);
                queue.iter().all(|slot| !slot.is_held)
            })
    }

    /// The train, other than these two, that holds a part of the way between two distances, or else
    /// is due there first.
    pub(crate) fn first_other(
        &self,
        id: TrainId,
        joins: Option<TrainId>,
        way: &FollowedTrain,
        from_distance: f64,
        to_distance: f64,
    ) -> Option<TrainId> {
        let slots = way
            .sections
            .iter()
            .filter(|met| met.end_distance > from_distance && met.start_distance < to_distance)
            .filter_map(|met| {
                let mut queue = self.queues.queue(met.section).iter();
                queue.find(|slot| slot.train != id && Some(slot.train) != joins)
            });
        // The first one held, else the first one due.
        slots
            .min_by_key(|slot| !slot.is_held)
            .map(|slot| slot.train)
    }

    /// Whether all those due before it on these sections have left them, or hold them already.
    pub fn has_turn(&self, id: TrainId, way: &FollowedTrain, sections: Range<usize>) -> bool {
        !self.stuck.contains(&id) && self.first_ahead(id, way, sections).is_none()
    }

    /// The train that another one waits for, and the section it waits for it on. Its own number when
    /// the train has no place in the order.
    pub fn first_ahead(
        &self,
        id: TrainId,
        way: &FollowedTrain,
        sections: Range<usize>,
    ) -> Option<(TrainId, usize)> {
        sections.into_iter().find_map(|index| {
            let section = way.sections[index].section;
            let queue = self.queues.queue(section);
            let Some(place) = queue
                .iter()
                .position(|slot| slot.train == id && slot.index == index)
            else {
                return Some((id, section));
            };
            queue[..place]
                .iter()
                .find(|slot| slot.train != id && !slot.is_held)
                .map(|slot| (slot.train, section))
        })
    }

    /// After a train moved: what is behind it is free for the next ones.
    pub fn follow(&mut self, id: TrainId, way: &FollowedTrain, now_seconds: f64) {
        if !self.runs.contains_key(&id) {
            return;
        }
        for (index, met) in way.sections[..way.rear_section].iter().enumerate() {
            self.queues.remove(id, met.section, index);
        }
        self.hold(id, way, way.held_sections(), now_seconds);
    }

    pub fn hold(
        &mut self,
        id: TrainId,
        way: &FollowedTrain,
        sections: impl Iterator<Item = usize>,
        now_seconds: f64,
    ) {
        for index in sections {
            let section = way.sections[index].section;
            let has_turn = self
                .queues
                .queue(section)
                .iter()
                .take_while(|slot| slot.train != id || slot.index != index)
                .all(|slot| slot.train == id || slot.is_held);
            if !has_turn || !self.queues.mark_held(id, section, index) {
                let slot = standing_slot(id, way, index, now_seconds);
                self.queues.force_first(section, slot);
            }
        }
    }

    /// Works out the times again, and lets trains that wait at a stand go before others when it costs
    /// these nothing. `held_ends` is one past the last section that each train holds.
    pub fn review(
        &self,
        positions: &BTreeMap<TrainId, (TrainPosition, usize)>,
        now_seconds: f64,
    ) -> Review {
        let mut queues = self.queues.clone();
        for (&id, run) in &self.runs {
            // It has arrived, and nobody knows when it goes on.
            if let Some((position, _)) = positions.get(&id)
                && position.is_standing
                && run.remaining(position, now_seconds).0.is_empty()
            {
                queues.stay(id);
            }
        }
        let requests: Vec<(RunRequest, bool)> = self
            .runs
            .iter()
            .filter_map(|(&id, run)| {
                let (position, held_end) = positions.get(&id)?;
                let (stops, start_seconds) = run.remaining(position, now_seconds);
                (!stops.is_empty()).then(|| {
                    let request = request(id, run, position, stops, start_seconds, *held_end);
                    (request, position.is_standing)
                })
            })
            .collect();
        let all: Vec<RunRequest> = requests.iter().map(|(request, _)| *request).collect();
        let projected = project(&mut queues, &all);
        let mut expected_arrivals: BTreeMap<TrainId, Vec<f64>> = projected
            .into_iter()
            .map(|(id, run)| (id, run.arrival_seconds))
            .collect();

        let previous_arrivals = expected_arrivals
            .iter()
            .filter_map(|(&id, arrivals)| Some((id, *arrivals.last()?)))
            .collect();
        // The changes are worked out on their own: only the times of the present order are given.
        let present_queues = queues.clone();
        let mut changed_trains = Vec::new();
        for (request, is_standing) in &requests {
            let expected = expected_arrivals[&request.train]
                .last()
                .copied()
                .unwrap_or(f64::INFINITY);
            let free_seconds = request.stops.last().map_or(0.0, |stop| {
                request.profile.seconds_at(stop.end_distance)
                    - request.profile.seconds_at(request.front_distance)
            });
            let is_late = expected > request.now_seconds + free_seconds + SMALLEST_GAIN_SECONDS;
            if !is_standing || !is_late {
                continue;
            }
            if let Some(run) = plan_run(&queues, request)
                && let Some(&arrival) = run.arrival_seconds.last()
                && arrival + SMALLEST_GAIN_SECONDS < expected
            {
                queues.replace_train(request.train, run.slots);
                expected_arrivals.insert(request.train, run.arrival_seconds);
                changed_trains.push(request.train);
            }
        }
        Review {
            paths: self
                .runs
                .iter()
                .map(|(&id, run)| (id, run.way.path.clone()))
                .collect(),
            queues: present_queues,
            expected_arrivals,
            changed_trains,
            previous_arrivals,
        }
    }

    /// The trains went on since the review: times are taken over, but a new place in the order is
    /// worked out again from where its train is now.
    pub fn apply(
        &mut self,
        review: &Review,
        positions: &BTreeMap<TrainId, (TrainPosition, usize)>,
        now_seconds: f64,
    ) {
        let same_runs: BTreeSet<TrainId> = self
            .runs
            .keys()
            .copied()
            .filter(|&id| self.runs_as_in(review, id))
            .collect();
        self.queues
            .take_times(&review.queues, |id| same_runs.contains(&id));
        for id in review.changed_trains.iter().take(MOST_CHANGES) {
            let (Some(run), Some((position, held_end))) = (self.runs.get(id), positions.get(id))
            else {
                continue;
            };
            let (stops, start_seconds) = run.remaining(position, now_seconds);
            if !position.is_standing || stops.is_empty() {
                continue;
            }
            let request = request(*id, run, position, stops, start_seconds, *held_end);
            let is_better = |arrival: f64| {
                let expected = review.previous_arrivals.get(id);
                expected.is_some_and(|expected| arrival + SMALLEST_GAIN_SECONDS / 2.0 < *expected)
            };
            if let Some(planned) = plan_run(&self.queues, &request)
                && planned
                    .arrival_seconds
                    .last()
                    .copied()
                    .is_some_and(is_better)
            {
                self.queues.replace_train(*id, planned.slots);
            }
        }
    }
}

fn request<'a>(
    train: TrainId,
    run: &'a TrainRun,
    position: &TrainPosition,
    stops: &'a [PlannedStop],
    now_seconds: f64,
    held_end: usize,
) -> RunRequest<'a> {
    RunRequest {
        train,
        way: &run.way,
        profile: &run.profile,
        front_distance: position.front_distance,
        rear_distance: position.rear_distance,
        first_axle_distance: position.first_axle_distance,
        stops,
        now_seconds,
        held_end,
    }
}

fn standing_slot(id: TrainId, way: &FollowedTrain, index: usize, now_seconds: f64) -> Slot {
    let met = &way.sections[index];
    Slot {
        train: id,
        index,
        branch: met.branch,
        is_forward: met.is_forward,
        is_exclusive: true,
        lock_seconds: now_seconds,
        pass_seconds: now_seconds,
        release_seconds: f64::INFINITY,
        is_held: true,
    }
}
