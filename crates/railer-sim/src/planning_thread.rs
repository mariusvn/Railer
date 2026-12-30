//! Searches that must never hold a step of the simulation.

use std::collections::{BTreeMap, VecDeque};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use crate::next_trip::PlannedTrip;
use crate::planning::{PlannedTrain, Planning, TripRequest};
use crate::signals::dispatcher::{Review, TrainPosition};
use crate::train::TrainId;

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

type Channels = (Sender<(Planning, Job)>, Receiver<Answer>);

/// Started with its first job, and stopped with its owner.
#[derive(Default)]
pub(crate) struct PlanningThread {
    channels: Option<Channels>,
    /// The steps at which the answers count, in the order of the jobs.
    due_steps: VecDeque<u64>,
}

impl PlanningThread {
    pub fn send(&mut self, planning: Planning, job: Job, due_step: u64) {
        let (jobs, _) = self.channels.get_or_insert_with(|| {
            let (jobs, received_jobs) = mpsc::channel::<(Planning, Job)>();
            let (answers, received_answers) = mpsc::channel();
            thread::spawn(move || {
                for (planning, job) in received_jobs {
                    let Some(answer) = answer(&planning, job) else {
                        continue;
                    };
                    if answers.send(answer).is_err() {
                        break;
                    }
                }
            });
            (jobs, received_answers)
        });
        if jobs.send((planning, job)).is_ok() {
            self.due_steps.push_back(due_step);
        }
    }

    /// The next answer due by now. Waits for it when it is late.
    pub fn receive(&mut self, step_count: u64) -> Option<Answer> {
        if *self.due_steps.front()? > step_count {
            return None;
        }
        self.due_steps.pop_front();
        let (_, answers) = self.channels.as_ref()?;
        // The thread only ends early by a panic, which it has already reported.
        answers.recv().ok()
    }
}

fn answer(planning: &Planning, job: Job) -> Option<Answer> {
    Some(match job {
        Job::NextTrip { train, request } => Answer::NextTrip {
            id: train.id,
            start_seconds: request.start_seconds,
            plan: planning.next_trip(&train, &request).map(Box::new),
        },
        Job::Review { positions } => Answer::Review(
            planning
                .dispatch
                .as_ref()?
                .dispatcher
                .review(&positions, planning.clock_seconds),
        ),
    })
}
