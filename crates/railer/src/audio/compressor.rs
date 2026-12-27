//! Air compressor of the train. The simulation has no main reservoir, so this only decides when the
//! compressor is heard. Every value is estimated.

const STOP_BAR: f64 = 9.0;
const START_BAR: f64 = 7.5;
const FILLING_BAR_PER_SECOND: f64 = 0.06;
const LEAK_BAR_PER_SECOND: f64 = 0.008;
/// Drop in the reservoir for each bar sent to the brake cylinders.
const CYLINDER_CONSUMPTION: f64 = 0.1;

pub struct Compressor {
    reservoir_bar: f64,
    pub is_running: bool,
}

impl Default for Compressor {
    fn default() -> Self {
        Self {
            reservoir_bar: 7.8,
            is_running: false,
        }
    }
}

impl Compressor {
    /// Returns true when it has just stopped.
    pub fn update(
        &mut self,
        is_powered: bool,
        cylinder_filling: f64,
        elapsed_seconds: f64,
    ) -> bool {
        let was_running = self.is_running;
        let consumption = LEAK_BAR_PER_SECOND + cylinder_filling * CYLINDER_CONSUMPTION;
        let production = if was_running {
            FILLING_BAR_PER_SECOND
        } else {
            0.0
        };
        self.reservoir_bar =
            (self.reservoir_bar + (production - consumption) * elapsed_seconds).max(0.0);
        self.is_running = is_powered
            && if was_running {
                self.reservoir_bar < STOP_BAR
            } else {
                self.reservoir_bar < START_BAR
            };
        was_running && !self.is_running
    }
}
