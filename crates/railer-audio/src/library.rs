//! The sounds of every vehicle, read once when the game starts.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::ensure;
use kira::sound::static_sound::StaticSoundData;
use railer_sim::format::read_file;

use super::sounds_file::{LoopSettings, OneShotEvent, OneShotSettings, SoundsFile};
use railer_play::catalogue::TRAINS_FOLDER;
use railer_play::simulation::ensure_content_name;
use railer_play::sound_state::TrainNames;

/// For the vehicles without a folder of their own, and for the surroundings.
const GENERIC_SET: &str = "generic";
/// Added to those of every vehicle.
const RAIN_SET: &str = "rain";
const SETTINGS_FILE: &str = "sounds.ron";

#[derive(Default)]
pub struct Library {
    pub sets: Vec<SoundSet>,
}

/// A folder of `content-packs/sounds`, or the sounds of a train folder.
pub struct SoundSet {
    name: String,
    settings_path: PathBuf,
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
            let name = directory.file_name().unwrap_or_default();
            let name = name.to_string_lossy().into_owned();
            sets.extend(SoundSet::read(name, &directory, |file| {
                files
                    .entry(file.to_owned())
                    .or_insert_with(|| load_sound(&sounds_directory.join(file)))
                    .clone()
            }));
        }
        Self { sets }
    }

    /// Adds the set of each train folder that has one, named `trains/<train>`. Its sounds are in the
    /// folder of the train.
    pub fn add_train_folders(&mut self, trains_directory: &Path) {
        let Ok(entries) = std::fs::read_dir(trains_directory) else {
            return;
        };
        for directory in entries.flatten().map(|entry| entry.path()) {
            let folder = directory.file_name().and_then(|name| name.to_str());
            let Some(folder) = folder.filter(|folder| ensure_content_name(folder).is_ok()) else {
                continue;
            };
            let name = format!("{TRAINS_FOLDER}/{folder}");
            self.sets.extend(SoundSet::read(name, &directory, |file| {
                load_sound(&directory.join(file))
            }));
        }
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
    /// None without a valid `sounds.ron` in the folder.
    fn read(
        name: String,
        directory: &Path,
        mut find_sound: impl FnMut(&str) -> Option<StaticSoundData>,
    ) -> Option<Self> {
        let settings_path = directory.join(SETTINGS_FILE);
        if !settings_path.is_file() {
            return None;
        }
        let settings: SoundsFile = read_file(&settings_path)
            .inspect_err(|error| log::warn!("sounds left out: {error:#}"))
            .ok()?;
        Some(Self {
            name,
            settings_path,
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
        })
    }

    pub fn one_shots<'a>(
        &'a self,
        event: &'a OneShotEvent,
    ) -> impl Iterator<Item = &'a (OneShotSettings, StaticSoundData)> {
        self.one_shots
            .iter()
            .filter(move |(settings, _)| settings.event == *event)
    }

    /// The sounds that use these names stay silent on this vehicle.
    pub fn report_unknown_names(&self, vehicle: &str, names: &TrainNames) {
        let loops = self
            .loops
            .iter()
            .filter_map(|(settings, _)| Some((&settings.file, settings.unknown_name(names)?)));
        let one_shots = self
            .one_shots
            .iter()
            .filter_map(|(settings, _)| Some((&settings.file, settings.unknown_name(names)?)));
        for (file, name) in loops.chain(one_shots) {
            log::error!(
                "{}: {file} left out on {vehicle}, which declares no {name}",
                self.settings_path.display()
            );
        }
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
