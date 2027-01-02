//! The choices of the player, kept in `settings.ron` in the configuration folder of the system.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, ensure};
use railer_sim::format::services::TrafficLevel;
use serde::{Deserialize, Serialize};
use winit::keyboard::KeyCode;

use crate::actions::{ACTIONS, Action, CAMERA_KEYS, FREE_CAMERA_KEY, GamepadInput, PHOTO_MODE_KEY};
use crate::trip_request::{HandlingChoice, TrainState};
use railer_renderer::{Quality, Upscaling};

const VERSION: u32 = 1;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct UserSettings {
    version: u32,
    pub window_mode: WindowMode,
    pub frame_rate_limit: FrameRateLimit,
    // Missing from the files written before them.
    #[serde(default)]
    pub quality: Quality,
    #[serde(default)]
    pub upscaling: Upscaling,
    /// Blurs what is out of focus in the external views.
    #[serde(default)]
    pub external_depth_of_field: bool,
    /// Of the next trip: the signal repetition and the speed control then leave the train alone.
    #[serde(default)]
    pub are_safety_systems_isolated: bool,
    /// Of the next trip, like the next one.
    #[serde(default)]
    pub train_state: TrainState,
    #[serde(default)]
    pub handling: HandlingChoice,
    #[serde(default)]
    pub traffic: TrafficLevel,
    pub sound: SoundSettings,
    /// Physical keys, named after the US layout.
    keyboard: BTreeMap<Action, KeyCode>,
    /// Only changed by editing the file.
    gamepad: BTreeMap<Action, GamepadInput>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum WindowMode {
    BorderlessFullScreen,
    Windowed,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum FrameRateLimit {
    MonitorRefreshRate,
    FramesPerSecond(u32),
}

/// Volumes go from 0 to 100.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SoundSettings {
    pub master_volume: u8,
    pub own_train_volume: u8,
    pub cab_equipment_volume: u8,
    pub surroundings_volume: u8,
    pub is_muted_in_background: bool,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            version: VERSION,
            window_mode: WindowMode::Windowed,
            frame_rate_limit: FrameRateLimit::MonitorRefreshRate,
            quality: Quality::default(),
            upscaling: Upscaling::default(),
            external_depth_of_field: false,
            are_safety_systems_isolated: false,
            train_state: TrainState::default(),
            handling: HandlingChoice::default(),
            traffic: TrafficLevel::default(),
            sound: SoundSettings {
                master_volume: 80,
                own_train_volume: 100,
                cab_equipment_volume: 85,
                surroundings_volume: 70,
                is_muted_in_background: true,
            },
            keyboard: ACTIONS
                .iter()
                .map(|description| (description.action, description.default_key))
                .collect(),
            gamepad: ACTIONS
                .iter()
                .filter_map(|description| {
                    Some((description.action, description.default_gamepad_input?))
                })
                .collect(),
        }
    }
}

impl UserSettings {
    /// An unreadable file is set aside rather than lost, and the defaults replace it.
    pub fn load() -> Self {
        let Some(path) = settings_path() else {
            return Self::default();
        };
        if !path.exists() {
            return Self::default();
        }
        Self::read(&path).unwrap_or_else(|error| {
            log::error!("default settings used: {error:#}");
            if let Err(error) = fs::rename(&path, path.with_extension("ron.invalid")) {
                log::error!("cannot set the invalid settings aside: {error}");
            }
            Self::default()
        })
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let path = settings_path().context("this system gives no configuration folder")?;
        self.write(&path)
    }

    fn read(path: &Path) -> anyhow::Result<Self> {
        let read = || {
            let mut settings: Self = ron::from_str(&fs::read_to_string(path)?)?;
            ensure!(
                settings.version == VERSION,
                "version: expected {VERSION}, got {}",
                settings.version
            );
            // Actions added to the game since the file was written.
            for description in &ACTIONS {
                // The player may have given its key to something else: it then stays without one.
                let key = description.default_key;
                if !settings.keyboard.values().any(|&used| used == key) {
                    settings.keyboard.entry(description.action).or_insert(key);
                }
                if let Some(input) = description.default_gamepad_input {
                    settings.gamepad.entry(description.action).or_insert(input);
                }
            }
            Ok(settings)
        };
        read().with_context(|| format!("invalid file {}", path.display()))
    }

    /// Goes through a temporary file, so that a crash never leaves half a file.
    fn write(&self, path: &Path) -> anyhow::Result<()> {
        let write = || {
            if let Some(directory) = path.parent() {
                fs::create_dir_all(directory)?;
            }
            let temporary_path = path.with_extension("ron.tmp");
            let text = ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?;
            let mut file = File::create(&temporary_path)?;
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary_path, path)?;
            anyhow::Ok(())
        };
        write().with_context(|| format!("cannot write {}", path.display()))
    }

    /// With the upscaling that suits it.
    pub fn choose_quality(&mut self, quality: Quality) {
        self.quality = quality;
        self.upscaling = quality.level().upscaling;
    }

    pub fn key(&self, action: Action) -> Option<KeyCode> {
        self.keyboard.get(&action).copied()
    }

    pub fn gamepad_input(&self, action: Action) -> Option<GamepadInput> {
        self.gamepad.get(&action).copied()
    }

    /// Refuses a key that already does something else, and names it.
    pub fn bind_key(&mut self, action: Action, key: KeyCode) -> Result<(), &'static str> {
        if key == FREE_CAMERA_KEY {
            return Err("Free camera");
        }
        if key == PHOTO_MODE_KEY {
            return Err("Photo mode");
        }
        if CAMERA_KEYS.contains(&key) {
            return Err("Camera movement");
        }
        let current_use = ACTIONS.iter().find(|description| {
            description.action != action && self.key(description.action) == Some(key)
        });
        if let Some(description) = current_use {
            return Err(description.title);
        }
        self.keyboard.insert(action, key);
        Ok(())
    }
}

pub fn settings_path() -> Option<PathBuf> {
    let directory = if cfg!(windows) {
        PathBuf::from(std::env::var_os("APPDATA")?).join("Railer")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))?
            .join("railer")
    };
    Some(directory.join("settings.ron"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_the_file_and_refuse_a_key_used_twice() {
        let directory =
            std::env::temp_dir().join(format!("railer-settings-{}", std::process::id()));
        let path = directory.join("settings.ron");

        let mut settings = UserSettings::default();
        settings.sound.master_volume = 35;
        settings.frame_rate_limit = FrameRateLimit::FramesPerSecond(60);
        settings.bind_key(Action::HighHorn, KeyCode::F12).unwrap();
        settings.write(&path).unwrap();
        settings.write(&path).unwrap();
        assert_eq!(UserSettings::read(&path).unwrap(), settings);

        // A file written before the quality levels and the departure choices existed.
        let text = fs::read_to_string(&path).unwrap();
        let later = [
            "quality:",
            "upscaling:",
            "train_state:",
            "handling:",
            "traffic:",
        ];
        let is_old = |line: &&str| !later.iter().any(|name| line.contains(name));
        let old_text: Vec<&str> = text.lines().filter(is_old).collect();
        assert_eq!(old_text.len() + later.len(), text.lines().count());
        fs::write(&path, old_text.join("\n")).unwrap();
        assert_eq!(UserSettings::read(&path).unwrap(), settings);

        assert_eq!(
            settings.bind_key(Action::Wipers, KeyCode::F12),
            Err("Horn, high tone")
        );
        assert!(settings.bind_key(Action::Wipers, FREE_CAMERA_KEY).is_err());
        assert_eq!(settings.key(Action::Wipers), Some(KeyCode::KeyV));
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn default_keys_do_not_conflict() {
        let mut settings = UserSettings::default();
        for description in &ACTIONS {
            settings
                .bind_key(description.action, description.default_key)
                .unwrap();
        }
    }
}
