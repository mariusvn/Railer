//! What the player chooses before a trip.

use anyhow::{Context, ensure};
use railer_sim::format::route::RouteFile;
use railer_sim::format::services::TrafficLevel;
use railer_sim::format::track::PlatformId;
use railer_sim::train::StartState;
use railer_sim::trip::PlatformCall;
use railer_train::Handling;
use serde::{Deserialize, Serialize};

use railer_renderer::UniversalTime;
use railer_renderer::scene::Meadow;
use railer_renderer::weather::{Weather, WeatherConditions};

const SECONDS_PER_DAY: f64 = 86_400.0;
/// Of every trip: the sun hardly changes from one year to the next.
const YEAR: i32 = 2026;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TripRequest {
    /// Folder of `content/routes`.
    pub route: String,
    /// File of `content/consists` without its extension, or `<train folder>/<index of the consist>`.
    pub train: String,
    pub origin: PlatformId,
    pub destination: PlatformId,
    /// Platforms to go along on the way, in order. They choose the branch of each switch.
    #[serde(default)]
    pub between: Vec<IntermediateCall>,
    #[serde(default = "default_start_time")]
    pub start_time: String,
    #[serde(default)]
    pub season: Season,
    #[serde(default)]
    pub weather: Weather,
    /// Replaces the usual conditions of `weather`.
    #[serde(default)]
    pub weather_conditions: Option<WeatherConditions>,
    /// Turns off the signal repetition and the speed control.
    #[serde(default)]
    pub safety_systems_isolated: bool,
    #[serde(default)]
    pub train_state: TrainState,
    #[serde(default)]
    pub handling: HandlingChoice,
    /// None unless given: the line is then empty, as scripts expect.
    #[serde(default = "no_traffic")]
    pub traffic: TrafficLevel,
}

/// How the train stands when the trip starts.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrainState {
    #[default]
    Ready,
    Cold,
}

/// Who does the start-up and the resets: the train, or the driver.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HandlingChoice {
    #[default]
    Easy,
    Manual,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct IntermediateCall {
    pub platform: PlatformId,
    #[serde(default = "yes")]
    pub stop: bool,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Season {
    Spring,
    #[default]
    Summer,
    Autumn,
    Winter,
}

pub const DEFAULT_START_TIME: &str = "08:30";

fn default_start_time() -> String {
    DEFAULT_START_TIME.to_owned()
}

fn yes() -> bool {
    true
}

fn no_traffic() -> TrafficLevel {
    TrafficLevel::None
}

impl TripRequest {
    pub fn calls(&self) -> Vec<PlatformCall> {
        let stop = |platform| PlatformCall {
            platform,
            is_stop: true,
        };
        let between = self.between.iter().map(|call| PlatformCall {
            platform: call.platform,
            is_stop: call.stop,
        });
        [stop(self.origin)]
            .into_iter()
            .chain(between)
            .chain([stop(self.destination)])
            .collect()
    }

    pub fn weather_conditions(&self) -> WeatherConditions {
        self.weather_conditions
            .unwrap_or_else(|| self.weather.conditions())
    }

    /// Such as `08:30, summer, clear`.
    pub fn conditions(&self) -> String {
        format!(
            "{}, {}, {}",
            self.start_time,
            self.season.title().to_lowercase(),
            self.weather.title().to_lowercase()
        )
    }
}

impl Season {
    pub const ALL: [Self; 4] = [Self::Spring, Self::Summer, Self::Autumn, Self::Winter];

    pub fn title(self) -> &'static str {
        match self {
            Self::Spring => "Spring",
            Self::Summer => "Summer",
            Self::Autumn => "Autumn",
            Self::Winter => "Winter",
        }
    }

    /// Month and day of the date that stands for the season.
    fn date(self) -> (u32, u32) {
        match self {
            Self::Spring => (4, 15),
            Self::Summer => (7, 15),
            Self::Autumn => (10, 15),
            Self::Winter => (1, 15),
        }
    }

    /// Near the Mediterranean, grass is green and in flower in spring, dry in summer, and green again once
    /// the rains of autumn have come.
    pub fn meadow(self) -> Meadow {
        let [dryness, height, flowers, leaves] = match self {
            Self::Spring => [-0.45, 0.95, 1.0, 0.0],
            Self::Summer => [0.0, 1.0, 0.6, 0.0],
            Self::Autumn => [-0.1, 0.85, 0.12, 0.8],
            Self::Winter => [-0.25, 0.6, 0.0, 2.0],
        };
        Meadow {
            dryness,
            height,
            flowers,
            leaves,
        }
    }

    /// From the local time of a route. On the dates above, summer time only leaves out the winter,
    /// in every country of the northern hemisphere that has it.
    // shortcut: seasons are those of the northern hemisphere, until there is a route south of it.
    pub fn universal_time(self, seconds_since_midnight: f64, route: &RouteFile) -> UniversalTime {
        let summer_hour = if route.has_summer_time && self != Self::Winter {
            1.0
        } else {
            0.0
        };
        let (month, day) = self.date();
        UniversalTime {
            year: YEAR,
            month,
            day,
            hours: seconds_since_midnight / 3600.0 - route.utc_offset_hours - summer_hour,
        }
    }
}

impl TrainState {
    pub const ALL: [Self; 2] = [Self::Ready, Self::Cold];

    pub fn title(self) -> &'static str {
        match self {
            Self::Ready => "Ready",
            Self::Cold => "Cold",
        }
    }

    pub fn explanation(self) -> &'static str {
        match self {
            Self::Ready => "The train is already started up: you can leave at once.",
            Self::Cold => "Everything is off: the train has to be started up first.",
        }
    }

    pub fn start_state(self) -> StartState {
        match self {
            Self::Ready => StartState::Ready,
            Self::Cold => StartState::Cold,
        }
    }
}

impl HandlingChoice {
    pub const ALL: [Self; 2] = [Self::Easy, Self::Manual];

    pub fn title(self) -> &'static str {
        match self {
            Self::Easy => "Easy",
            Self::Manual => "Manual",
        }
    }

    pub fn explanation(self) -> &'static str {
        match self {
            Self::Easy => "The train does its start-up and resets by itself.",
            Self::Manual => "You work every switch and breaker yourself.",
        }
    }

    pub fn handling(self) -> Handling {
        match self {
            Self::Easy => Handling::Easy,
            Self::Manual => Handling::Manual,
        }
    }
}

/// Seconds since midnight, from a time such as `08:30`.
pub fn parse_clock_time(text: &str) -> anyhow::Result<f64> {
    let parse = || {
        let (hours, minutes) = text.split_once(':')?;
        let is_valid = [hours, minutes]
            .iter()
            .all(|part| part.len() == 2 && part.bytes().all(|byte| byte.is_ascii_digit()));
        if !is_valid {
            return None;
        }
        Some((hours.parse::<u32>().ok()?, minutes.parse::<u32>().ok()?))
    };
    let (hours, minutes) = parse()
        .with_context(|| format!("start time: expected HH:MM, such as 08:30, got {text:?}"))?;
    ensure!(
        hours < 24 && minutes < 60,
        "start time: expected a time from 00:00 to 23:59, got {text}"
    );
    Ok(f64::from(hours * 3600 + minutes * 60))
}

/// Such as `08:32:47`.
pub fn format_clock_time(seconds_since_midnight: f64) -> String {
    let seconds = seconds_since_midnight.rem_euclid(SECONDS_PER_DAY) as u32;
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}
