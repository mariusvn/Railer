//! Saved trips: one file each, in `saves` beside the settings. A file is a magic text, a version and a
//! header, which the list reads without the rest, then the state of the trip.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, bail, ensure};
use glam::DVec3;
use railer_sim::day_traffic::SavedDay;
use railer_sim::format::read_file;
use railer_sim::format::route_files::{parse_network, read_from};
use railer_sim::format::signalling::SignallingFile;
use railer_sim::format::track::{SegmentId, TrackFile};
use railer_sim::saved_world::{SavedWorld, signalling_fingerprint, track_fingerprint};
use railer_sim::track::Track;
use railer_sim::train::TrainId;
use railer_sim::world::World;
use railer_train::Handling;
use serde::{Deserialize, Serialize};

use crate::cameras::View;
use crate::catalogue::{TRAINS_FOLDER, read_train_file};
use crate::safety_watch::SafetyWatch;
use crate::settings::settings_path;
use crate::simulation::{
    LoadedVehicle, VehicleFiles, ensure_content_name, load_track, load_vehicles,
};
use crate::trip_request::TripRequest;
use railer_renderer::rain::{RailSurface, RainMemory};
use railer_renderer::weather::WeatherConditions;

const MAGIC: &[u8] = b"railer save\n";
const VERSION: u32 = 10;
const EXTENSION: &str = "save";
const MOST_AUTOMATIC_SAVES: usize = 3;
const SIGNALLING_RULES: &str = "content/signalling/france.ron";

/// A line of the list of saves.
pub struct SaveSummary {
    pub file: PathBuf,
    pub saved_at: SystemTime,
    pub line: String,
    pub train: String,
    pub place: String,
    pub clock_seconds: f64,
    pub is_automatic: bool,
    /// Why it cannot be resumed.
    pub fault: Option<String>,
}

#[derive(Debug, Deserialize, PartialEq, Serialize)]
pub struct Header {
    pub saved_at: SystemTime,
    pub line: String,
    /// Folder of `content/routes`.
    pub route: String,
    pub train: String,
    /// The station nearby.
    pub place: String,
    pub clock_seconds: f64,
    pub is_automatic: bool,
    pub fingerprints: Fingerprints,
}

/// Of the files that a saved trip was made with.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Fingerprints {
    /// 0 when only a part of it was read.
    track: u64,
    /// Then those of the segments that the trains stand on or are about to run on: the rest of the
    /// network may change.
    segments: BTreeMap<SegmentId, u64>,
    signalling: Option<u64>,
    /// By folder: of a vehicle of `content`, or of a train.
    vehicles: BTreeMap<String, u64>,
}

#[derive(Deserialize, Serialize)]
pub struct VehicleRef {
    pub folder: String,
    pub train_folder: Option<String>,
}

/// Which vehicles to read.
#[derive(Default, Deserialize, Serialize)]
pub struct SavedFleet {
    pub trains: BTreeMap<TrainId, Vec<VehicleRef>>,
    /// Of the day traffic, for the trains it has yet to make.
    pub consists: BTreeMap<String, Vec<VehicleRef>>,
}

#[derive(Deserialize, Serialize)]
pub struct SavedSimulation {
    pub world: SavedWorld,
    pub day: Option<SavedDay>,
    pub fleet: SavedFleet,
    /// Missing for a company on its map.
    pub player: Option<TrainId>,
    /// The player's train is that of a company, for one service.
    pub is_train_lent: bool,
    pub handling: Handling,
    pub safety_watch: SafetyWatch,
    /// Vehicle and control.
    pub tripped_breakers: Vec<(usize, usize)>,
    pub rails: RailSurface,
    /// The `MissionBook`, already in the form of the file: it cannot be copied.
    pub missions: Vec<u8>,
    /// The `ContractBook`, in the same form.
    pub contracts: Vec<u8>,
}

#[derive(Deserialize, Serialize)]
pub struct SavedTrip {
    pub request: TripRequest,
    pub simulation: SavedSimulation,
    pub weather: WeatherConditions,
    pub rain: RainMemory,
    pub view: View,
    /// Of the front of the player's train, or of the camera without one, around which the ground is
    /// loaded.
    pub position: DVec3,
    /// `Company::save_count` when this world was saved. 0 in free driving.
    pub company_save_count: u64,
}

/// Writes away from the frames, one file at a time. Waits for the last one when dropped.
#[derive(Default)]
pub struct SaveWriter(Option<JoinHandle<()>>);

impl SaveWriter {
    pub fn write(&mut self, file: PathBuf, bytes: Vec<u8>) {
        self.write_in_order(vec![(file, bytes)]);
    }

    /// Each one is written once those before it are.
    pub fn write_in_order(&mut self, files: Vec<(PathBuf, Vec<u8>)>) {
        self.wait();
        self.0 = Some(thread::spawn(move || {
            for (file, bytes) in files {
                if let Err(error) = write_file(&file, &bytes) {
                    log::error!("not saved: {error:#}");
                }
            }
        }));
    }

    pub fn wait(&mut self) {
        if let Some(writing) = self.0.take()
            && writing.join().is_err()
        {
            log::error!("the writing of a save stopped unexpectedly");
        }
    }
}

impl Drop for SaveWriter {
    fn drop(&mut self) {
        self.wait();
    }
}

/// Goes through a temporary file, so that a crash never leaves half a file.
pub(crate) fn write_file(file: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    let write = || {
        if let Some(directory) = file.parent() {
            fs::create_dir_all(directory)?;
        }
        let temporary_path = file.with_extension("tmp");
        let mut temporary = File::create(&temporary_path)?;
        temporary.write_all(bytes)?;
        temporary.sync_all()?;
        drop(temporary);
        fs::rename(&temporary_path, file)?;
        anyhow::Ok(())
    };
    write().with_context(|| format!("cannot write {}", file.display()))
}

pub fn encode(header: &Header, trip: &SavedTrip) -> anyhow::Result<Vec<u8>> {
    let mut bytes = encode_header(header)?;
    bytes.extend(postcard::to_allocvec(trip)?);
    Ok(bytes)
}

fn encode_header(header: &Header) -> anyhow::Result<Vec<u8>> {
    let mut bytes = [MAGIC, &VERSION.to_le_bytes()].concat();
    bytes.extend(postcard::to_allocvec(header)?);
    Ok(bytes)
}

/// Also gives what follows the header.
fn decode_header(bytes: &[u8]) -> anyhow::Result<(Header, &[u8])> {
    let rest = bytes.strip_prefix(MAGIC).context("this is not a save")?;
    let (version, rest) = rest.split_first_chunk().context("the file is cut short")?;
    let version = u32::from_le_bytes(*version);
    ensure!(
        version == VERSION,
        "version: expected {VERSION}, got {version}"
    );
    Ok(postcard::take_from_bytes(rest)?)
}

pub(crate) fn read_header(file: &Path) -> anyhow::Result<Header> {
    let bytes = fs::read(file).with_context(|| format!("cannot read {}", file.display()))?;
    Ok(decode_header(&bytes)?.0)
}

fn directory() -> anyhow::Result<PathBuf> {
    let settings = settings_path().context("this system gives no configuration folder")?;
    Ok(settings.with_file_name("saves"))
}

/// The save of this name, for those who only give a name.
pub fn save_named(name: &str) -> anyhow::Result<PathBuf> {
    let path = Path::new(name);
    ensure!(
        path.file_name().is_some_and(|file| file == name)
            && path.extension().is_some_and(|found| found == EXTENSION),
        "{name:?}: expected the name of a file of GET /saves"
    );
    Ok(directory()?.join(path))
}

/// A new file, or for an automatic save the oldest of its few.
pub fn new_save_path(is_automatic: bool) -> anyhow::Result<PathBuf> {
    let directory = directory()?;
    if !is_automatic {
        let milliseconds = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
        return Ok(directory.join(format!("trip_{milliseconds}.{EXTENSION}")));
    }
    // A missing file comes before any that is there.
    (1..=MOST_AUTOMATIC_SAVES)
        .map(|number| directory.join(format!("automatic_{number}.{EXTENSION}")))
        .min_by_key(|file| {
            fs::metadata(file)
                .and_then(|metadata| metadata.modified())
                .ok()
        })
        .context("no automatic save is allowed")
}

/// The most recent first. An unreadable file is left out, with a line in the log.
pub fn list_saves() -> Vec<SaveSummary> {
    let Ok(entries) = directory().and_then(|directory| Ok(fs::read_dir(directory)?)) else {
        return Vec::new();
    };
    let mut current = CurrentFiles::default();
    let mut saves: Vec<SaveSummary> = entries
        .filter_map(|entry| {
            let file = entry.ok()?.path();
            if file.extension()? != EXTENSION {
                return None;
            }
            let header = fs::read(&file)
                .map_err(anyhow::Error::from)
                .and_then(|bytes| Ok(decode_header(&bytes)?.0))
                .inspect_err(|error| log::warn!("save {}: {error:#}", file.display()))
                .ok()?;
            Some(SaveSummary {
                fault: current.fault(&header),
                file,
                saved_at: header.saved_at,
                line: header.line,
                train: header.train,
                place: header.place,
                clock_seconds: header.clock_seconds,
                is_automatic: header.is_automatic,
            })
        })
        .collect();
    saves.sort_by_key(|save| std::cmp::Reverse(save.saved_at));
    saves
}

pub fn delete_save(file: &Path) -> anyhow::Result<()> {
    fs::remove_file(file).with_context(|| format!("cannot delete {}", file.display()))
}

/// Refused when the files it was made with have changed.
pub fn read_save(file: &Path) -> anyhow::Result<(Header, SavedTrip)> {
    let bytes = fs::read(file).with_context(|| format!("cannot read {}", file.display()))?;
    let read = || -> anyhow::Result<(Header, SavedTrip)> {
        let (header, rest) = decode_header(&bytes)?;
        if let Some(fault) = CurrentFiles::default().fault(&header) {
            bail!(fault);
        }
        Ok((header, postcard::from_bytes(rest)?))
    };
    read().with_context(|| format!("cannot resume {}", file.display()))
}

impl Fingerprints {
    /// Of a track and of all the vehicles read with it. `is_whole` is false for a part of a network.
    pub fn of<'a>(
        track_file: &TrackFile,
        is_whole: bool,
        vehicles: impl Iterator<Item = &'a LoadedVehicle>,
    ) -> anyhow::Result<Self> {
        let mut hashes = BTreeMap::new();
        for vehicle in vehicles {
            let folder = match train_folder_of(&vehicle.files) {
                Some(train) => format!("{TRAINS_FOLDER}/{train}"),
                None => format!("content/vehicles/{}", vehicle.folder),
            };
            if let Entry::Vacant(entry) = hashes.entry(folder) {
                let hash = hash_folder(entry.key())?;
                entry.insert(hash);
            }
        }
        Ok(Self {
            track: if is_whole {
                track_fingerprint(track_file)
            } else {
                0
            },
            segments: BTreeMap::new(),
            signalling: hash_signalling(track_file)?,
            vehicles: hashes,
        })
    }

    /// Before each save.
    pub fn follow(&mut self, world: &World) {
        if !world.has_area() {
            return;
        }
        let trains = world.every_train().map(|(_, train)| train);
        let segments = trains.flat_map(|train| train.travel_path().segments());
        self.segments = segments
            .filter_map(|run| Some((run.segment, hash_segment(&world.network, run.segment)?)))
            .collect();
    }
}

/// Of where it goes, to the millimetre.
fn hash_segment(track: &Track, segment: SegmentId) -> Option<u64> {
    let geometry = track.segment(segment)?;
    let places = [0.0, 0.5, 1.0].map(|share| {
        let position = geometry.pose_at(geometry.length() * share).position;
        [position.x, position.z]
    });
    let numbers = places.into_iter().flatten().chain([geometry.length()]);
    Some(hash(numbers.flat_map(|metres| {
        ((metres * 1000.0).round() as i64).to_le_bytes()
    })))
}

/// The hashes of the files as they are now, each read once for the whole list.
#[derive(Default)]
struct CurrentFiles {
    routes: HashMap<String, Option<(u64, Option<u64>)>>,
    networks: HashMap<String, Option<Track>>,
    folders: HashMap<String, Option<u64>>,
}

impl CurrentFiles {
    fn fault(&mut self, header: &Header) -> Option<String> {
        let saved = &header.fingerprints;
        let track_fault = if saved.segments.is_empty() {
            self.track_fault(header)
        } else {
            self.network_fault(header)
        };
        if track_fault.is_some() {
            return track_fault;
        }
        saved.vehicles.iter().find_map(|(folder, &hash)| {
            let current = self
                .folders
                .entry(folder.clone())
                .or_insert_with(|| hash_folder(folder).ok());
            (*current != Some(hash)).then(|| {
                let name = folder.rsplit('/').next().unwrap_or(folder);
                format!("The train {name} has changed since this trip was saved.")
            })
        })
    }
}

impl CurrentFiles {
    fn track_fault(&mut self, header: &Header) -> Option<String> {
        let saved = &header.fingerprints;
        let route = self.routes.entry(header.route.clone()).or_insert_with(|| {
            let read = || {
                ensure_content_name(&header.route)?;
                let (file, _) = load_track(&Path::new("content/routes").join(&header.route))?;
                anyhow::Ok((track_fingerprint(&file), hash_signalling(&file)?))
            };
            read().inspect_err(|error| log::warn!("{error:#}")).ok()
        });
        let Some((track, signalling)) = *route else {
            return Some("The line of this trip cannot be read.".to_owned());
        };
        if track != saved.track {
            return Some(
                "The track of this line has changed since this trip was saved.".to_owned(),
            );
        }
        if signalling != saved.signalling {
            return Some("The signals have changed since this trip was saved.".to_owned());
        }
        None
    }

    /// Of a save that only holds a part of a network.
    fn network_fault(&mut self, header: &Header) -> Option<String> {
        let network = self
            .networks
            .entry(header.route.clone())
            .or_insert_with(|| {
                let read = || {
                    ensure_content_name(&header.route)?;
                    let directory = Path::new("content/routes").join(&header.route);
                    parse_network(&read_from(&directory, &directory))
                };
                read().inspect_err(|error| log::warn!("{error:#}")).ok()
            });
        let Some(network) = network else {
            return Some("The line of this trip cannot be read.".to_owned());
        };
        let mut segments = header.fingerprints.segments.iter();
        let rules = || -> anyhow::Result<u64> {
            Ok(signalling_fingerprint(&read_file(Path::new(
                SIGNALLING_RULES,
            ))?))
        };
        if let Some(saved) = header.fingerprints.signalling
            && rules().ok() != Some(saved)
        {
            return Some("The signals have changed since this trip was saved.".to_owned());
        }
        let is_changed = segments.any(|(&id, &known)| hash_segment(network, id) != Some(known));
        is_changed.then(|| "The track has changed where the trains of this save are.".to_owned())
    }
}

fn hash_signalling(track_file: &TrackFile) -> anyhow::Result<Option<u64>> {
    if track_file.signals.is_empty() {
        return Ok(None);
    }
    let rules: SignallingFile = read_file(Path::new(SIGNALLING_RULES))?;
    Ok(Some(signalling_fingerprint(&rules)))
}

/// FNV-1a, the same from one build to the next.
fn hash_folder(folder: &str) -> anyhow::Result<u64> {
    let directory = Path::new(folder);
    let mut bytes = if folder.starts_with(TRAINS_FOLDER) {
        let mut bytes = fs::read(directory.join("train.ron"))?;
        let module = directory.join("simulation.wasm");
        if module.is_file() {
            bytes.extend(fs::read(module)?);
        }
        bytes
    } else {
        fs::read(directory.join("vehicle.ron"))?
    };
    // Git may change the ends of the lines.
    bytes.retain(|&byte| byte != b'\r');
    forget_saloons(&mut bytes);
    Ok(hash(bytes))
}

fn hash(bytes: impl IntoIterator<Item = u8>) -> u64 {
    bytes.into_iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// What the passengers need changes nothing for a train, and came after the first saves.
fn forget_saloons(bytes: &mut Vec<u8>) {
    let find = |bytes: &[u8], text: &[u8]| {
        bytes
            .windows(text.len())
            .position(|window| window == text)
            .map(|place| place + text.len())
    };
    const START: &[u8] = b"\n    saloons: [";
    if let Some(after_start) = find(bytes, START)
        && let Some(length) = find(&bytes[after_start..], b"\n    ],")
    {
        bytes.drain(after_start - START.len()..after_start + length);
    }
}

fn train_folder_of(files: &VehicleFiles) -> Option<&str> {
    files
        .cab_name
        .strip_prefix(TRAINS_FOLDER)?
        .strip_prefix('/')
}

impl VehicleRef {
    pub fn new(folder: &str, files: &VehicleFiles) -> Self {
        Self {
            folder: folder.to_owned(),
            train_folder: train_folder_of(files).map(str::to_owned),
        }
    }
}

/// The vehicles of a saved train or consist, in order.
pub fn load_saved_vehicles(vehicles: &[VehicleRef]) -> anyhow::Result<Vec<LoadedVehicle>> {
    let mut loaded = Vec::with_capacity(vehicles.len());
    for group in vehicles.chunk_by(|first, second| first.train_folder == second.train_folder) {
        let train_folder = group[0].train_folder.as_deref();
        let train_file = train_folder.map(read_train_file).transpose()?;
        loaded.extend(load_vehicles(
            group.iter().map(|vehicle| vehicle.folder.as_str()),
            train_folder.zip(train_file.as_ref()),
        )?);
    }
    Ok(loaded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_is_read_back_and_an_unknown_version_refused() {
        let header = Header {
            saved_at: SystemTime::now(),
            line: "Line".to_owned(),
            route: "test_route".to_owned(),
            train: "Train".to_owned(),
            place: "Station".to_owned(),
            clock_seconds: 30_600.5,
            is_automatic: true,
            fingerprints: Fingerprints::default(),
        };
        let mut bytes = encode_header(&header).unwrap();
        bytes.extend(b"state");
        let (read, rest) = decode_header(&bytes).unwrap();
        assert_eq!((read, rest), (header, b"state".as_slice()));

        bytes[MAGIC.len()] += 1;
        assert!(decode_header(&bytes).is_err());
    }

    #[test]
    fn the_seats_of_the_passengers_do_not_make_older_saves_unusable() {
        let content = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
        // Of the file before its `saloons` were added.
        let hash = hash_folder(&format!("{content}/vehicles/z27500")).unwrap();
        assert_eq!(hash, 0x1bad_1903_b9ca_5b27);
    }
}
