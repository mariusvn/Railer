//! Searches that must never hold a step of the simulation.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use crate::next_trip::PlannedTrip;
use crate::planning::{PlannedTrain, Planning, TripRequest};
use crate::signals::dispatcher::{Review, TrainPosition};
use crate::train::TrainId;

#[derive(Clone, Deserialize, Serialize)]
pub(crate) enum Job {
    NextTrip {
        train: PlannedTrain,
        request: TripRequest,
    },
    Review {
        /// With one past the last section that each train holds.
        positions: BTreeMap<TrainId, (TrainPosition, usize)>,
    },
}

pub(crate) enum Answer {
    NextTrip {
        id: TrainId,
        start_seconds: f64,
        plan: anyhow::Result<Box<PlannedTrip>>,
    },
    Review(Review),
}

/// Shared with the thread, so that a save can tell what it was asked.
type Request = Arc<(Planning, Job)>;

type Channels = (Sender<Request>, Receiver<Answer>);

/// Started with its first job, and stopped with its owner.
#[derive(Default)]
pub(crate) struct PlanningThread {
    channels: Option<Channels>,
    /// The jobs without an answer yet, with the step at which it counts, in the order they were sent.
    pending: VecDeque<(u64, Request)>,
}

impl PlanningThread {
    pub fn send(&mut self, planning: Planning, job: Job, due_step: u64) {
        let (jobs, _) = self.channels.get_or_insert_with(|| {
            let (jobs, received_jobs) = mpsc::channel::<Request>();
            let (answers, received_answers) = mpsc::channel();
            thread::spawn(move || {
                for request in received_jobs {
                    let (planning, job) = &*request;
                    let Some(answer) = answer(planning, job) else {
                        continue;
                    };
                    if answers.send(answer).is_err() {
                        break;
                    }
                }
            });
            (jobs, received_answers)
        });
        let request = Arc::new((planning, job));
        if jobs.send(Arc::clone(&request)).is_ok() {
            self.pending.push_back((due_step, request));
        }
    }

    pub fn pending(&self) -> impl ExactSizeIterator<Item = (u64, &Planning, &Job)> {
        self.pending
            .iter()
            .map(|(due_step, request)| (*due_step, &request.0, &request.1))
    }

    /// The next answer due by now. Waits for it when it is late.
    pub fn receive(&mut self, step_count: u64) -> Option<Answer> {
        if self.pending.front()?.0 > step_count {
            return None;
        }
        self.pending.pop_front();
        let (_, answers) = self.channels.as_ref()?;
        // The thread only ends early by a panic, which it has already reported.
        answers.recv().ok()
    }
}

fn answer(planning: &Planning, job: &Job) -> Option<Answer> {
    Some(match job {
        Job::NextTrip { train, request } => Answer::NextTrip {
            id: train.id,
            start_seconds: request.start_seconds,
            plan: planning.next_trip(train, request).map(Box::new),
        },
        Job::Review { positions } => Answer::Review(
            planning
                .dispatch
                .as_ref()?
                .dispatcher
                .review(positions, planning.clock_seconds),
        ),
    })
}
