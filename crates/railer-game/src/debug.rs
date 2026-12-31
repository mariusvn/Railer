//! Shortcuts to test the game: money, contracts, time, weather and safety systems.

use anyhow::{Context, ensure};
use railer_renderer::weather::Weather;
use serde::Deserialize;

use crate::driving::ControlChange;
use crate::game::{GameState, Screen};

pub const TIME_SPEEDS: [f64; 4] = [1.0, 2.0, 5.0, 10.0];
const LONGEST_SKIP_SECONDS: f64 = 6.0 * 3600.0;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DebugCommand {
    /// Euros, below zero to take some away.
    AddMoney(f64),
    /// The first contract of a company, or the service in free driving, ends at once.
    FinishContract,
    SkipSeconds(f64),
    /// One of `TIME_SPEEDS`.
    TimeSpeed(f64),
    Weather(Weather),
    SafetySystemsIsolated(bool),
}

impl GameState {
    pub fn debug(&mut self, command: DebugCommand) -> anyhow::Result<()> {
        ensure!(
            self.current_trip.is_some() && self.screen != Screen::Loading,
            "no trip on a route is running"
        );
        ensure!(!self.is_jumping(), "you are on your way elsewhere");
        match command {
            DebugCommand::AddMoney(amount) => {
                ensure!(amount.is_finite(), "add_money: expected a number");
                let company = self.company.as_mut().context("Only with a company")?;
                company.money = (company.money + amount).max(0.0);
                self.save_company()
            }
            DebugCommand::FinishContract => {
                self.fast_run = None;
                if self.company.is_none() {
                    return self.simulation.complete_mission();
                }
                self.simulation.complete_contract()?;
                self.show_contract_report();
                Ok(())
            }
            DebugCommand::SkipSeconds(seconds) => {
                ensure!(
                    seconds > 0.0 && seconds <= LONGEST_SKIP_SECONDS,
                    "skip_seconds: expected a number up to {LONGEST_SKIP_SECONDS}, got {seconds}"
                );
                self.skip_time(seconds)
            }
            DebugCommand::TimeSpeed(speed) => {
                ensure!(
                    TIME_SPEEDS.contains(&speed),
                    "time_speed: expected one of {TIME_SPEEDS:?}, got {speed}"
                );
                self.simulation.time_speed = speed;
                Ok(())
            }
            DebugCommand::Weather(weather) => {
                self.set_weather(weather.conditions());
                Ok(())
            }
            DebugCommand::SafetySystemsIsolated(are_isolated) => {
                self.change_controls(ControlChange {
                    safety_systems_isolated: Some(are_isolated),
                    ..Default::default()
                })
            }
        }
    }
}
