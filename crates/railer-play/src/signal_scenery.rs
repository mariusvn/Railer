//! The signals of a route as the renderer shows them: their models, what is written on their plates,
//! and their lamps, which follow the signalling.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, TryRecvError};
use std::thread;
use std::time::Duration;

use glam::{DVec3, Vec3};
use railer_sim::format::track::{SignalId, TrackFile};
use railer_sim::signals::Signalling;
use railer_sim::track::Track;

use crate::sign_painter::{SignColors, SignPainter};
use railer_renderer::night::Darkness;
use railer_renderer::scene::{InstanceLight, Lamp, ModelId, ModelInstance, SignalLight};
use railer_renderer::{ModelData, ModelSink, read_model_file};
use railer_scenery::processor_cores::give_way;
use railer_scenery::signal_placement::{Part, Placement, TextPlace, place_signals, signal_model};

/// Apart from the instances of trains, of placed objects and of the furniture.
const SIGNAL_INSTANCES: u64 = 0xFFFD << 48;
/// Metres from the camera, for the masts and the heads then for what is small.
const TALL_RANGE: f64 = 3000.0;
const SMALL_RANGE: f64 = 500.0;
const SMALL_PARTS: [&str; 3] = ["plate_", "crocodile", "balises"];
/// Beyond, a lit lens is not drawn.
const LIGHT_RANGE: f64 = 5000.0;

/// Pixels in a metre of plate. Twice what one needs, because those of the gantries are larger.
const TEXT_RESOLUTION: f32 = 1000.0;
/// Metres in front of the plate.
const TEXT_THICKNESS: f32 = 0.003;
const WHITE: [u8; 3] = [0xf2, 0xf3, 0xf1];
const BLACK: [u8; 3] = [0x14, 0x14, 0x14];
/// Linear luminance of a plate, above which its text is black.
const LIGHT_PLATE: f32 = 0.2;

/// For about two thirds of the light of a lamp to come or go.
const FILAMENT_SECONDS: f32 = 0.15;
const FLASHES_PER_SECOND: f64 = 1.0;
const LEAST_LEVEL: f32 = 0.005;

/// In candelas, of what a signal gives to the ground at night: much less than its beam, which lights
/// nothing near it.
const SPILL_INTENSITY: f32 = 4.0;
const SPILL_RANGE: f32 = 8.0;
/// Metres from the camera, and from the lens to where the light starts.
const SPILL_SEEN_RANGE: f64 = 150.0;
const SPILL_OFFSET: f64 = 0.15;

/// What the parts were placed for.
pub enum SignalledTrack<'a> {
    /// The number of the trip.
    Trip(u32, &'a Track),
    Edited(&'a Arc<TrackFile>),
}

#[derive(Default)]
pub struct SignalScenery {
    parts: Vec<ScenePart>,
    lamps: Vec<SceneLamp>,
    trip: Option<u32>,
    /// For a trip that has not started yet.
    is_prepared: bool,
    edited_file: Option<Arc<TrackFile>>,
    placing: Option<mpsc::Receiver<Placement>>,
    /// By name in the manifest. Nothing for those that cannot be read: their parts stay invisible.
    models: BTreeMap<&'static str, Option<LoadedModel>>,
    painter: Option<SignPainter>,
    /// By model and text.
    texts: BTreeMap<(&'static str, String), Option<ModelId>>,
}

struct ScenePart {
    instance: ModelInstance,
    range: f64,
}

struct SceneLamp {
    signal: SignalId,
    name: &'static str,
    light: SignalLight,
}

#[derive(Clone, Copy)]
struct LoadedModel {
    id: ModelId,
    /// Linear, of what the text is written on.
    text_background: Option<[f32; 3]>,
}

/// While it is edited, the ends of a track do not always meet.
fn place_on(file: &TrackFile) -> Placement {
    let segments_only = TrackFile {
        nodes: Vec::new(),
        ..file.clone()
    };
    match Track::new(&segments_only) {
        Ok(track) => place_signals(&track),
        Err(error) => {
            log::warn!("signals not shown: {error:#}");
            Placement::default()
        }
    }
}

impl SignalScenery {
    /// For another part of the same network: without any signal, but with the models already read.
    pub fn with_same_models(&self) -> Self {
        Self {
            models: self.models.clone(),
            texts: self.texts.clone(),
            ..Self::default()
        }
    }

    /// Does nothing when the track has not changed.
    pub fn follow(&mut self, signalled: &SignalledTrack, models: &mut impl ModelSink) {
        let placement = match signalled {
            SignalledTrack::Trip(trip, track) => {
                if self.trip == Some(*trip) {
                    return;
                }
                self.trip = Some(*trip);
                if std::mem::take(&mut self.is_prepared) {
                    return;
                }
                self.edited_file = None;
                self.placing = None;
                place_signals(track)
            }
            SignalledTrack::Edited(file) => match self.place_edited(file) {
                Some(placement) => placement,
                None => return,
            },
        };
        self.show(placement, models);
    }

    /// The signals of one version at a time, on another thread: a long line has a thousand of them.
    /// Any thread can do it, before the trip starts: the next trip that is followed is then this one.
    pub fn prepare(&mut self, placement: Placement, models: &mut impl ModelSink) {
        self.trip = None;
        self.edited_file = None;
        self.placing = None;
        self.is_prepared = true;
        self.show(placement, models);
    }

    fn place_edited(&mut self, file: &Arc<TrackFile>) -> Option<Placement> {
        if self.trip.take().is_some() {
            self.parts.clear();
            self.lamps.clear();
        }
        let placement = match self.placing.as_ref().map(mpsc::Receiver::try_recv) {
            Some(Err(TryRecvError::Empty)) => return None,
            Some(Ok(placement)) => Some(placement),
            Some(Err(TryRecvError::Disconnected)) => {
                log::error!("the signals do not follow the last change of the track");
                None
            }
            None => None,
        };
        self.placing = None;
        let is_same = |known: &Arc<TrackFile>| Arc::ptr_eq(known, file);
        if !self.edited_file.as_ref().is_some_and(is_same) {
            self.edited_file = Some(Arc::clone(file));
            let (sender, receiver) = mpsc::channel();
            let file = Arc::clone(file);
            thread::spawn(move || {
                give_way();
                // The editor may be closed.
                let _ = sender.send(place_on(&file));
            });
            self.placing = Some(receiver);
        }
        placement
    }

    fn show(&mut self, placement: Placement, models: &mut impl ModelSink) {
        let mut missing_models = BTreeSet::new();
        self.parts.clear();
        for part in &placement.parts {
            let Some(model) = self.load(part.model, models) else {
                missing_models.insert(part.model);
                continue;
            };
            self.add_instance(part, model.id);
            if let Some(text) = &part.text
                && let Some(place) = signal_model(part.model).and_then(|model| model.text.as_ref())
                && let Some(plate) = self.write(part.model, text, place, model, models)
            {
                self.add_instance(part, plate);
            }
        }
        if !missing_models.is_empty() {
            log::warn!("signals without their models: {missing_models:?}");
        }
        let lamps = placement.lamps.iter().filter_map(|lamp| {
            Some(SceneLamp {
                signal: lamp.signal,
                name: lamp.name,
                light: SignalLight {
                    position: lamp.place.position,
                    direction: (lamp.place.orientation * DVec3::Z).as_vec3(),
                    color: lamp_color(lamp.name)?,
                    radius: lamp.radius,
                    level: 0.0,
                    is_wide: false,
                },
            })
        });
        self.lamps = lamps.collect();
    }

    fn add_instance(&mut self, part: &Part, model: ModelId) {
        let is_small = SMALL_PARTS.iter().any(|name| part.model.starts_with(name));
        self.parts.push(ScenePart {
            instance: ModelInstance {
                instance_id: SIGNAL_INSTANCES | self.parts.len() as u64,
                model,
                node: None,
                position: part.place.position,
                orientation: part.place.orientation.as_quat(),
                scale: part.scale,
                light: InstanceLight::default(),
            },
            range: if is_small { SMALL_RANGE } else { TALL_RANGE },
        });
    }

    fn load(&mut self, name: &'static str, models: &mut impl ModelSink) -> Option<LoadedModel> {
        if let Some(known) = self.models.get(name) {
            return *known;
        }
        let loaded = signal_model(name).and_then(|model| {
            let identifier = format!("structures/signals/{name}");
            read_model_file(&identifier, &Path::new("content-packs").join(&model.file))
                .and_then(|data| {
                    let text_background = model
                        .text
                        .as_ref()
                        .and_then(|text| background_of(&data, text));
                    Ok(LoadedModel {
                        id: models.add(data)?,
                        text_background,
                    })
                })
                .inspect_err(|error| log::warn!("{error:#}"))
                .ok()
        });
        self.models.insert(name, loaded);
        loaded
    }

    /// A thin plate in front of the model, with its text.
    fn write(
        &mut self,
        name: &'static str,
        text: &str,
        place: &TextPlace,
        model: LoadedModel,
        models: &mut impl ModelSink,
    ) -> Option<ModelId> {
        let key = (name, text.to_owned());
        if let Some(known) = self.texts.get(&key) {
            return *known;
        }
        let background = model.text_background.unwrap_or([1.0; 3]);
        let luminance = Vec3::from(background).dot(Vec3::new(0.2126, 0.7152, 0.0722));
        let colors = SignColors {
            background: background.map(encode_srgb),
            text: if luminance > LIGHT_PLATE {
                BLACK
            } else {
                WHITE
            },
        };
        let size = place.maximum - place.minimum;
        let pixels = [size.x, size.y].map(|metres| (metres * TEXT_RESOLUTION).round() as usize);
        let image = self
            .painter
            .get_or_insert_with(SignPainter::new)
            .paint(text, pixels, &colors);
        let identifier = format!("{name}: {text}");
        let front = place.maximum + Vec3::Z * TEXT_THICKNESS;
        let plate = models
            .add(ModelData::plate(&identifier, image, place.minimum, front))
            .inspect_err(|error| log::warn!("{identifier}: {error:#}"))
            .ok();
        self.texts.insert(key, plate);
        plate
    }

    /// Between its lamps. Nothing for a signal that is not shown.
    pub fn middle_of(&self, signal: SignalId) -> Option<DVec3> {
        let lamps = self.lamps.iter().filter(|lamp| lamp.signal == signal);
        let (sum, count) = lamps.fold((DVec3::ZERO, 0), |(sum, count), lamp| {
            (sum + lamp.light.position, count + 1)
        });
        (count > 0).then(|| sum / f64::from(count))
    }

    /// Without any time to do it, the lamps are at once as they have to be.
    pub fn update_lamps(&mut self, signalling: &Signalling, seconds: f64, elapsed: Duration) {
        let share = if elapsed.is_zero() {
            1.0
        } else {
            -(-elapsed.as_secs_f32() / FILAMENT_SECONDS).exp_m1()
        };
        let is_flash_on = (seconds * FLASHES_PER_SECOND).fract() < 0.5;
        for lamp in &mut self.lamps {
            let shown = signalling.aspect(lamp.signal).lamps.iter();
            let is_on = shown
                .filter(|shown| shown.name == lamp.name)
                .any(|shown| is_flash_on || !shown.is_flashing);
            let level = &mut lamp.light.level;
            *level += (f32::from(is_on) - *level) * share;
        }
    }

    pub fn add_to_scene(
        &self,
        camera: DVec3,
        darkness: Darkness,
        instances: &mut Vec<ModelInstance>,
        lights: &mut Vec<SignalLight>,
        lamps: &mut Vec<Lamp>,
    ) {
        let near_parts = self.parts.iter().filter(|part| {
            part.instance.position.distance_squared(camera) < part.range * part.range
        });
        instances.extend(near_parts.map(|part| part.instance.clone()));
        for lamp in &self.lamps {
            show_light(&lamp.light, camera, darkness, lights, lamps);
        }
    }
}

/// With what it gives to the ground around it at night.
pub fn show_light(
    light: &SignalLight,
    camera: DVec3,
    darkness: Darkness,
    lights: &mut Vec<SignalLight>,
    lamps: &mut Vec<Lamp>,
) {
    let distance = light.position.distance(camera);
    if light.level < LEAST_LEVEL || distance > LIGHT_RANGE {
        return;
    }
    lights.push(*light);
    if darkness.lamps > 0.0 && distance < SPILL_SEEN_RANGE {
        lamps.push(Lamp {
            position: light.position + light.direction.as_dvec3() * SPILL_OFFSET,
            direction: (light.direction + Vec3::NEG_Y).normalize(),
            intensity: light.color * SPILL_INTENSITY * light.level * darkness.lamps,
            range: SPILL_RANGE,
            outer_cosine: 0.2,
            focus: 0.7,
        });
    }
}

/// Of its light, from the start of its name. Nothing for a lamp that is not known.
fn lamp_color(name: &str) -> Option<Vec3> {
    [
        ("red", Vec3::new(1.0, 0.008, 0.0)),
        ("yellow", Vec3::new(1.0, 0.42, 0.0)),
        ("slow", Vec3::new(1.0, 0.42, 0.0)),
        ("reminder", Vec3::new(1.0, 0.42, 0.0)),
        ("green", Vec3::new(0.02, 1.0, 0.36)),
        ("white", Vec3::new(1.0, 0.88, 0.70)),
        ("eyelet", Vec3::new(0.80, 0.92, 1.0)),
        ("violet", Vec3::new(0.38, 0.05, 1.0)),
    ]
    .into_iter()
    .find_map(|(start, color)| name.starts_with(start).then_some(color))
}

fn background_of(data: &ModelData, text: &TextPlace) -> Option<[f32; 3]> {
    let mut nodes = data.drawn_nodes.iter();
    let node = nodes.find(|node| node.name == text.node)?;
    let primitive = node.detail_levels[0].primitives.first()?;
    let [red, green, blue, _] = data.materials[primitive.material].surface_color;
    Some([red, green, blue])
}

fn encode_srgb(linear: f32) -> u8 {
    let encoded = if linear <= 0.003_130_8 {
        12.92 * linear
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round() as u8
}
