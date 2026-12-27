//! `vehicle.ron`: shape, masses, resistance and equipment of a vehicle.

use anyhow::{Context, ensure};
use serde::Deserialize;

use super::{ContentFile, ensure_not_negative, ensure_positive, from_ron};
use crate::equipment::EquipmentSettings;
use crate::train::{DoorSettings, VehicleShape};
use crate::world::STEP_SECONDS;

/// Stiffness of a coupler times the square of the step, divided by the mass of the vehicle. The
/// simulation is unstable from about 0.3.
const LARGEST_STIFFNESS_RATIO: f64 = 0.25;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VehicleFile {
    pub version: u32,
    pub name: String,
    pub empty_mass_kilograms: f64,
    #[serde(default)]
    pub payload_kilograms: f64,
    /// Rotating parts resist acceleration as if the vehicle were this many times heavier.
    pub rotating_mass_factor: f64,
    /// From 0, a wagon, to 1.
    pub motor_axle_mass_share: f64,
    pub running_resistance: RunningResistance,
    pub coupler: CouplerSettings,
    /// Missing when the vehicle sets no limit of its own.
    #[serde(default)]
    pub maximum_speed_kilometres_per_hour: Option<f64>,
    /// Missing on a vehicle without passenger doors.
    #[serde(default)]
    pub doors: Option<DoorSettings>,
    /// Runs in this order.
    pub equipment: Vec<EquipmentSettings>,
    pub shape: VehicleShape,
}

/// On straight and level track, with the speed in km/h.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunningResistance {
    /// N per tonne.
    pub constant_per_tonne: f64,
    /// N per tonne, per km/h.
    pub linear_per_tonne: f64,
    /// N per (km/h)², whatever the mass.
    pub quadratic: f64,
}

/// One end of the vehicle, the same at the front and at the rear.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CouplerSettings {
    /// Free movement that this end adds between pushing and pulling.
    pub slack_metres: f64,
    /// N per metre. Buffers only push, the draw gear only pulls.
    pub buffer_stiffness: f64,
    pub draw_stiffness: f64,
}

impl ContentFile for VehicleFile {
    const VERSION: u32 = 1;

    fn parse_version(_version: u32, text: &str) -> anyhow::Result<Self> {
        from_ron(text)
    }

    fn validate(&self) -> anyhow::Result<()> {
        ensure!(!self.name.trim().is_empty(), "name: expected some text");
        ensure_positive("empty_mass_kilograms", self.empty_mass_kilograms)?;
        ensure_not_negative("payload_kilograms", self.payload_kilograms)?;
        ensure!(
            self.rotating_mass_factor.is_finite() && self.rotating_mass_factor >= 1.0,
            "rotating_mass_factor: expected 1 or a number above it, got {}",
            self.rotating_mass_factor
        );
        ensure!(
            (0.0..=1.0).contains(&self.motor_axle_mass_share),
            "motor_axle_mass_share: expected a number from 0 to 1, got {}",
            self.motor_axle_mass_share
        );
        self.running_resistance
            .validate()
            .context("running_resistance")?;
        self.coupler
            .validate(self.empty_mass_kilograms)
            .context("coupler")?;
        if let Some(maximum_speed) = self.maximum_speed_kilometres_per_hour {
            ensure_positive("maximum_speed_kilometres_per_hour", maximum_speed)?;
        }
        if let Some(doors) = &self.doors {
            doors.validate().context("doors")?;
        }
        for (index, equipment) in self.equipment.iter().enumerate() {
            equipment
                .validate()
                .with_context(|| format!("equipment {}", index + 1))?;
        }
        self.shape.validate().context("shape")
    }
}

impl RunningResistance {
    fn validate(&self) -> anyhow::Result<()> {
        ensure_not_negative("constant_per_tonne", self.constant_per_tonne)?;
        ensure_not_negative("linear_per_tonne", self.linear_per_tonne)?;
        ensure_not_negative("quadratic", self.quadratic)
    }
}

impl CouplerSettings {
    fn validate(&self, vehicle_mass_kilograms: f64) -> anyhow::Result<()> {
        ensure_not_negative("slack_metres", self.slack_metres)?;
        let largest_stiffness =
            LARGEST_STIFFNESS_RATIO * vehicle_mass_kilograms / STEP_SECONDS.powi(2);
        for (name, stiffness) in [
            ("buffer_stiffness", self.buffer_stiffness),
            ("draw_stiffness", self.draw_stiffness),
        ] {
            ensure_positive(name, stiffness)?;
            ensure!(
                stiffness <= largest_stiffness,
                "{name}: expected at most {largest_stiffness:.0} for a vehicle of this mass, got {stiffness}"
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::parse;

    #[test]
    fn faulty_vehicles_are_refused_with_the_faulty_field() {
        let valid_vehicle = include_str!("../../../../content/vehicles/z27500/vehicle.ron");
        parse::<VehicleFile>(valid_vehicle).unwrap();

        for (valid_text, faulty_text, expected_message) in [
            (
                "payload_kilograms: 12400",
                "payload_kilograms: -1",
                "payload_kilograms",
            ),
            (
                "rotating_mass_factor: 1.06",
                "rotating_mass_factor: 0.06",
                "rotating_mass_factor",
            ),
            (
                "motor_axle_mass_share: 0.4",
                "motor_axle_mass_share: 40",
                "motor_axle_mass_share",
            ),
            (
                "quadratic: 0.45",
                "quadratic: NaN",
                "running_resistance: quadratic",
            ),
            (
                "buffer_stiffness: 3e7",
                "buffer_stiffness: 3e9",
                "coupler: buffer_stiffness: expected at most 381500000",
            ),
            (
                "efficiency: 0.85",
                "efficiency: 85",
                "equipment 2: ElectricTraction: efficiency",
            ),
            (
                "full_above_kilometres_per_hour: 20",
                "full_above_kilometres_per_hour: 15",
                "electric_brake: full_above_kilometres_per_hour",
            ),
            (
                "fill_seconds: 4",
                "fill_seconds: 0",
                "equipment 3: AirBrake: fill_seconds",
            ),
            ("TrackBrake(", "TrackBrakes(", "TrackBrakes"),
        ] {
            assert!(valid_vehicle.contains(valid_text), "{valid_text}");
            let error = parse::<VehicleFile>(&valid_vehicle.replacen(valid_text, faulty_text, 1))
                .expect_err(faulty_text);
            let message = format!("{error:#}");
            assert!(message.contains(expected_message), "{message}");
        }
    }
}
