//! `cab.ron`, beside `cab.glb`: where the driver sits, and what the nodes of the model stand for.
//!
//! The cab has the origin and the axes of the leading body of its vehicle: X left, Y up, Z forward.

use anyhow::{Context, ensure};
use glam::Vec3;
use railer_sim::format::ContentFile;
use ron::extensions::Extensions;
use serde::Deserialize;

use super::parts::{PartFunction, PartKind};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CabFile {
    #[serde(rename = "version")]
    _version: u32,
    /// Between the eyes of the seated driver.
    pub eye_point: Vec3,
    /// Middle of the edge of the desk, on the side of the driver, a little below its top. The desk goes
    /// from there to the front, and hides the windows from what is below it.
    #[serde(default)]
    pub desk_edge: Option<Vec3>,
    /// For a cab with a second driving post, which looks towards the rear: used when the rear end
    /// leads, and the cab then never turns around. In the same axes.
    #[serde(default)]
    pub rear_post: Option<RearPost>,
    /// Nodes of the vehicle model left out in the cab view, with all they carry but the wipers.
    #[serde(default)]
    pub hidden_exterior_nodes: Vec<String>,
    pub parts: Vec<PartSettings>,
}

/// See `eye_point` and `desk_edge` of `CabFile`.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RearPost {
    pub eye_point: Vec3,
    #[serde(default)]
    pub desk_edge: Option<Vec3>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartSettings {
    pub node: String,
    /// See `PartFunction::position` for what stands at its start and at its end.
    pub movement: Movement,
    pub represents: PartFunction,
    /// Only for a gauge: the values shown at the start and at the end of its movement, in the units
    /// of `PartFunction::value`.
    #[serde(default)]
    pub value_range: Option<(f64, f64)>,
}

/// From the place of the node in the model, in its own axes.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Movement {
    None,
    Rotation {
        axis: Vec3,
        start_degrees: f32,
        end_degrees: f32,
    },
    Translation {
        axis: Vec3,
        start_metres: f32,
        end_metres: f32,
    },
    /// Along X, Y or Z.
    Scale {
        axis: Vec3,
        start: f32,
        end: f32,
    },
}

impl ContentFile for CabFile {
    /// Version 2 adds `Control` and `Value`. Version 1 reads the same way.
    const VERSION: u32 = 2;

    fn parse_version(_version: u32, text: &str) -> anyhow::Result<Self> {
        ron::Options::default()
            .with_default_extension(Extensions::IMPLICIT_SOME)
            .from_str(text)
            .map_err(|error| anyhow::anyhow!("line {}: {}", error.span.start.line, error.code))
    }

    fn validate(&self) -> anyhow::Result<()> {
        ensure!(
            self.eye_point.is_finite(),
            "eye_point: expected finite numbers"
        );
        ensure!(
            self.desk_edge.is_none_or(Vec3::is_finite),
            "desk_edge: expected finite numbers"
        );
        ensure!(
            self.rear_post.is_none_or(|post| {
                post.eye_point.is_finite() && post.desk_edge.is_none_or(Vec3::is_finite)
            }),
            "rear_post: expected finite numbers"
        );
        for (index, part) in self.parts.iter().enumerate() {
            part.validate()
                .and_then(|()| {
                    ensure!(
                        self.parts[..index]
                            .iter()
                            .all(|other| other.node != part.node),
                        "node: already used by another part"
                    );
                    Ok(())
                })
                .with_context(|| format!("part {} ({:?})", index + 1, part.node))?;
        }
        Ok(())
    }
}

impl PartSettings {
    fn validate(&self) -> anyhow::Result<()> {
        self.movement.validate().context("movement")?;
        if let PartFunction::Unused { places, .. } = self.represents {
            ensure!(places >= 2, "represents: places: expected 2 or more");
        }
        let is_moving_gauge =
            self.represents.kind() == PartKind::Gauge && !matches!(self.movement, Movement::None);
        // What a declared value needs depends on its train: checked when the cab is loaded.
        if matches!(self.represents, PartFunction::Value(_)) && self.value_range.is_none() {
            return Ok(());
        }
        match self.value_range {
            Some((start, end)) => ensure!(
                is_moving_gauge && start.is_finite() && end.is_finite() && start != end,
                "value_range: expected two different numbers, on a gauge that moves"
            ),
            None => ensure!(
                !is_moving_gauge,
                "value_range: expected the values at both ends of the movement, as (start, end)"
            ),
        }
        Ok(())
    }
}

impl Movement {
    fn validate(&self) -> anyhow::Result<()> {
        let (axis, start, end) = match *self {
            Self::None => return Ok(()),
            Self::Rotation {
                axis,
                start_degrees,
                end_degrees,
            } => (axis, start_degrees, end_degrees),
            Self::Translation {
                axis,
                start_metres,
                end_metres,
            } => (axis, start_metres, end_metres),
            Self::Scale { axis, start, end } => {
                ensure!(
                    start >= 0.0 && end >= 0.0,
                    "Scale: expected factors of 0 or more"
                );
                ensure!(
                    axis.to_array().iter().filter(|part| **part != 0.0).count() == 1,
                    "axis: expected (1, 0, 0), (0, 1, 0) or (0, 0, 1) for a Scale"
                );
                (axis, start, end)
            }
        };
        ensure!(
            axis.is_finite() && axis.length_squared() > 0.0,
            "axis: expected a direction, got {axis}"
        );
        ensure!(
            start.is_finite() && end.is_finite(),
            "expected finite numbers at both ends"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use railer_sim::format::parse;

    use super::*;

    #[test]
    fn faulty_cabs_are_refused_with_the_faulty_part() {
        let valid_cab = r#"(
            version: 1,
            eye_point: (0, 2.5, 11),
            desk_edge: (0, 2.1, 11.3),
            hidden_exterior_nodes: ["car_m1"],
            parts: [
                (
                    node: "lever_power",
                    movement: Rotation(axis: (1, 0, 0), start_degrees: -30, end_degrees: 30),
                    represents: PowerLever,
                ),
                (
                    node: "bar_voltage",
                    movement: Scale(axis: (0, 1, 0), start: 0, end: 1),
                    represents: LineVoltage,
                    value_range: (0, 2000),
                ),
                (node: "lamp_doors", movement: None, represents: DoorsLamp),
                (node: "switch_battery", movement: None, represents: Control("battery")),
                (node: "lamp_battery", movement: None, represents: Value("battery_on")),
            ],
        )"#;
        let cab = parse::<CabFile>(valid_cab).unwrap();
        assert!(matches!(cab.parts[2].movement, Movement::None));

        for (valid_text, faulty_text, expected_message) in [
            (
                "bar_voltage",
                "lever_power",
                "part 2 (\"lever_power\"): node",
            ),
            ("axis: (1, 0, 0)", "axis: (0, 0, 0)", "movement: axis"),
            (
                "value_range: (0, 2000),",
                "",
                "part 2 (\"bar_voltage\"): value_range",
            ),
            ("represents: PowerLever", "represents: Speed", "part 1"),
            ("PowerLever", "PowerLevers", "PowerLevers"),
            (
                "Control(\"battery\")",
                "Control(\"battery\"), value_range: (0, 1)",
                "part 4 (\"switch_battery\"): value_range",
            ),
        ] {
            assert!(valid_cab.contains(valid_text), "{valid_text}");
            let error = parse::<CabFile>(&valid_cab.replacen(valid_text, faulty_text, 1))
                .expect_err(faulty_text);
            let message = format!("{error:#}");
            assert!(message.contains(expected_message), "{message}");
        }
    }
}
