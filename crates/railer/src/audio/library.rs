//! The sounds of every vehicle, read once when the game starts.

use std::collections::HashMap;
use std::path::Path;

use anyhow::ensure;
use kira::sound::static_sound::StaticSoundData;
use railer_sim::format::read_file;

use super::sounds_file::{LoopSettings, OneShotEvent, OneShotSettings, SoundsFile};

/// For the vehicles without a folder of their own, and for the surroundings.
const GENERIC_SET: &str = "generic";
/// Added to those of every vehicle.
const RAIN_SET: &str = "rain";
const SETTINGS_FILE: &str = "sounds.ron";

#[derive(Default)]
pub struct Library {
    pub sets: Vec<SoundSet>,
}

/// A folder of `content-packs/sounds`.
pub struct SoundSet {
    name: String,
    pub loops: Vec<(LoopSettings, StaticSoundData)>,
    one_shots: Vec<(OneShotSettings, StaticSoundData)>,
}

impl Library {
    /// Leaves out what is missing or invalid, with one warning for each.
    pub fn load(sounds_directory: &Path) -> Self {
        let entries = match std::fs::read_dir(sounds_directory) {
            Ok(entries) => entries,
            Err(error) => {
                log::warn!(
                    "no sound: cannot read {}: {error}",
                    sounds_directory.display()
                );
                return Self::default();
            }
        };
        let mut files = HashMap::new();
        let mut sets = Vec::new();
        for directory in entries.flatten().map(|entry| entry.path()) {
            let settings_path = directory.join(SETTINGS_FILE);
            if !settings_path.is_file() {
                continue;
            }
            let settings: SoundsFile = match read_file(&settings_path) {
                Ok(settings) => settings,
                Err(error) => {
                    log::warn!("sounds left out: {error:#}");
                    continue;
                }
            };
            let mut find_sound = |file: &str| {
                files
                    .entry(file.to_owned())
                    .or_insert_with(|| load_sound(&sounds_directory.join(file)))
                    .clone()
            };
            sets.push(SoundSet {
                name: directory
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                loops: settings
                    .loops
                    .into_iter()
                    .filter_map(|settings| {
                        let sound = find_sound(&settings.file)?;
                        Some((settings, sound))
                    })
                    .collect(),
                one_shots: settings
                    .one_shots
                    .into_iter()
                    .filter_map(|settings| {
                        let sound = find_sound(&settings.file)?;
                        Some((settings, sound))
                    })
                    .collect(),
            });
        }
        Self { sets }
    }

    /// Index in `sets` of the sounds of a vehicle.
    pub fn set_of_vehicle(&self, name: &str) -> Option<usize> {
        self.find_set(name).or_else(|| self.generic_set())
    }

    pub fn generic_set(&self) -> Option<usize> {
        self.find_set(GENERIC_SET)
    }

    pub fn rain_set(&self) -> Option<usize> {
        self.find_set(RAIN_SET)
    }

    fn find_set(&self, name: &str) -> Option<usize> {
        self.sets.iter().position(|set| set.name == name)
    }
}

impl SoundSet {
    pub fn one_shots(
        &self,
        event: OneShotEvent,
    ) -> impl Iterator<Item = &(OneShotSettings, StaticSoundData)> {
        self.one_shots
            .iter()
            .filter(move |(settings, _)| settings.event == event)
    }
}

fn load_sound(path: &Path) -> Option<StaticSoundData> {
    let result = StaticSoundData::from_file(path)
        .map_err(|error| anyhow::anyhow!("{error}"))
        .and_then(|sound| {
            ensure!(sound.num_frames() > 0, "the file is empty");
            Ok(sound)
        });
    result
        .inspect_err(|error| log::warn!("sound left out: {}: {error}", path.display()))
        .ok()
}
