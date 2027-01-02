//! Renders sounds to memory or to a file, without any sound device.

use std::convert::Infallible;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use glam::DVec3;
use kira::backend::{Backend, Renderer};
use railer_sim::format::parse;
use railer_sim::format::track::{NodeId, Side};
use railer_sim::train::{DoorState, HornTone, TrainId};

use super::Engine;
use super::library::Library;
use super::sounds_file::SoundsFile;
use railer_play::simulation::AxleCrossing;
use railer_play::sound_state::{SoundEvent, SoundState, TrainNames, VehicleSound};

const SAMPLE_RATE: u32 = 48_000;
const FRAME_SECONDS: f64 = 1.0 / 60.0;

struct OfflineBackend {
    renderer: Option<Renderer>,
}

impl Backend for OfflineBackend {
    type Settings = ();
    type Error = Infallible;

    fn setup(_settings: (), _buffer_size: usize) -> Result<(Self, u32), Infallible> {
        Ok((Self { renderer: None }, SAMPLE_RATE))
    }

    fn start(&mut self, renderer: Renderer) -> Result<(), Infallible> {
        self.renderer = Some(renderer);
        Ok(())
    }
}

/// One state per frame, at 60 frames per second. Left and right samples alternate.
fn render(content_directory: &Path, states: impl IntoIterator<Item = SoundState>) -> Vec<f32> {
    let (library_sender, library_receiver) = mpsc::channel();
    library_sender
        .send(Library::load(&content_directory.join("sounds")))
        .unwrap();
    let mut engine = Engine::<OfflineBackend>::new((), library_receiver).unwrap();
    let mut buffer = vec![0.0; (f64::from(SAMPLE_RATE) * FRAME_SECONDS).round() as usize * 2];
    let mut samples = Vec::new();
    for state in states {
        engine.update(&state, Duration::from_secs_f64(FRAME_SECONDS));
        let renderer = engine.manager.backend_mut().renderer.as_mut().unwrap();
        renderer.on_start_processing();
        renderer.process(&mut buffer, 2);
        samples.extend_from_slice(&buffer);
    }
    samples
}

fn write_wav(path: &Path, samples: &[f32], channel_count: u16) {
    let data_size = samples.len() as u32 * 2;
    let block_size = channel_count * 2;
    let mut bytes = Vec::with_capacity(samples.len() * 2 + 44);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(data_size + 36).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&channel_count.to_le_bytes());
    bytes.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    bytes.extend_from_slice(&(SAMPLE_RATE * u32::from(block_size)).to_le_bytes());
    bytes.extend_from_slice(&block_size.to_le_bytes());
    bytes.extend_from_slice(&16_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_size.to_le_bytes());
    for sample in samples {
        bytes.extend_from_slice(&((sample * 32_767.0).round() as i16).to_le_bytes());
    }
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// A train on a straight track towards -Z, with a joint at every multiple of `joint_spacing`.
struct ScriptedTrain {
    sounds: String,
    axle_distances: &'static [f64],
    joint_spacing: f64,
    front_distance: f64,
}

impl ScriptedTrain {
    /// Advances by a frame.
    fn next_state(&mut self, speed: f64) -> SoundState {
        let previous_front = self.front_distance;
        self.front_distance += speed * FRAME_SECONDS;
        let mut state = SoundState::default();
        for axle_distance in self.axle_distances {
            let joint_number = ((self.front_distance - axle_distance) / self.joint_spacing).floor();
            if joint_number > ((previous_front - axle_distance) / self.joint_spacing).floor() {
                state.events.push(SoundEvent::AxleCrossed(AxleCrossing {
                    train: TrainId(1),
                    vehicle_index: 0,
                    node: NodeId(joint_number.max(0.0) as u32),
                    position: DVec3::NEG_Z * joint_number * self.joint_spacing,
                    is_switch: joint_number.rem_euclid(12.0) == 5.0,
                    speed,
                }));
            }
        }
        let wheel_positions: Vec<DVec3> = self
            .axle_distances
            .iter()
            .map(|axle_distance| DVec3::NEG_Z * (self.front_distance - axle_distance))
            .collect();
        state.vehicles.push(VehicleSound {
            train: TrainId(1),
            vehicle_index: 0,
            sounds: self.sounds.clone(),
            position: wheel_positions.iter().sum::<DVec3>() / wheel_positions.len() as f64,
            velocity: DVec3::NEG_Z * speed,
            speed,
            traction_share: 0.0,
            electric_brake_share: 0.0,
            brake_cylinder_bar: 0.0,
            brake_cylinder_bar_per_second: 0.0,
            brake_pipe_bar: 5.0,
            brake_pipe_bar_per_second: 0.0,
            is_braking: false,
            wheel_positions,
            curve_radius: None,
            left_doors: Some(DoorState::Closed),
            right_doors: Some(DoorState::Closed),
            is_compressor_running: false,
            names: Default::default(),
            values: Vec::new(),
            events: Vec::new(),
            switched: Vec::new(),
            stepped: Vec::new(),
        });
        state
    }
}

fn largest_step(samples: &[f32]) -> f32 {
    samples
        .iter()
        .zip(&samples[2..])
        .map(|(sample, next)| (next - sample).abs())
        .fold(0.0, f32::max)
}

#[test]
fn loops_have_no_seam_and_joints_land_on_time() {
    let content_directory: PathBuf =
        std::env::temp_dir().join(format!("railer_audio_test_{}", std::process::id()));
    let sounds_directory = content_directory.join("sounds/generic");
    std::fs::create_dir_all(&sounds_directory).unwrap();
    std::fs::write(
        sounds_directory.join("sounds.ron"),
        r#"(
            version: 1,
            loops: [(file: "generic/tone.wav", place: EachBogie, volume_decibels: 0)],
            one_shots: [
                (event: Joint, file: "generic/knock.wav", volume_decibels: 0),
                (event: Joint, file: "generic/missing.wav", volume_decibels: 0),
            ],
        )"#,
    )
    .unwrap();
    let tone: Vec<f32> = (0..SAMPLE_RATE / 2)
        .map(|index| {
            0.1 * (index as f32 * 200.0 / SAMPLE_RATE as f32 * std::f32::consts::TAU).sin()
        })
        .collect();
    write_wav(&sounds_directory.join("tone.wav"), &tone, 1);
    write_wav(&sounds_directory.join("knock.wav"), &[0.9; 480], 1);

    // The front axle meets the only joint after 2 seconds, the other one 2.7 m later.
    let speed = 40.0;
    let mut train = ScriptedTrain {
        sounds: "without_folder".to_owned(),
        axle_distances: &[0.0, 2.7],
        joint_spacing: 1000.0,
        front_distance: 920.0,
    };
    let states = (0..210).map(|_| {
        let mut state = train.next_state(speed);
        state.listener.position = DVec3::new(5.0, 1.5, -1000.0);
        state
    });
    let samples = render(&content_directory, states);
    std::fs::remove_dir_all(&content_directory).unwrap();

    assert!(samples.iter().all(|sample| sample.abs() < 0.99));
    let index_at = |seconds: f64| (seconds * f64::from(SAMPLE_RATE)) as usize * 2;
    for tone_only in [&samples[..index_at(1.95)], &samples[index_at(2.3)..]] {
        assert!(tone_only.iter().any(|sample| sample.abs() > 0.005));
        assert!(largest_step(tone_only) < 0.01);
    }
    let next_knock = |from_seconds: f64| {
        let start = index_at(from_seconds);
        let index = samples[start..]
            .windows(3)
            .position(|window| (window[2] - window[0]).abs() > 0.05)
            .expect("no knock was heard");
        (start + index) as f64 / 2.0 / f64::from(SAMPLE_RATE)
    };
    let first_knock = next_knock(1.95);
    let second_knock = next_knock(first_knock + 0.03);
    assert!((2.0..2.08).contains(&first_knock), "{first_knock}");
    let interval = second_knock - first_knock;
    assert!((interval - 2.7 / speed).abs() < 0.004, "{interval}");
}

#[test]
fn sound_settings_are_checked() {
    let generic = include_str!("../../../assets/sounds/generic/sounds.ron");
    let z27500 = include_str!("../../../assets/sounds/z27500/sounds.ron");
    let rain = include_str!("../../../assets/sounds/rain/sounds.ron");
    for text in [generic, z27500, rain] {
        parse::<SoundsFile>(text).unwrap();
    }
    let faulty = generic.replacen("volume_decibels: ", "volume_decibels: 9", 1);
    let error = parse::<SoundsFile>(&faulty).unwrap_err();
    assert!(
        format!("{error:#}").contains("volume_decibels: expected"),
        "{error:#}"
    );
}

/// A mistake in one of them silences the whole vehicle.
#[test]
fn every_sounds_file_is_valid() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/sounds");
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path().join("sounds.ron");
        if path.is_file() {
            let text = std::fs::read_to_string(&path).unwrap();
            if let Err(error) = parse::<SoundsFile>(&text) {
                panic!("{}: {error:#}", path.display());
            }
        }
    }
}

/// Writes `target/audio_demonstration.wav`: a trip of the Z 27500, mostly from its cab. `SOUND_VEHICLE`
/// gives another vehicle, such as `bb26000`, then heard from beside it until 40 s.
/// `cargo test -p railer-audio render_demonstration -- --ignored --nocapture`
/// `SOUND_PACKS` gives another folder than `content-packs`, to compare two sets of sounds.
#[test]
#[ignore = "needs content-packs/sounds"]
fn render_demonstration() {
    let project_directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let chosen_vehicle = std::env::var("SOUND_VEHICLE").ok();
    let axle_distances: &[f64] = match chosen_vehicle.as_deref() {
        None => &[3.25, 5.95, 19.6, 22.4, 35.0, 37.8, 50.4, 53.2, 66.85, 69.55],
        Some("z7300") => &[2.5, 5.1, 20.35, 22.95, 27.05, 29.65, 45.3, 47.9],
        Some("z56300") => &[
            3.0, 5.6, 13.0, 15.6, 28.4, 31.0, 38.5, 41.1, 52.2, 54.8, 62.2, 64.8, 77.1, 79.7,
        ],
        Some(_) => &[2.3, 5.1, 12.3, 15.1],
    };
    let has_notches = matches!(chosen_vehicle.as_deref(), Some("cc6500" | "z7300"));
    let notch_names = Arc::new(TrainNames {
        values: vec!["traction_notch".to_owned()],
        events: Vec::new(),
    });
    let is_followed = chosen_vehicle.is_some();
    let mut train = ScriptedTrain {
        sounds: chosen_vehicle.unwrap_or_else(|| "z27500".to_owned()),
        axle_distances,
        joint_spacing: 36.0,
        front_distance: 100.0,
    };
    let is_at = |seconds: f64, moment: f64| (0.0..FRAME_SECONDS).contains(&(seconds - moment));
    let mut previous_cylinder_bar = 3.8;
    let states = (0..(110.0 / FRAME_SECONDS) as u32).map(|frame| {
        let seconds = f64::from(frame) * FRAME_SECONDS;
        // Leaves at 14 s, runs at 100 km/h from 54 s, brakes from 72 s and stops at 103 s.
        let speed = ((seconds - 14.0) * 0.7)
            .min((103.0 - seconds) * 0.9)
            .clamp(0.0, 27.8);
        let mut state = train.next_state(speed);
        let front = DVec3::NEG_Z * train.front_distance;

        // Stands beside the track while the train goes past.
        let is_trackside = (60.0..70.0).contains(&seconds);
        let is_beside = is_followed && seconds < 40.0;
        state.listener.is_in_cab = !is_trackside && !is_beside;
        state.listener.camera_cut_count = [40.0, 60.0, 70.0]
            .map(|cut| u32::from(seconds >= cut))
            .iter()
            .sum();
        state.listener.position = if is_trackside {
            DVec3::new(7.0, 1.7, -(100.0 + 0.35 * 40.0_f64.powi(2) + 27.8 * 9.0))
        } else if is_beside {
            front + DVec3::new(7.0, 1.7, 9.0)
        } else {
            front + DVec3::new(0.0, 2.6, 2.0)
        };

        state.is_pantograph_raised = seconds >= 1.0;
        if is_at(seconds, 1.0) {
            state
                .events
                .push(SoundEvent::PantographChanged { is_raised: true });
        }
        state.is_line_breaker_closed = seconds >= 5.0;
        if is_at(seconds, 5.0) {
            state
                .events
                .push(SoundEvent::LineBreakerChanged { is_closed: true });
        }
        state.horn = if (12.0..12.8).contains(&seconds) || (62.0..62.8).contains(&seconds) {
            Some(HornTone::High)
        } else if (62.8..63.8).contains(&seconds) {
            Some(HornTone::Low)
        } else {
            None
        };

        let vehicle = &mut state.vehicles[0];
        // One notch every 0.4 s.
        let changes_notch = (14.0..25.0).contains(&seconds) || (27.0..35.0).contains(&seconds);
        if has_notches && changes_notch && frame % 24 == 0 {
            vehicle.names = notch_names.clone();
            vehicle.values = vec![1.0];
            vehicle.stepped.push("traction_notch".to_owned());
        }
        for (moment, door_state) in [
            (7.0, DoorState::Closing),
            (10.0, DoorState::Closed),
            (106.0, DoorState::Opening),
        ] {
            if is_at(seconds, moment) {
                state.events.push(SoundEvent::DoorsChanged {
                    train: TrainId(1),
                    vehicle_index: 0,
                    side: Side::Left,
                    state: door_state,
                });
            }
        }
        if (7.0..10.0).contains(&seconds) {
            vehicle.left_doors = Some(DoorState::Closing);
        }
        if (14.0..54.0).contains(&seconds) {
            vehicle.traction_share = (13.0 / speed.max(1.0)).min(1.0);
        }
        if (72.0..98.0).contains(&seconds) {
            vehicle.electric_brake_share = 0.9;
        }
        vehicle.brake_cylinder_bar = if seconds < 72.0 {
            (3.8 - (seconds - 11.0).max(0.0) * 0.6).max(0.0)
        } else {
            ((seconds - 72.0) * 0.5).min(2.0)
        };
        vehicle.brake_cylinder_bar_per_second =
            (vehicle.brake_cylinder_bar - previous_cylinder_bar) / FRAME_SECONDS;
        previous_cylinder_bar = vehicle.brake_cylinder_bar;
        if (48.0..56.0).contains(&seconds) {
            vehicle.curve_radius = Some(280.0);
        }
        state
    });
    let content_directory = std::env::var_os("SOUND_PACKS")
        .map_or_else(|| project_directory.join("content-packs"), Into::into);
    let samples = render(&content_directory, states);

    write_wav(
        &project_directory.join("target/audio_demonstration.wav"),
        &samples,
        2,
    );
    for (second, second_samples) in samples.chunks(SAMPLE_RATE as usize * 2).enumerate() {
        let power = second_samples
            .iter()
            .map(|sample| sample * sample)
            .sum::<f32>();
        let level = 10.0 * (power / second_samples.len() as f32).log10();
        println!("{second:3} s: {level:.1} dB");
    }
    assert!(samples.iter().all(|sample| sample.abs() < 1.0));
}
