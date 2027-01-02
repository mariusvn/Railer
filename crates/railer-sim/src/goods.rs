//! What the wagons carry: see "Goods" in docs/PLAN.md. First guesses, to be set again on real trips.

use serde::{Deserialize, Serialize};

use crate::load_condition::LossCause;

/// What the weakness of the goods makes of a loss, and what the others make of it.
const WEAK_SENSITIVITY: f64 = 1.5;
const STURDY_SENSITIVITY: f64 = 0.5;

/// Named by the `loads` of the wagons that can take them, and by the consists.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum Goods {
    Ballast,
    Coal,
    Containers,
    Fruit,
    Fuel,
    Gas,
    Logs,
    MilitaryVehicles,
    Scrap,
    SteelCoils,
    Wheat,
}

struct Profile {
    name: &'static str,
    /// Of the price of an empty wagon.
    price_factor: f64,
    /// At most one, so that it can be remembered. `HardBraking` holds for emergencies too.
    weakness: Option<LossCause>,
}

impl Goods {
    fn profile(self) -> Profile {
        let (name, price_factor, weakness) = match self {
            Self::Ballast => ("ballast", 1.4, None),
            Self::Coal => ("coal", 1.4, None),
            Self::Scrap => ("scrap", 1.5, None),
            Self::Wheat => ("wheat", 1.6, None),
            Self::Logs => ("logs", 1.6, Some(LossCause::SideForce)),
            Self::Containers => ("containers", 1.7, Some(LossCause::Shock)),
            Self::Fuel => ("fuel", 1.9, Some(LossCause::HardBraking)),
            Self::SteelCoils => ("steel coils", 1.9, Some(LossCause::HardBraking)),
            Self::Fruit => ("fruit", 2.5, Some(LossCause::Time)),
            Self::Gas => ("gas", 2.5, Some(LossCause::Shock)),
            Self::MilitaryVehicles => ("military vehicles", 3.0, Some(LossCause::SideForce)),
        };
        Profile {
            name,
            price_factor,
            weakness,
        }
    }

    pub fn name(self) -> &'static str {
        self.profile().name
    }

    pub fn price_factor(self) -> f64 {
        self.profile().price_factor
    }

    /// Whether they lose value on the way, however well they are driven.
    pub fn spoils(self) -> bool {
        self.profile().weakness == Some(LossCause::Time)
    }

    /// Multiplies the losses of this cause.
    pub fn sensitivity(self, cause: LossCause) -> f64 {
        let cause = match cause {
            LossCause::EmergencyBraking => LossCause::HardBraking,
            other => other,
        };
        if self.profile().weakness == Some(cause) {
            WEAK_SENSITIVITY
        } else {
            STURDY_SENSITIVITY
        }
    }
}
