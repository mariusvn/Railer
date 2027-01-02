//! What lives around the trains in steps of a tenth of a second, such as the passengers, computed beside the
//! frames.
//!
//! Each step starts when the one before is shown, from what the world is then, and is shown one step later
//! even when it was ready long before. So the result never depends on the speed of the computer.

use std::ops::Deref;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

/// Steps of the simulation in one tick.
const STEPS_PER_TICK: u32 = 10;

pub trait Life: Send + 'static {
    /// What it sees of the world.
    type Surroundings: Send;

    fn tick(&mut self, around: &Self::Surroundings);

    /// A copy for the images, which may leave out what they do not need.
    fn shown(&self) -> Self;
}

/// Reads as the life that is shown.
pub struct Background<L: Life> {
    shown: L,
    /// Missing while its next tick is computed.
    life: Option<L>,
    step_count: u32,
    /// From the first tick.
    worker: Option<Worker<L>>,
}

struct Worker<L: Life> {
    work: Sender<(L, L::Surroundings)>,
    /// The life, then what to show of it.
    done: Receiver<(L, L)>,
}

impl<L: Life> Worker<L> {
    fn start() -> Self {
        let (work, waiting_work) = mpsc::channel::<(L, L::Surroundings)>();
        let (send_done, done) = mpsc::channel();
        thread::spawn(move || {
            for (mut life, around) in waiting_work {
                life.tick(&around);
                let shown = life.shown();
                if send_done.send((life, shown)).is_err() {
                    return;
                }
            }
        });
        Self { work, done }
    }
}

impl<L: Life> Background<L> {
    pub fn new(life: L) -> Self {
        Self {
            shown: life.shown(),
            life: Some(life),
            step_count: 0,
            worker: None,
        }
    }

    /// After each step of the world.
    pub fn step(&mut self, look: impl FnOnce() -> L::Surroundings) {
        self.step_count += 1;
        if self.step_count < STEPS_PER_TICK {
            return;
        }
        self.step_count = 0;
        let around = look();
        let life = match self.finish() {
            (life, Some(shown)) => {
                self.shown = shown;
                life
            }
            // At the start, and after a change.
            (mut life, None) => {
                life.tick(&around);
                self.shown = life.shown();
                life
            }
        };
        let worker = self.worker.get_or_insert_with(Worker::start);
        if let Err(refused) = worker.work.send((life, around)) {
            self.life = Some(refused.0.0);
        }
    }

    /// At once, from outside of its ticks.
    pub fn change(&mut self, change: impl FnOnce(&mut L)) {
        let (mut life, _) = self.finish();
        change(&mut life);
        self.shown = life.shown();
        self.life = Some(life);
    }

    /// From 0 to 1 between the last two ticks. `progress` is the same between the last two steps.
    pub fn share(&self, progress: f64) -> f64 {
        (f64::from(self.step_count) + progress) / f64::from(STEPS_PER_TICK)
    }

    /// The life, and what to show of it when it comes from the worker, for which this waits.
    fn finish(&mut self) -> (L, Option<L>) {
        if let Some(life) = self.life.take() {
            return (life, None);
        }
        let done = self.worker.as_ref().map(|worker| worker.done.recv());
        match done {
            Some(Ok((life, shown))) => (life, Some(shown)),
            _ => panic!("the thread of the passengers or of the cars stopped"),
        }
    }
}

impl<L: Life> Deref for Background<L> {
    type Target = L;

    fn deref(&self) -> &L {
        &self.shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Default)]
    struct Log(Vec<u32>);

    impl Life for Log {
        type Surroundings = u32;

        fn tick(&mut self, around: &u32) {
            self.0.push(*around);
        }

        fn shown(&self) -> Self {
            self.clone()
        }
    }

    #[test]
    fn each_tick_is_shown_at_the_next_one() {
        let mut life = Background::new(Log::default());
        for step in 1..=29 {
            life.step(|| step);
        }
        // The first one at once, and the one that started at the step 20 still to come.
        assert_eq!(life.0, [10, 10]);
        assert!((life.share(0.5) - 0.95).abs() < 1e-9);
        life.change(|life| life.0.push(0));
        assert_eq!(life.0, [10, 10, 20, 0]);
        life.step(|| 30);
        assert_eq!(life.0, [10, 10, 20, 0, 30]);
    }
}
