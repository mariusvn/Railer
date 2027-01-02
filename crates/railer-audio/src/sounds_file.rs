//! `sounds.ron`: which files a vehicle plays, and how they follow what it does.

use anyhow::{Context, ensure};
use railer_sim::format::ContentFile;
use ron::extensions::Extensions;
use serde::Deserialize;

use railer_play::sound_state::TrainNames;

/// A level curve at or below this value, in decibels, means silence whatever the other curves say.
pub const SILENCE_DECIBELS: f64 = -60.0;
const LOUDEST_DECIBELS: f64 = 24.0;
const LARGEST_PITCH: f64 = 8.0;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundsFile {
    #[serde(rename = "version")]
    _version: u32,
    pub loops: Vec<LoopSettings>,
    pub one_shots: Vec<OneShotSettings>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoopSettings {
    /// Relative to the `sounds` folder.
    pub file: String,
    pub place: LoopPlace,
    pub volume_decibels: f64,
    /// Decibels added to the volume.
    #[serde(default)]
    level: Vec<Curve>,
    /// Factor on the pitch of the file.
    #[serde(default)]
    pitch: Option<Curve>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OneShotSettings {
    pub event: OneShotEvent,
    pub file: String,
    pub volume_decibels: f64,
    #[serde(default)]
    level: Vec<Curve>,
}

#[derive(Clone, Debug, Deserialize)]
pub enum LoopPlace {
    EachBogie,
    /// Counted from the front of the vehicle, starting at 0.
    Bogies(Vec<usize>),
    /// Middle of the vehicle.
    Body,
    /// Only on the first vehicle of a train.
    TrainFront,
    /// Noise of the train itself, as heard in the cab and nowhere else.
    InsideCab,
    CabEquipment,
    /// All around the listener. Only read in the `generic` and `rain` folders.
    Surroundings,
    /// The bell of a level crossing. Only read in the `generic` folder.
    LevelCrossing,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub enum OneShotEvent {
    Joint,
    Switch,
    DoorsOpen,
    DoorsClose,
    DoorsLock,
    PantographRaise,
    PantographLower,
    LineBreaker,
    EmergencyVent,
    CompressorStop,
    /// Buffers that meet.
    Coupling,
    /// Heard in the cab only, like the next ones.
    WiperTurn,
    /// The driver has to acknowledge a signal.
    SignalRepetition,
    SpeedControlBeep,
    /// A declared value goes on, then off.
    ValueOn(String),
    ValueOff(String),
    /// It went from a whole number to another one, such as a notch.
    ValueStep(String),
    /// Sent by the train.
    Event(String),
}

/// What a curve depends on. Those without a unit are 0 or 1.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub enum Signal {
    /// km/h, never negative.
    Speed,
    /// Traction or electric brake, from 0 to 1.
    MotorEffort,
    CylinderBar,
    /// Bar per second, never negative.
    CylinderFilling,
    CylinderVenting,
    PipeVenting,
    /// Per kilometre: 1,000 divided by the radius in metres.
    Curvature,
    Powered,
    Compressor,
    HornLow,
    HornHigh,
    DoorsClosing,
    /// Around the listener, from 0 to 1.
    Rain,
    /// On the cab, from 0 to 1: none under a roof.
    RainOnTrain,
    /// From 0 to 1, like the next one.
    TrackWetness,
    WindscreenWater,
    /// Sweeps per second. Zero only when the wipers are parked.
    WiperSpeed,
    /// Of the speed control: too fast, then braking by itself.
    SpeedAlarm,
    SpeedControlBraking,
    /// A declared value: a flag or a lamp counts as 0 or 1.
    Value(String),
}

/// Straight lines between points given as (signal, value). Constant beyond the first and the last.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Curve {
    signal: Signal,
    points: Vec<(f64, f64)>,
}

impl LoopSettings {
    pub fn amplitude(&self, signal: impl Fn(&Signal) -> f64) -> f64 {
        amplitude(self.volume_decibels, &self.level, signal)
    }

    pub fn pitch(&self, signal: impl Fn(&Signal) -> f64) -> f64 {
        self.pitch
            .as_ref()
            .map_or(1.0, |curve| curve.value(signal(&curve.signal)))
    }

    /// The first value it follows and that the vehicle does not declare.
    pub fn unknown_name(&self, names: &TrainNames) -> Option<&str> {
        unknown_value(self.level.iter().chain(&self.pitch), names)
    }
}

impl OneShotSettings {
    pub fn amplitude(&self, signal: impl Fn(&Signal) -> f64) -> f64 {
        amplitude(self.volume_decibels, &self.level, signal)
    }

    /// The first value or event it needs and that the vehicle does not declare.
    pub fn unknown_name(&self, names: &TrainNames) -> Option<&str> {
        let unknown_event = match &self.event {
            OneShotEvent::ValueOn(name)
            | OneShotEvent::ValueOff(name)
            | OneShotEvent::ValueStep(name) => {
                (!names.values.contains(name)).then_some(name.as_str())
            }
            OneShotEvent::Event(name) => (!names.events.contains(name)).then_some(name.as_str()),
            _ => None,
        };
        unknown_event.or_else(|| unknown_value(&self.level, names))
    }
}

fn unknown_value<'a>(
    curves: impl IntoIterator<Item = &'a Curve>,
    names: &TrainNames,
) -> Option<&'a str> {
    curves.into_iter().find_map(|curve| match &curve.signal {
        Signal::Value(name) if !names.values.contains(name) => Some(name.as_str()),
        _ => None,
    })
}

fn amplitude(volume_decibels: f64, level: &[Curve], signal: impl Fn(&Signal) -> f64) -> f64 {
    let mut decibels = volume_decibels;
    for curve in level {
        let value = curve.value(signal(&curve.signal));
        if value <= SILENCE_DECIBELS {
            return 0.0;
        }
        decibels += value;
    }
    10_f64.powf(decibels / 20.0)
}

impl Curve {
    fn value(&self, input: f64) -> f64 {
        let next_index = self.points.partition_point(|point| point.0 <= input);
        let previous = next_index.checked_sub(1).map(|index| self.points[index]);
        match (previous, self.points.get(next_index).copied()) {
            (Some((start_input, start)), Some((end_input, end))) => {
                start + (end - start) * (input - start_input) / (end_input - start_input)
            }
            (Some((_, value)), None) | (None, Some((_, value))) => value,
            (None, None) => 0.0,
        }
    }

    fn validate(&self, lowest: f64, highest: f64) -> anyhow::Result<()> {
        ensure!(!self.points.is_empty(), "points: expected at least one");
        ensure!(
            self.points.iter().all(|point| point.0.is_finite())
                && self.points.is_sorted_by(|first, second| first.0 < second.0),
            "points: expected signals in increasing order"
        );
        for &(_, value) in &self.points {
            ensure!(
                (lowest..=highest).contains(&value),
                "points: expected values from {lowest} to {highest}, got {value}"
            );
        }
        Ok(())
    }
}

impl ContentFile for SoundsFile {
    const VERSION: u32 = 1;

    fn parse_version(_version: u32, text: &str) -> anyhow::Result<Self> {
        ron::Options::default()
            .with_default_extension(Extensions::IMPLICIT_SOME)
            .from_str(text)
            .map_err(|error| anyhow::anyhow!("line {}: {}", error.span.start.line, error.code))
    }

    fn validate(&self) -> anyhow::Result<()> {
        for settings in &self.loops {
            validate_sound(&settings.file, settings.volume_decibels, &settings.level)
                .and_then(|()| match &settings.pitch {
                    Some(curve) => curve.validate(0.05, LARGEST_PITCH).context("pitch"),
                    None => Ok(()),
                })
                .and_then(|()| {
                    ensure!(
                        !matches!(settings.place, LoopPlace::Surroundings)
                            || (settings.pitch.is_none()
                                && settings.level.iter().all(|curve| curve.signal == Signal::Rain)),
                        "place: Surroundings does not follow a vehicle, so level can only follow Rain, and pitch must be left out"
                    );
                    Ok(())
                })
                .and_then(|()| {
                    ensure!(
                        !matches!(settings.place, LoopPlace::LevelCrossing)
                            || (settings.pitch.is_none() && settings.level.is_empty()),
                        "place: LevelCrossing follows nothing, so level and pitch must be left out"
                    );
                    Ok(())
                })
                .with_context(|| format!("loop {:?}", settings.file))?;
        }
        for settings in &self.one_shots {
            validate_sound(&settings.file, settings.volume_decibels, &settings.level)
                .with_context(|| format!("one-shot {:?}", settings.file))?;
        }
        Ok(())
    }
}

fn validate_sound(file: &str, volume_decibels: f64, level: &[Curve]) -> anyhow::Result<()> {
    ensure!(
        !file.contains("..")
            && !file.starts_with('/')
            && file.bytes().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"_/.".contains(&byte)
            }),
        "file: expected a path inside the sounds folder, in lowercase letters, digits and underscores"
    );
    ensure!(
        (SILENCE_DECIBELS..=LOUDEST_DECIBELS).contains(&volume_decibels),
        "volume_decibels: expected a number from {SILENCE_DECIBELS} to {LOUDEST_DECIBELS}, got {volume_decibels}"
    );
    for (index, curve) in level.iter().enumerate() {
        curve
            .validate(SILENCE_DECIBELS, LOUDEST_DECIBELS)
            .with_context(|| format!("level {}", index + 1))?;
    }
    Ok(())
}
