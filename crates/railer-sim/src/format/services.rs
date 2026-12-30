//! `content/routes/<route>/services.ron`: which trains run on a route, between which stations, and when.

use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};

use super::{ContentFile, from_ron};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ServicesFile {
    pub version: u32,
    pub services: Vec<Service>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Service {
    pub name: String,
    /// A file of `content/consists`, without its extension.
    pub train: String,
    /// In order, all of them stops.
    pub stations: Vec<String>,
    #[serde(default = "yes")]
    pub is_both_ways: bool,
    /// `HH:MM`, the first train of the way out.
    pub first_departure: String,
    /// `HH:MM`, no train of the way out starts after it.
    pub last_departure: String,
    pub interval_minutes: u32,
    #[serde(default)]
    pub busy_hours: Vec<BusyHours>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BusyHours {
    /// `HH:MM`, included.
    pub from: String,
    /// `HH:MM`, excluded.
    pub to: String,
    pub interval_minutes: u32,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrafficLevel {
    None,
    Light,
    #[default]
    Normal,
    Heavy,
}

/// One train of a day: `service` is an index in `ServicesFile::services`.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct Departure {
    pub service: usize,
    pub is_reversed: bool,
    pub departure_seconds: f64,
}

fn yes() -> bool {
    true
}

impl TrafficLevel {
    pub const ALL: [Self; 4] = [Self::None, Self::Light, Self::Normal, Self::Heavy];

    pub fn title(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Light => "Light",
            Self::Normal => "Normal",
            Self::Heavy => "Heavy",
        }
    }

    pub fn explanation(self) -> &'static str {
        match self {
            Self::None => "You are alone on the line.",
            Self::Light => "One train in two.",
            Self::Normal => "The usual service.",
            Self::Heavy => "The usual service, with the busy hours all day.",
        }
    }
}

impl ServicesFile {
    /// Every departure of a day, by time then service. Empty for `TrafficLevel::None`.
    pub fn departures(&self, level: TrafficLevel) -> Vec<Departure> {
        if level == TrafficLevel::None {
            return Vec::new();
        }
        let mut departures: Vec<Departure> = self
            .services
            .iter()
            .enumerate()
            .flat_map(|(service_index, service)| {
                service.departure_times(level).into_iter().map(
                    move |(is_reversed, departure_seconds)| Departure {
                        service: service_index,
                        is_reversed,
                        departure_seconds,
                    },
                )
            })
            .collect();
        departures.sort_by(|first, second| {
            first
                .departure_seconds
                .total_cmp(&second.departure_seconds)
                .then(first.service.cmp(&second.service))
        });
        departures
    }
}

impl Service {
    /// `(is_reversed, seconds since midnight)`.
    fn departure_times(&self, level: TrafficLevel) -> Vec<(bool, f64)> {
        let outbound = self.start_times(level);
        let mut directions = Vec::new();
        if self.is_both_ways {
            let reversed = outbound
                .iter()
                .map(|&seconds| seconds + self.interval_seconds_at(seconds, level) / 2.0)
                .collect();
            directions.push((true, reversed));
        }
        directions.push((false, outbound));

        directions
            .into_iter()
            .flat_map(|(is_reversed, seconds)| {
                let kept: Vec<f64> = if level == TrafficLevel::Light {
                    seconds.into_iter().step_by(2).collect()
                } else {
                    seconds
                };
                kept.into_iter()
                    .map(move |departure| (is_reversed, departure))
            })
            .collect()
    }

    fn start_times(&self, level: TrafficLevel) -> Vec<f64> {
        let last = clock_seconds(&self.last_departure);
        let mut times = Vec::new();
        let mut time = clock_seconds(&self.first_departure);
        while time <= last {
            times.push(time);
            time += self.interval_seconds_at(time, level);
        }
        times
    }

    fn interval_seconds_at(&self, seconds: f64, level: TrafficLevel) -> f64 {
        let base = f64::from(self.interval_minutes) * 60.0;
        let busy_intervals = self.busy_hours.iter().map(|hours| {
            (
                clock_seconds(&hours.from),
                clock_seconds(&hours.to),
                f64::from(hours.interval_minutes) * 60.0,
            )
        });
        if level == TrafficLevel::Heavy {
            return busy_intervals
                .map(|(_, _, interval)| interval)
                .fold(base, f64::min);
        }
        busy_intervals
            .clone()
            .find(|(from, to, _)| (*from..*to).contains(&seconds))
            .map_or(base, |(_, _, interval)| interval)
    }

    fn validate(&self) -> anyhow::Result<()> {
        ensure!(!self.name.trim().is_empty(), "name: expected some text");
        ensure!(
            !self.train.trim().is_empty(),
            "train: expected the name of a file in content/consists"
        );
        ensure!(
            self.stations.len() >= 2,
            "stations: expected at least two, got {}",
            self.stations.len()
        );
        for pair in self.stations.windows(2) {
            ensure!(
                pair[0] != pair[1],
                "stations: {:?} comes twice in a row",
                pair[0]
            );
        }
        let first = parse_clock("first_departure", &self.first_departure)?;
        let last = parse_clock("last_departure", &self.last_departure)?;
        ensure!(
            first <= last,
            "first_departure: expected a time not after last_departure"
        );
        ensure_interval("interval_minutes", self.interval_minutes)?;
        for hours in &self.busy_hours {
            let from = parse_clock("busy_hours: from", &hours.from)?;
            let to = parse_clock("busy_hours: to", &hours.to)?;
            ensure!(
                from < to,
                "busy_hours: from {} is not before to {}",
                hours.from,
                hours.to
            );
            ensure_interval("busy_hours: interval_minutes", hours.interval_minutes)?;
        }
        Ok(())
    }
}

fn ensure_interval(name: &str, minutes: u32) -> anyhow::Result<()> {
    ensure!(minutes >= 5, "{name}: expected at least 5, got {minutes}");
    Ok(())
}

fn parse_clock(name: &str, text: &str) -> anyhow::Result<f64> {
    let is_digits = |part: &str| part.len() == 2 && part.bytes().all(|byte| byte.is_ascii_digit());
    let (hours, minutes) = text
        .split_once(':')
        .filter(|(hours, minutes)| is_digits(hours) && is_digits(minutes))
        .and_then(|(hours, minutes)| {
            Some((hours.parse::<u32>().ok()?, minutes.parse::<u32>().ok()?))
        })
        .with_context(|| format!("{name}: expected HH:MM, such as 06:00, got {text:?}"))?;
    ensure!(
        hours < 24 && minutes < 60,
        "{name}: expected a time from 00:00 to 23:59, got {text:?}"
    );
    Ok(f64::from(hours * 3600 + minutes * 60))
}

/// Only for times already checked by `ServicesFile::validate`.
fn clock_seconds(text: &str) -> f64 {
    parse_clock("time", text).expect("times are checked by ServicesFile::validate")
}

impl ContentFile for ServicesFile {
    const VERSION: u32 = 1;

    fn parse_version(_version: u32, text: &str) -> anyhow::Result<Self> {
        from_ron(text)
    }

    fn validate(&self) -> anyhow::Result<()> {
        for service in &self.services {
            service
                .validate()
                .with_context(|| format!("service {:?}", service.name))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::parse;

    const ONE_SERVICE: &str = r#"(
        version: 1,
        services: [(
            name: "Test",
            train: "z27500_4_cars",
            stations: ["A", "B"],
            first_departure: "06:00",
            last_departure: "08:00",
            interval_minutes: 60,
            busy_hours: [(from: "06:30", to: "07:00", interval_minutes: 30)],
        )],
    )"#;

    #[test]
    fn way_back_starts_half_an_interval_after_the_way_out() {
        let file: ServicesFile = parse(ONE_SERVICE).unwrap();
        let departures: Vec<(bool, f64)> = file
            .departures(TrafficLevel::Normal)
            .iter()
            .map(|departure| (departure.is_reversed, departure.departure_seconds))
            .collect();
        assert_eq!(departures.len(), 6);
        assert_eq!(departures[0], (false, 6.0 * 3600.0));
        assert_eq!(departures[1], (true, 6.0 * 3600.0 + 1800.0));
    }

    #[test]
    fn levels_keep_one_in_two_or_use_the_shortest_interval() {
        let file: ServicesFile = parse(ONE_SERVICE).unwrap();
        assert!(file.departures(TrafficLevel::None).is_empty());
        assert_eq!(file.departures(TrafficLevel::Light).len(), 4);
        assert_eq!(file.departures(TrafficLevel::Heavy).len(), 10);
    }
}
