//! Time the processor spends on each step of a frame of the window.

use std::time::Instant;

/// Weight of the newest frame in the displayed value.
const SMOOTHING: f64 = 0.1;

#[derive(Clone, Copy, Debug)]
pub enum CpuStep {
    /// With the inputs.
    Simulation,
    ViewUpdate,
    /// Shows the tiles that are ready.
    Streaming,
    Sound,
    Interface,
    /// Lists what to draw, and sends what changed.
    Preparation,
    Encoding,
    Submission,
    DisplayWait,
}

pub struct CpuStepDescription {
    /// Identifier in the control API.
    pub name: &'static str,
    pub title: &'static str,
}

const CPU_STEP_COUNT: usize = 9;

/// In the order of `CpuStep`.
static CPU_STEPS: [CpuStepDescription; CPU_STEP_COUNT] = [
    CpuStepDescription {
        name: "simulation",
        title: "Simulation",
    },
    CpuStepDescription {
        name: "view_update",
        title: "View update",
    },
    CpuStepDescription {
        name: "streaming",
        title: "Tile loading",
    },
    CpuStepDescription {
        name: "sound",
        title: "Sound",
    },
    CpuStepDescription {
        name: "interface",
        title: "Interface",
    },
    CpuStepDescription {
        name: "preparation",
        title: "Drawing, preparation",
    },
    CpuStepDescription {
        name: "encoding",
        title: "Drawing, encoding",
    },
    CpuStepDescription {
        name: "submission",
        title: "Drawing, submission",
    },
    CpuStepDescription {
        name: "display_wait",
        title: "Display wait",
    },
];

/// The steps follow one another: each one starts when the previous one is recorded.
pub struct CpuTimings {
    step_start: Instant,
    /// Milliseconds, like the smoothed values.
    current_frame: [f64; CPU_STEP_COUNT],
    smoothed: Option<[f64; CPU_STEP_COUNT]>,
    last_frame: [f64; CPU_STEP_COUNT],
}

impl Default for CpuTimings {
    fn default() -> Self {
        Self::new()
    }
}

impl CpuTimings {
    pub fn new() -> Self {
        Self {
            step_start: Instant::now(),
            current_frame: [0.0; CPU_STEP_COUNT],
            smoothed: None,
            last_frame: [0.0; CPU_STEP_COUNT],
        }
    }

    /// What happened since the last step of the previous frame is not counted.
    pub fn begin_frame(&mut self) {
        self.current_frame = [0.0; CPU_STEP_COUNT];
        self.step_start = Instant::now();
    }

    /// The step that just ended. A frame can go back to a step.
    pub fn record(&mut self, step: CpuStep) {
        let now = Instant::now();
        self.current_frame[step as usize] += (now - self.step_start).as_secs_f64() * 1000.0;
        self.step_start = now;
    }

    pub fn finish_frame(&mut self) {
        self.last_frame = self.current_frame;
        let smoothed = self.smoothed.get_or_insert(self.current_frame);
        for (value, measured) in smoothed.iter_mut().zip(self.current_frame) {
            *value += (measured - *value) * SMOOTHING;
        }
    }

    /// Of the last whole frame: its name and its milliseconds.
    pub fn longest_step(&self) -> (&'static str, f64) {
        CPU_STEPS
            .iter()
            .zip(self.last_frame)
            .max_by(|(_, first), (_, second)| first.total_cmp(second))
            .map_or(("", 0.0), |(step, milliseconds)| (step.name, milliseconds))
    }

    /// In the order they run, in milliseconds. Empty before the first frame.
    pub fn steps(&self) -> impl Iterator<Item = (&'static CpuStepDescription, f64)> {
        CPU_STEPS.iter().zip(self.smoothed.into_iter().flatten())
    }
}
