//! What a contract pays: see "Money" in docs/PLAN.md. All the amounts of the game come from here.

use serde::{Deserialize, Serialize};

const SERVICE_FIXED_PRICE: f64 = 1000.0;
const SERVICE_PRICE_PER_KILOMETRE: f64 = 80.0;
const PRICE_PER_STOP: f64 = 250.0;
const WAGON_FIXED_PRICE: f64 = 500.0;
const WAGON_PRICE_PER_KILOMETRE: f64 = 27.5;
/// Of the pay, for a mark of 0. A mark of 100 gives it all.
const SMALLEST_MARK_SHARE: f64 = 0.6;
const PRICE_PER_KILOWATT_HOUR: f64 = 0.5;

/// What the player brings to a contract. The rest comes from the client or from a company.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Supply {
    /// Only drives.
    LentTrain,
    /// The wagons are those of the client.
    Locomotive,
    FullTrain,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct Pay {
    pub price: f64,
    /// Of the price, from 0 to 1.
    pub share: f64,
    /// Of the share, from 0 to 1, by the mark.
    pub mark_share: f64,
    pub energy: f64,
    pub total: f64,
}

impl Supply {
    pub fn share(self) -> f64 {
        match self {
            Self::LentTrain => 0.10,
            Self::Locomotive => 0.45,
            Self::FullTrain => 1.0,
        }
    }
}

pub fn service_price(metres: f64, stop_count: usize) -> f64 {
    SERVICE_FIXED_PRICE
        + SERVICE_PRICE_PER_KILOMETRE * metres / 1000.0
        + PRICE_PER_STOP * stop_count as f64
}

pub fn freight_price(metres: f64, wagon_count: usize) -> f64 {
    wagon_count as f64 * (WAGON_FIXED_PRICE + WAGON_PRICE_PER_KILOMETRE * metres / 1000.0)
}

/// The energy of a lent train is paid by its company.
pub fn pay(price: f64, supply: Supply, points: u32, kilowatt_hours: f64) -> Pay {
    let mark_share =
        SMALLEST_MARK_SHARE + (1.0 - SMALLEST_MARK_SHARE) * f64::from(points.min(100)) / 100.0;
    let energy = match supply {
        Supply::LentTrain => 0.0,
        Supply::Locomotive | Supply::FullTrain => PRICE_PER_KILOWATT_HOUR * kilowatt_hours.max(0.0),
    };
    let share = supply.share();
    Pay {
        price,
        share,
        mark_share,
        energy,
        total: (price * share * mark_share - energy).max(0.0).round(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supplying_more_always_pays_more_and_never_below_zero() {
        let price = freight_price(28_000.0, 4);
        assert!((price - 5080.0).abs() < 0.01);
        let total = |supply| pay(price, supply, 90, 300.0).total;
        assert!(total(Supply::LentTrain) < total(Supply::Locomotive));
        assert!(total(Supply::Locomotive) < total(Supply::FullTrain));
        assert_eq!(pay(1000.0, Supply::LentTrain, 0, 500.0).total, 60.0);
        assert_eq!(pay(1000.0, Supply::Locomotive, 100, 5000.0).total, 0.0);
    }
}
