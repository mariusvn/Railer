use anyhow::{Context, ensure};
use glam::{DMat3, DQuat, DVec3};
use serde::Deserialize;

use crate::format::ensure_positive;
use crate::track::{Path, Track, TrackPose};

/// Distances run from the front of the vehicle towards its rear, in metres. The nodes are those of
/// the 3D model.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VehicleShape {
    /// Path of the model in the content packs, such as `vehicles/eaos_wagon`.
    pub model: String,
    pub length: f64,
    pub bogies: Vec<BogieShape>,
    pub bodies: Vec<BodyShape>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BogieShape {
    pub pivot_distance: f64,
    /// Between its two axles.
    pub wheelbase: f64,
    pub wheel_diameter: f64,
    pub node: String,
    /// The front one first.
    pub wheelset_nodes: [String; 2],
}

/// A body rests on two bogies. Two neighbouring bodies can share one, as in the AGC.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyShape {
    /// Indices in `bogies`, counted from 0.
    pub front_bogie: usize,
    pub rear_bogie: usize,
    pub node: String,
}

/// Where every part of a vehicle stands. Heights are those of the top of the rails.
#[derive(Clone, Debug)]
pub struct VehiclePlacement {
    /// Two per bogie, the front one first.
    pub wheelsets: Vec<TrackPose>,
    pub bogies: Vec<TrackPose>,
    /// Halfway between the two pivots.
    pub bodies: Vec<TrackPose>,
}

impl VehicleShape {
    pub fn validate(&self) -> anyhow::Result<()> {
        ensure_positive("length", self.length)?;
        ensure!(!self.bodies.is_empty(), "bodies: expected at least one");
        for (index, bogie) in self.bogies.iter().enumerate() {
            ensure_positive("wheelbase", bogie.wheelbase)
                .and_then(|()| ensure_positive("wheel_diameter", bogie.wheel_diameter))
                .with_context(|| format!("bogie {}", index + 1))?;
            let half_wheelbase = bogie.wheelbase / 2.0;
            ensure!(
                bogie.pivot_distance >= half_wheelbase
                    && bogie.pivot_distance + half_wheelbase <= self.length,
                "bogie {}: its wheels are outside the vehicle",
                index + 1
            );
        }
        for (index, body) in self.bodies.iter().enumerate() {
            let pivot_distance =
                |bogie: usize| self.bogies.get(bogie).map(|bogie| bogie.pivot_distance);
            ensure!(
                pivot_distance(body.front_bogie)
                    .zip(pivot_distance(body.rear_bogie))
                    .is_some_and(|(front, rear)| front < rear),
                "body {}: expected an existing front bogie ahead of an existing rear bogie",
                index + 1
            );
        }
        Ok(())
    }

    /// Whether its bogies and bodies are the same seen from the other end, within 1 cm.
    pub(crate) fn is_symmetric(&self) -> bool {
        let is_close = |first: f64, second: f64| (first - second).abs() <= 0.01;
        let pivot = |index: usize| self.bogies[index].pivot_distance;
        let has_mirrored_bogies = self.bogies.iter().all(|bogie| {
            self.bogies.iter().any(|other| {
                is_close(other.pivot_distance, self.length - bogie.pivot_distance)
                    && is_close(other.wheelbase, bogie.wheelbase)
                    && is_close(other.wheel_diameter, bogie.wheel_diameter)
            })
        });
        has_mirrored_bogies
            && self.bodies.iter().all(|body| {
                self.bodies.iter().any(|other| {
                    is_close(
                        pivot(other.front_bogie),
                        self.length - pivot(body.rear_bogie),
                    ) && is_close(
                        pivot(other.rear_bogie),
                        self.length - pivot(body.front_bogie),
                    )
                })
            })
    }

    /// Distances of the axles from the front, in the order of `VehiclePlacement::wheelsets`.
    pub fn axle_distances(&self) -> impl Iterator<Item = f64> {
        self.bogies.iter().flat_map(|bogie| {
            let half_wheelbase = bogie.wheelbase / 2.0;
            [
                bogie.pivot_distance - half_wheelbase,
                bogie.pivot_distance + half_wheelbase,
            ]
        })
    }

    pub fn place(&self, track: &Track, path: &Path, front_distance: f64) -> VehiclePlacement {
        let wheelsets: Vec<TrackPose> = self
            .axle_distances()
            .map(|axle_distance| path.pose_at(track, front_distance - axle_distance))
            .collect();
        let bogies: Vec<TrackPose> = wheelsets
            .as_chunks()
            .0
            .iter()
            .map(|&[front, rear]| supported_by(front, rear))
            .collect();
        let bodies = self
            .bodies
            .iter()
            .map(|body| supported_by(bogies[body.front_bogie], bogies[body.rear_bogie]))
            .collect();
        VehiclePlacement {
            wheelsets,
            bogies,
            bodies,
        }
    }
}

/// A rigid part held at both ends: it stands halfway, along the line between them, and leans by
/// the average of the two.
fn supported_by(front: TrackPose, rear: TrackPose) -> TrackPose {
    let forward = (front.position - rear.position).normalize();
    let average_up = front.orientation * DVec3::Y + rear.orientation * DVec3::Y;
    let left = average_up.cross(forward).normalize();
    TrackPose {
        position: (front.position + rear.position) / 2.0,
        orientation: DQuat::from_mat3(&DMat3::from_cols(left, forward.cross(left), forward)),
    }
}
