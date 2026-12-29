//! Plays what `SoundState` describes. Kira mixes on the audio thread, without allocating nor reading
//! files; everything here runs on the main thread.
//!
//! Mixer: master < (own train, cab equipment, surroundings). What is outside goes through one more
//! track in the first and the last group, muffled by the car body when the listener is in the cab.

mod acoustics;
mod library;
#[cfg(test)]
mod offline;
mod one_shots;
mod sounds_file;
mod sources;
mod voices;

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Display;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use glam::DVec3;
use kira::backend::{Backend, DefaultBackend};
use kira::clock::{ClockHandle, ClockSpeed, ClockTime};
use kira::effect::compressor::CompressorBuilder;
use kira::effect::filter::{FilterBuilder, FilterHandle};
use kira::listener::ListenerHandle;
use kira::track::{MainTrackBuilder, TrackBuilder, TrackHandle};
use kira::{AudioManager, AudioManagerSettings, Capacities, Tween};
use railer_sim::train::TrainId;

use acoustics::{Ear, HIGHEST_CUTOFF, SPEED_OF_SOUND, distance_gain};
use library::Library;
use one_shots::{OneShot, find_one_shots};
use railer_play::catalogue::TRAINS_FOLDER;
use railer_play::sound_state::{Bell, Listener, SoundState, VehicleSound};
use sounds_file::{LoopPlace, OneShotEvent, SILENCE_DECIBELS, Signal};
use sources::{EmitterKey, OwnTrain, Source, find_sources, signal_value};
use voices::{Emitter, FOLLOW, LoopVoice, decibels, play_once};

/// Bogies and vehicles with voices of their own. The sources further away share theirs.
const NEAREST_SOURCE_COUNT: usize = 12;
/// A source that already has its voices keeps them until another one is clearly closer.
const KEPT_SOURCE_ADVANTAGE: f64 = 0.8;
const LARGEST_EMITTER_COUNT: usize = 256;

/// Sounds start this late, so that the audio thread always learns about them in time.
const SCHEDULING_DELAY_MILLISECONDS: f64 = 40.0;
/// Share of the gap with the audio clock closed at each frame, and gap beyond which it is closed at
/// once. The clock moves by whole audio buffers, the frames do not.
const CLOCK_CORRECTION: f64 = 0.05;
const LARGEST_CLOCK_GAP_MILLISECONDS: f64 = 100.0;

/// The car body, for a listener in the cab. Estimated.
const BODY_CUTOFF: f64 = 900.0;
const BODY_LOSS_DECIBELS: f64 = 14.0;
const CAB_TRANSITION_SECONDS: f64 = 0.25;
/// Hides the small unevenness of the frame times from the Doppler effect.
const VELOCITY_SMOOTHING_SECONDS: f64 = 0.1;

const PAUSE_FADE: Tween = Tween {
    duration: Duration::from_millis(200),
    ..FOLLOW
};
/// Of the horn and the roof equipment, in metres above the rails.
const EQUIPMENT_HEIGHT: f64 = 3.0;
/// Of the bell of a level crossing, in metres above the road.
const BELL_HEIGHT: f64 = 1.8;

/// From 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volumes {
    pub master: f64,
    pub own_train: f64,
    pub cab_equipment: f64,
    pub surroundings: f64,
}

/// Silent when there is no sound device.
pub struct Audio {
    engine: Option<Engine<DefaultBackend>>,
}

impl Audio {
    /// The sounds are read in the background: the first ones are heard a moment later.
    pub fn new(content_directory: &Path) -> Self {
        let (library_sender, library_receiver) = mpsc::channel();
        let sounds_directory = content_directory.join("sounds");
        let engine = Engine::<DefaultBackend>::new(Default::default(), library_receiver)
            .inspect_err(|error| log::warn!("no sound: {error:#}"))
            .ok();
        if engine.is_some() {
            std::thread::spawn(move || {
                // Fails when the game closes before the end.
                let mut library = Library::load(&sounds_directory);
                library.add_train_folders(Path::new(TRAINS_FOLDER));
                let _ = library_sender.send(library);
            });
        }
        Self { engine }
    }

    pub fn update(&mut self, state: &SoundState, elapsed: Duration) {
        if let Some(engine) = &mut self.engine {
            engine.update(state, elapsed);
        }
    }

    pub fn set_volumes(&mut self, volumes: Volumes) {
        if let Some(engine) = &mut self.engine {
            engine.set_volumes(volumes);
        }
    }

    /// Mutes everything while the window is not active.
    pub fn set_window_active(&mut self, is_active: bool) {
        if let Some(engine) = &mut self.engine {
            engine.is_window_active = is_active;
            engine.apply_master_volume();
        }
    }
}

struct Engine<B: Backend> {
    manager: AudioManager<B>,
    clock: ClockHandle,
    /// Stays at the origin, facing -Z: positions are given to kira in the axes of our listener.
    kira_listener: ListenerHandle,
    own_train: Bus,
    cab_equipment: TrackHandle,
    surroundings: Bus,

    library_receiver: Receiver<Library>,
    library: Option<Arc<Library>>,

    master_volume: f64,
    is_window_active: bool,
    is_paused: bool,
    /// Follows the audio clock, in milliseconds, without its jumps.
    smooth_clock: f64,
    previous_listener: Option<Listener>,
    listener_velocity: Option<DVec3>,
    /// From 0, outside, to 1.
    cab_presence: f64,

    emitters: HashMap<EmitterKey, Emitter>,
    /// Without a position. By set and loop.
    ambient_voices: HashMap<(usize, usize), LoopVoice>,
    /// By level crossing.
    bells: HashMap<u32, Emitter>,
    /// Those whose brake pipe is being emptied by an emergency braking.
    venting_vehicles: HashSet<(TrainId, usize)>,
    /// By set and vehicle folder: their names were already compared.
    checked_sets: Vec<(usize, String)>,
    /// Never the same start or pitch twice in a row, yet always the same for the same trip.
    variation_count: u32,
}

/// Group of the options, and what is outside in this group.
struct Bus {
    group: TrackHandle,
    outside: TrackHandle,
    body_filter: FilterHandle,
}

impl<B: Backend> Engine<B>
where
    B::Error: Display,
{
    fn new(
        backend_settings: B::Settings,
        library_receiver: Receiver<Library>,
    ) -> anyhow::Result<Self> {
        // Protects the ears when a horn, a joint and an emergency braking come together.
        let limiter = CompressorBuilder::new()
            .threshold(-9.0)
            .ratio(8.0)
            .attack_duration(Duration::from_millis(2))
            .release_duration(Duration::from_millis(200));
        let mut manager = AudioManager::<B>::new(AudioManagerSettings {
            capacities: Capacities::default(),
            main_track_builder: MainTrackBuilder::new().with_effect(limiter),
            internal_buffer_size: 128,
            backend_settings,
        })
        .map_err(|error| anyhow::anyhow!("{error}"))?;
        let mut clock = manager.add_clock(ClockSpeed::TicksPerSecond(1000.0))?;
        clock.start();
        let kira_listener = manager.add_listener([0.0_f32; 3], [0.0_f32, 0.0, 0.0, 1.0])?;
        Ok(Self {
            own_train: Bus::new(&mut manager)?,
            cab_equipment: manager.add_sub_track(TrackBuilder::new())?,
            surroundings: Bus::new(&mut manager)?,
            manager,
            clock,
            kira_listener,
            library_receiver,
            library: None,
            master_volume: 1.0,
            is_window_active: true,
            is_paused: false,
            smooth_clock: 0.0,
            previous_listener: None,
            listener_velocity: None,
            cab_presence: 0.0,
            emitters: HashMap::new(),
            ambient_voices: HashMap::new(),
            bells: HashMap::new(),
            venting_vehicles: HashSet::new(),
            checked_sets: Vec::new(),
            variation_count: 0,
        })
    }
}

impl<B: Backend> Engine<B> {
    fn set_volumes(&mut self, volumes: Volumes) {
        self.master_volume = volumes.master;
        self.apply_master_volume();
        for (track, volume) in [
            (&mut self.own_train.group, volumes.own_train),
            (&mut self.cab_equipment, volumes.cab_equipment),
            (&mut self.surroundings.group, volumes.surroundings),
        ] {
            track.set_volume(slider_decibels(volume), FOLLOW);
        }
    }

    fn apply_master_volume(&mut self) {
        let volume = if self.is_window_active {
            self.master_volume
        } else {
            0.0
        };
        self.manager
            .main_track()
            .set_volume(slider_decibels(volume), PAUSE_FADE);
    }

    fn update(&mut self, state: &SoundState, elapsed: Duration) {
        let elapsed_seconds = elapsed.as_secs_f64();
        self.follow_clock(elapsed_seconds);
        if state.is_paused != self.is_paused {
            self.set_paused(state.is_paused);
        }
        if state.is_paused {
            self.previous_listener = None;
            return;
        }
        if self.library.is_none() {
            self.library = self.library_receiver.try_recv().ok().map(Arc::new);
        }
        let Some(library) = self.library.clone() else {
            return;
        };

        let ear = self.follow_listener(state.listener, elapsed_seconds);
        // shortcut: the player's train is the first one, until `SoundState` names it for AI traffic.
        let first_vehicle = state.vehicles.first();
        let is_powered = state.is_pantograph_raised && state.is_line_breaker_closed;
        let own_train = first_vehicle.map(|vehicle| OwnTrain {
            train: vehicle.train,
            horn: state.horn,
            is_powered,
            rain: state.rain,
            speed_warning: state.speed_warning,
        });

        self.check_names(&library, &state.vehicles);
        self.update_emitters(&library, state, own_train, &ear);
        self.update_ambient_voices(&library, first_vehicle, own_train);
        self.update_bells(&library, &state.bells, &ear);
        for one_shot in find_one_shots(state, &mut self.venting_vehicles) {
            self.play_one_shot(&library, &one_shot, own_train, &ear);
        }
    }

    fn check_names(&mut self, library: &Library, vehicles: &[VehicleSound]) {
        for vehicle in vehicles {
            let sets = [library.set_of_vehicle(&vehicle.sounds), library.rain_set()];
            for set in sets.into_iter().flatten() {
                let is_checked = self
                    .checked_sets
                    .iter()
                    .any(|(checked, folder)| *checked == set && *folder == vehicle.sounds);
                if !is_checked {
                    library.sets[set].report_unknown_names(&vehicle.sounds, &vehicle.names);
                    self.checked_sets.push((set, vehicle.sounds.clone()));
                }
            }
        }
    }

    fn follow_clock(&mut self, elapsed_seconds: f64) {
        let clock_time = self.clock.time();
        self.smooth_clock += elapsed_seconds * 1000.0;
        let gap = clock_time.ticks as f64 + clock_time.fraction - self.smooth_clock;
        self.smooth_clock += if gap.abs() > LARGEST_CLOCK_GAP_MILLISECONDS {
            gap
        } else {
            gap * CLOCK_CORRECTION
        };
    }

    fn set_paused(&mut self, is_paused: bool) {
        self.is_paused = is_paused;
        for track in [
            &mut self.own_train.group,
            &mut self.cab_equipment,
            &mut self.surroundings.group,
        ] {
            if is_paused {
                track.pause(PAUSE_FADE);
            } else {
                track.resume(PAUSE_FADE);
            }
        }
    }

    fn follow_listener(&mut self, listener: Listener, elapsed_seconds: f64) -> Ear {
        let measured_velocity = self
            .previous_listener
            .filter(|previous| {
                previous.camera_cut_count == listener.camera_cut_count && elapsed_seconds > 0.0
            })
            .map(|previous| (listener.position - previous.position) / elapsed_seconds);
        self.listener_velocity = match (self.listener_velocity, measured_velocity) {
            (Some(velocity), Some(measured)) => {
                let share = (elapsed_seconds / VELOCITY_SMOOTHING_SECONDS).min(1.0);
                Some(velocity.lerp(measured, share))
            }
            (_, measured) => measured,
        };
        self.previous_listener = Some(listener);

        let target_presence = f64::from(listener.is_in_cab);
        let largest_change = elapsed_seconds / CAB_TRANSITION_SECONDS;
        self.cab_presence +=
            (target_presence - self.cab_presence).clamp(-largest_change, largest_change);
        let cutoff = HIGHEST_CUTOFF * (BODY_CUTOFF / HIGHEST_CUTOFF).powf(self.cab_presence);
        let volume = (-BODY_LOSS_DECIBELS * self.cab_presence) as f32;
        for bus in [&mut self.own_train, &mut self.surroundings] {
            bus.body_filter.set_cutoff(cutoff, FOLLOW);
            bus.outside.set_volume(volume, FOLLOW);
        }

        Ear {
            position: listener.position,
            orientation: listener.orientation.as_dquat(),
            velocity: self.listener_velocity,
        }
    }

    fn update_emitters(
        &mut self,
        library: &Library,
        state: &SoundState,
        own_train: Option<OwnTrain>,
        ear: &Ear,
    ) {
        let mut sources = find_sources(library, state, own_train, ear);
        let rank = |source: &Source| {
            if self.emitters.contains_key(&source.key) {
                source.distance * KEPT_SOURCE_ADVANTAGE
            } else {
                source.distance
            }
        };
        sources.sort_by(|first, second| rank(first).total_cmp(&rank(second)));
        for far_source in sources.iter_mut().skip(NEAREST_SOURCE_COUNT) {
            far_source.key.source = None;
        }
        let mut groups: BTreeMap<EmitterKey, Vec<&Source>> = BTreeMap::new();
        for source in &sources {
            groups.entry(source.key).or_default().push(source);
        }

        self.emitters.retain(|key, _| groups.contains_key(key));
        for (key, group) in groups {
            let loops = &library.sets[key.sound_set].loops;
            // Different sources are never in phase: their energies add up, not their amplitudes.
            let mut energies = vec![0.0_f64; loops.len()];
            let mut weighted_pitches = vec![0.0_f64; loops.len()];
            let mut direction = DVec3::ZERO;
            let mut nearest_distance = f64::INFINITY;
            for source in group {
                let heard = ear.hear(source.position, source.vehicle.velocity);
                let gain = distance_gain(heard.distance);
                direction += heard.relative_position.normalize_or_zero() * gain * gain;
                nearest_distance = nearest_distance.min(heard.distance);
                let signal = |signal: &Signal| signal_value(signal, source.vehicle, own_train);
                for (index, (settings, _)) in loops.iter().enumerate() {
                    if source.place.has_loop(&settings.place)
                        && settings.unknown_name(&source.vehicle.names).is_none()
                    {
                        let energy = (settings.amplitude(signal) * gain).powi(2);
                        energies[index] += energy;
                        weighted_pitches[index] += energy * settings.pitch(signal) * heard.doppler;
                    }
                }
            }
            let relative_position = direction.normalize_or_zero() * nearest_distance;

            let emitter = match self.emitters.entry(key) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => {
                    let bus = if key.is_own_train {
                        &mut self.own_train
                    } else {
                        &mut self.surroundings
                    };
                    let Some(emitter) = Emitter::new(
                        &mut bus.outside,
                        self.kira_listener.id(),
                        relative_position,
                        loops.len(),
                        next_variation(&mut self.variation_count),
                    ) else {
                        continue;
                    };
                    entry.insert(emitter)
                }
            };
            emitter.move_to(relative_position);
            for (index, (_, sound)) in loops.iter().enumerate() {
                let energy = energies[index];
                let pitch = if energy > 0.0 {
                    weighted_pitches[index] / energy
                } else {
                    1.0
                };
                emitter.voices[index].update(
                    sound,
                    energy.sqrt(),
                    pitch,
                    emitter.start_share,
                    |sound| emitter.track.play(sound).ok(),
                );
            }
        }
    }

    fn update_ambient_voices(
        &mut self,
        library: &Library,
        first_vehicle: Option<&VehicleSound>,
        own_train: Option<OwnTrain>,
    ) {
        let Some(vehicle) = first_vehicle else {
            self.ambient_voices.clear();
            return;
        };
        let cab_set = library.set_of_vehicle(&vehicle.sounds);
        let generic_set = library.generic_set();
        let rain_set = library.rain_set();
        self.ambient_voices
            .retain(|&(set, _), _| [cab_set, generic_set, rain_set].contains(&Some(set)));
        let signal = |signal: &Signal| signal_value(signal, vehicle, own_train);
        for (set_index, set) in library.sets.iter().enumerate() {
            for (loop_index, (settings, sound)) in set.loops.iter().enumerate() {
                let is_of_cab = [cab_set, rain_set].contains(&Some(set_index));
                if settings.unknown_name(&vehicle.names).is_some() {
                    continue;
                }
                let (track, presence) = match settings.place {
                    LoopPlace::InsideCab if is_of_cab => {
                        (&mut self.own_train.group, self.cab_presence)
                    }
                    LoopPlace::CabEquipment if is_of_cab => {
                        (&mut self.cab_equipment, self.cab_presence)
                    }
                    LoopPlace::Surroundings
                        if [generic_set, rain_set].contains(&Some(set_index)) =>
                    {
                        (&mut self.surroundings.outside, 1.0)
                    }
                    _ => continue,
                };
                self.ambient_voices
                    .entry((set_index, loop_index))
                    .or_default()
                    .update(
                        sound,
                        settings.amplitude(signal) * presence,
                        settings.pitch(signal),
                        0.0,
                        |sound| track.play(sound).ok(),
                    );
            }
        }
    }

    fn update_bells(&mut self, library: &Library, bells: &[Bell], ear: &Ear) {
        self.bells
            .retain(|crossing, _| bells.iter().any(|bell| bell.crossing == *crossing));
        let Some(generic_set) = library.generic_set() else {
            return;
        };
        let loops = &library.sets[generic_set].loops;
        for bell in bells {
            let position = bell.position + DVec3::Y * BELL_HEIGHT;
            let heard = ear.hear(position, DVec3::ZERO);
            let emitter = match self.bells.entry(bell.crossing) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => {
                    let emitter = Emitter::new(
                        &mut self.surroundings.outside,
                        self.kira_listener.id(),
                        heard.relative_position,
                        loops.len(),
                        0.0,
                    );
                    let Some(emitter) = emitter else {
                        continue;
                    };
                    entry.insert(emitter)
                }
            };
            emitter.move_to(heard.relative_position);
            for (index, (settings, sound)) in loops.iter().enumerate() {
                if !matches!(settings.place, LoopPlace::LevelCrossing) {
                    continue;
                }
                let amplitude = settings.amplitude(|_| 0.0) * distance_gain(heard.distance);
                emitter.voices[index].update(sound, amplitude, heard.doppler, 0.0, |sound| {
                    emitter.track.play(sound).ok()
                });
            }
        }
    }

    fn play_one_shot(
        &mut self,
        library: &Library,
        one_shot: &OneShot,
        own_train: Option<OwnTrain>,
        ear: &Ear,
    ) {
        let vehicle = one_shot.vehicle;
        let vehicle_set = library.set_of_vehicle(&vehicle.sounds);
        match one_shot.event {
            OneShotEvent::WiperTurn => {
                let pitch = 0.94 + 0.12 * next_variation(&mut self.variation_count);
                self.play_in_cab(library, library.rain_set(), one_shot, pitch, own_train);
                return;
            }
            OneShotEvent::SignalRepetition | OneShotEvent::SpeedControlBeep => {
                self.play_in_cab(library, vehicle_set, one_shot, 1.0, own_train);
                return;
            }
            _ => {}
        }
        let Some(set_index) = vehicle_set else {
            return;
        };
        let is_crossing = matches!(one_shot.event, OneShotEvent::Joint | OneShotEvent::Switch);
        let velocity = if is_crossing {
            DVec3::ZERO
        } else {
            vehicle.velocity
        };
        let heard = ear.hear(one_shot.position, velocity);
        let delay_seconds = heard.distance / SPEED_OF_SOUND - one_shot.age_seconds;
        let start = ClockTime::from_ticks_f64(
            &self.clock,
            self.smooth_clock + SCHEDULING_DELAY_MILLISECONDS + delay_seconds * 1000.0,
        );
        for (settings, sound) in library.sets[set_index].one_shots(&one_shot.event) {
            if settings.unknown_name(&vehicle.names).is_some() {
                continue;
            }
            let amplitude = settings.amplitude(|signal| signal_value(signal, vehicle, own_train));
            let volume = decibels(amplitude * distance_gain(heard.distance));
            if f64::from(volume) <= SILENCE_DECIBELS {
                continue;
            }
            // No two wheels sound exactly the same.
            let pitch = if is_crossing {
                0.95 + 0.1 * next_variation(&mut self.variation_count)
            } else {
                1.0
            };
            let bus = if own_train.is_some_and(|own_train| own_train.train == vehicle.train) {
                &mut self.own_train
            } else {
                &mut self.surroundings
            };
            play_once(
                &mut bus.outside,
                self.kira_listener.id(),
                heard.relative_position,
                sound
                    .volume(volume)
                    .playback_rate(pitch * heard.doppler)
                    .start_time(start),
            );
        }
    }

    fn play_in_cab(
        &mut self,
        library: &Library,
        set_index: Option<usize>,
        one_shot: &OneShot,
        pitch: f64,
        own_train: Option<OwnTrain>,
    ) {
        let Some(set_index) = set_index else {
            return;
        };
        for (settings, sound) in library.sets[set_index].one_shots(&one_shot.event) {
            if settings.unknown_name(&one_shot.vehicle.names).is_some() {
                continue;
            }
            let amplitude =
                settings.amplitude(|signal| signal_value(signal, one_shot.vehicle, own_train));
            let volume = decibels(amplitude * self.cab_presence);
            if f64::from(volume) <= SILENCE_DECIBELS {
                continue;
            }
            // Fails when too many sounds are already playing.
            let _ = self
                .cab_equipment
                .play(sound.volume(volume).playback_rate(pitch));
        }
    }
}

impl Bus {
    fn new<B: Backend>(manager: &mut AudioManager<B>) -> anyhow::Result<Self> {
        let mut group = manager.add_sub_track(TrackBuilder::new())?;
        let mut outside = TrackBuilder::new().sub_track_capacity(LARGEST_EMITTER_COUNT);
        let body_filter = outside.add_effect(FilterBuilder::new().cutoff(HIGHEST_CUTOFF));
        Ok(Self {
            outside: group.add_sub_track(outside)?,
            group,
            body_filter,
        })
    }
}

/// Even spread between 0 and 1.
fn next_variation(count: &mut u32) -> f64 {
    const GOLDEN_RATIO_SHARE: f64 = 0.618_033_988_75;
    *count = count.wrapping_add(1);
    (f64::from(*count) * GOLDEN_RATIO_SHARE).fract()
}

/// The ear hears ratios: the middle of the slider must sound like half the volume.
fn slider_decibels(volume: f64) -> f32 {
    decibels(volume.clamp(0.0, 1.0).powi(2))
}
