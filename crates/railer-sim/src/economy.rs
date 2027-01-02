//! What a contract pays: see "Money" in docs/PLAN.md. All the amounts of the game come from here.
//! First guesses, to be set again on real trips.

use serde::{Deserialize, Serialize};

use crate::goods::Goods;

const PASSENGER_FIXED_PRICE: f64 = 500.0;
const PASSENGER_PRICE_PER_KILOMETRE: f64 = 80.0;
const PRICE_PER_STOP: f64 = 250.0;
const WAGON_FIXED_PRICE: f64 = 100.0;
const WAGON_PRICE_PER_KILOMETRE: f64 = 11.0;
/// Of a wagon that stays in the same yard. Low, or the yard would earn more than the line.
const WAGON_MOVE_PRICE: f64 = 30.0;
/// Of the share of the player, once delivered, whatever is left of the load.
const SMALLEST_CONDITION: f64 = 0.1;

/// Who provides what pulls.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Supply {
    LentTrain,
    OwnTrain,
}

impl Supply {
    /// Of the price, what the player gets.
    pub fn share(self) -> f64 {
        match self {
            Self::LentTrain => 0.10,
            Self::OwnTrain => 1.0,
        }
    }
}

pub fn passenger_price(metres: f64, stop_count: usize) -> f64 {
    PASSENGER_FIXED_PRICE
        + PASSENGER_PRICE_PER_KILOMETRE * metres / 1000.0
        + PRICE_PER_STOP * stop_count as f64
}

/// Without goods for empty wagons.
pub fn freight_price(metres: f64, wagon_count: usize, goods: Option<Goods>) -> f64 {
    wagon_count as f64
        * (WAGON_FIXED_PRICE + WAGON_PRICE_PER_KILOMETRE * metres / 1000.0)
        * goods.map_or(1.0, Goods::price_factor)
}

/// Inside one yard, whatever they carry.
pub fn move_price(wagon_count: usize) -> f64 {
    wagon_count as f64 * WAGON_MOVE_PRICE
}

/// `condition` goes from 0 to 1.
pub fn contract_pay(price: f64, supply: Supply, condition: f64) -> f64 {
    (price * supply.share() * condition.clamp(SMALLEST_CONDITION, 1.0)).round()
}
