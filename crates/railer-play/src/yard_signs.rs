//! Names of the yard tracks on posts at their entrances, and numbers painted on the wagons.

use std::collections::{BTreeMap, BTreeSet};

use glam::{DVec3, Quat, Vec3};
use gltf::image::{Data as ImageData, Format as ImageFormat};
use railer_renderer::scene::{InstanceLight, ModelId, ModelInstance};
use railer_renderer::{ModelData, ModelSink};
use railer_sim::format::track::{NodeKind, SegmentEnd, TrackFile};
use railer_sim::format::yard::YardFile;
use railer_sim::track::Track;

use crate::sign_painter::{STATION_COLORS, SignPainter};
use crate::simulation::{PlacedVehicle, Simulation};

/// Apart from the instances of trains, objects and furniture.
const SIGN_INSTANCES: u64 = 0xFFFD << 48;
const NUMBER_INSTANCES: u64 = 0xFFFC << 48;

/// Metres from the axis of the track to the post.
const POST_OFFSET: f64 = 2.2;
/// Reaches below the rails, down to the ground.
const POST: [Vec3; 2] = [Vec3::new(-0.03, -0.6, -0.03), Vec3::new(0.03, 1.2, 0.03)];
const SIGN_PLATE: [Vec3; 2] = [Vec3::new(-0.3, 1.19, -0.01), Vec3::new(0.3, 1.59, 0.01)];
const NUMBER_PLATE: [Vec3; 2] = [
    Vec3::new(-0.8, -0.175, -0.005),
    Vec3::new(0.8, 0.175, 0.005),
];
// shortcut: where the number stands fits the Eaos, the only type with a code. Put it in the file of
// the vehicle once another type has one.
/// Metres from the axis of the wagon: 2 cm outside the ribs of the Eaos (1.505 m).
const NUMBER_ACROSS: f64 = 1.53;
/// Above the rails.
const NUMBER_HEIGHT: f64 = 1.9;
/// From the middle of the wagon.
const NUMBER_ALONG: f64 = 4.6;
const NUMBER_DRAWN_DISTANCE: f64 = 300.0;
const PIXELS_PER_METRE: f32 = 600.0;

/// A post at each end of a named track that leads to switches.
pub fn sign_instances(
    track: &Track,
    track_file: &TrackFile,
    yard: &YardFile,
    models: &mut impl ModelSink,
) -> Vec<ModelInstance> {
    let mut painter = SignPainter::new();
    let grey = ImageData {
        pixels: [0x55, 0x58, 0x5c, 0xff].repeat(16),
        format: ImageFormat::R8G8B8A8,
        width: 4,
        height: 4,
    };
    let [low, high] = POST;
    let Some(post) = add(models, ModelData::plate("yard post", grey, low, high)) else {
        return Vec::new();
    };
    let mut plates = BTreeMap::new();
    let mut instances = Vec::new();
    for siding in yard.sidings.iter().filter(|siding| !siding.is_kept_clear) {
        let Some(segment) = track.segment(siding.segment) else {
            continue;
        };
        let text = sign_text(&siding.name);
        let plate = *plates.entry(text.to_owned()).or_insert_with(|| {
            let identifier = format!("yard sign: {text}");
            add(models, plate(&mut painter, &identifier, text, SIGN_PLATE))
        });
        let ends = [
            (siding.start_distance, SegmentEnd::Start(siding.segment)),
            (siding.end_distance, SegmentEnd::End(siding.segment)),
        ];
        for (distance, end) in ends {
            if !leads_to_switch(track_file, end) {
                continue;
            }
            let pose = segment.pose_at(distance);
            let forward = pose.forward();
            for model in [Some(post), plate].into_iter().flatten() {
                instances.push(instance(
                    SIGN_INSTANCES | instances.len() as u64,
                    model,
                    pose.position + pose.orientation * DVec3::X * POST_OFFSET,
                    Quat::from_rotation_y(forward.x.atan2(forward.z) as f32),
                ));
            }
        }
    }
    instances
}

/// The numbers painted so far, one model each.
#[derive(Default)]
pub struct WagonNumbers {
    painter: Option<SignPainter>,
    /// Nothing for those that failed.
    plates: BTreeMap<String, Option<ModelId>>,
    missing: BTreeSet<String>,
}

impl WagonNumbers {
    /// On both long sides of the wagons near the viewer. A number seen for the first time shows once
    /// `load_missing` has run.
    pub fn add_instances(
        &mut self,
        placed_vehicles: &[PlacedVehicle],
        simulation: &Simulation,
        viewer: DVec3,
        instances: &mut Vec<ModelInstance>,
    ) {
        for placed in placed_vehicles {
            let Some(body) = placed.placement.bodies.first() else {
                continue;
            };
            if body.position.distance(viewer) > NUMBER_DRAWN_DISTANCE {
                continue;
            }
            let Some(vehicle) = simulation
                .world
                .trains
                .get(&placed.train)
                .and_then(|train| train.vehicles.get(placed.vehicle_index))
            else {
                continue;
            };
            let (Some(label), Some(id)) = (vehicle.label(), vehicle.id) else {
                continue;
            };
            let Some(plate) = self.plates.get(&label) else {
                self.missing.insert(label);
                continue;
            };
            let Some(plate) = *plate else {
                continue;
            };
            // The image faces of a plate look along Z: turned to look across the wagon.
            let orientation =
                body.orientation.as_quat() * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
            for (index, side) in [1.0, -1.0].into_iter().enumerate() {
                let offset = DVec3::new(side * NUMBER_ACROSS, NUMBER_HEIGHT, side * NUMBER_ALONG);
                instances.push(instance(
                    NUMBER_INSTANCES | (u64::from(id.0) << 1) | index as u64,
                    plate,
                    body.position + body.orientation * offset,
                    orientation,
                ));
            }
        }
    }

    pub fn load_missing(&mut self, models: &mut impl ModelSink) {
        for label in std::mem::take(&mut self.missing) {
            let painter = self.painter.get_or_insert_with(SignPainter::new);
            let identifier = format!("wagon number: {label}");
            let model = add(models, plate(painter, &identifier, &label, NUMBER_PLATE));
            self.plates.insert(label, model);
        }
    }
}

/// `A1` for `Nîmes A1`.
fn sign_text(name: &str) -> &str {
    name.rsplit_once(' ').map_or(name, |(_, last)| last)
}

/// Through the joints, from this end of a segment.
fn leads_to_switch(track_file: &TrackFile, mut end: SegmentEnd) -> bool {
    // Bounded: a loop of joints would never end.
    for _ in 0..track_file.segments.len() {
        let node = track_file
            .nodes
            .iter()
            .find(|node| node.kind.segment_ends().contains(&end));
        match node.map(|node| node.kind) {
            Some(NodeKind::Switch { .. }) => return true,
            Some(NodeKind::Joint(first, second)) => {
                end = match if first == end { second } else { first } {
                    SegmentEnd::Start(segment) => SegmentEnd::End(segment),
                    SegmentEnd::End(segment) => SegmentEnd::Start(segment),
                };
            }
            _ => return false,
        }
    }
    false
}

fn plate(
    painter: &mut SignPainter,
    identifier: &str,
    text: &str,
    [low, high]: [Vec3; 2],
) -> ModelData {
    let pixels =
        [high.x - low.x, high.y - low.y].map(|metres| (metres * PIXELS_PER_METRE).round() as usize);
    let image = painter.paint(text, pixels, &STATION_COLORS);
    ModelData::plate(identifier, image, low, high)
}

fn add(models: &mut impl ModelSink, model: ModelData) -> Option<ModelId> {
    models
        .add(model)
        .inspect_err(|error| log::warn!("yard sign: {error:#}"))
        .ok()
}

fn instance(instance_id: u64, model: ModelId, position: DVec3, orientation: Quat) -> ModelInstance {
    ModelInstance {
        instance_id,
        model,
        node: None,
        position,
        orientation,
        scale: Vec3::ONE,
        light: InstanceLight::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_shows_the_last_word_of_the_name() {
        assert_eq!(sign_text("Nîmes A1"), "A1");
        assert_eq!(sign_text("Le Grau du Roi B2"), "B2");
        assert_eq!(sign_text("Depot"), "Depot");
    }
}
