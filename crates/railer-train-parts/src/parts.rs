//! Small parts for detailed trains.

/// Air kept at a constant temperature: pressure times volume is conserved.
#[derive(Clone, Copy, Debug)]
pub struct AirTank {
    pub volume_litres: f64,
    pub bar: f64,
}

impl AirTank {
    /// Air goes from the higher pressure to the lower one, never past their balance.
    pub fn exchange(
        &mut self,
        other: &mut AirTank,
        rate_litres_per_second_per_bar: f64,
        seconds: f64,
    ) {
        let difference_bar = self.bar - other.bar;
        let balance_share =
            self.volume_litres * other.volume_litres / (self.volume_litres + other.volume_litres);
        let largest_bar_litres = difference_bar.abs() * balance_share;
        let moved_bar_litres = (difference_bar.abs() * rate_litres_per_second_per_bar * seconds)
            .min(largest_bar_litres)
            .copysign(difference_bar);
        self.bar -= moved_bar_litres / self.volume_litres;
        other.bar += moved_bar_litres / other.volume_litres;
    }

    /// The same, but only from this tank to the other.
    pub fn through_check_valve(
        &mut self,
        other: &mut AirTank,
        rate_litres_per_second_per_bar: f64,
        seconds: f64,
    ) {
        if self.bar > other.bar {
            self.exchange(other, rate_litres_per_second_per_bar, seconds);
        }
    }

    /// Raises the pressure of the sink by up to `wanted_rise_bar`, never past their balance.
    pub fn feed(&mut self, sink: &mut AirTank, wanted_rise_bar: f64) {
        let balance_rise_bar = (self.bar - sink.bar).max(0.0) * self.volume_litres
            / (self.volume_litres + sink.volume_litres);
        let rise_bar = wanted_rise_bar.max(0.0).min(balance_rise_bar);
        sink.bar += rise_bar;
        self.bar -= rise_bar * sink.volume_litres / self.volume_litres;
    }

    /// Returns what the tank could give, in bar times litres.
    pub fn take(&mut self, bar_litres: f64) -> f64 {
        let taken = bar_litres.min(self.bar * self.volume_litres).max(0.0);
        self.bar = (self.bar - taken / self.volume_litres).max(0.0);
        taken
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CircuitBreaker {
    pub trip_amperes: f64,
    pub is_closed: bool,
}

impl CircuitBreaker {
    /// Opens above the trip current, and stays open until closed again.
    pub fn step(&mut self, current_amperes: f64) -> bool {
        if current_amperes > self.trip_amperes {
            self.is_closed = false;
        }
        self.is_closed
    }

    pub fn open(&mut self) {
        self.is_closed = false;
    }

    pub fn close(&mut self) {
        self.is_closed = true;
    }
}

/// A wire through contacts in a row: open without a feed, or with any contact open.
pub fn is_safety_loop_closed(is_fed: bool, contacts: &[bool]) -> bool {
    is_fed && contacts.iter().all(|&is_contact_closed| is_contact_closed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn air_is_conserved_and_stops_at_the_balance() {
        let mut first = AirTank {
            volume_litres: 100.0,
            bar: 8.0,
        };
        let mut second = AirTank {
            volume_litres: 300.0,
            bar: 0.0,
        };
        first.exchange(&mut second, 1.0, 1000.0);
        assert!((first.bar - 2.0).abs() < 1e-9 && (second.bar - 2.0).abs() < 1e-9);
    }
}
