//! Safe saving. The files of a route are written together in a side folder, which is renamed once
//! complete: from then on the save is finished, even if the game stops before the files are in
//! place. The next opening puts them there.

use std::collections::HashMap;
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use anyhow::{Context, ensure};
use railer_sim::format::imported_scenery::{self, BUILDINGS_FILE, PACK_FILES, VEGETATION_FILE};
use railer_sim::format::scenery::SceneryFile;
use railer_sim::format::track::TrackFile;
use railer_sim::format::yard::{Siding, YardFile};
use railer_sim::format::{ContentFile, parse};
use ron::extensions::Extensions;
use ron::ser::PrettyConfig;
use serde::Serialize;

use super::document::RouteContent;
use super::workspace::Workspace;

const ROUTE_FILE: &str = "route.ron";
const TRACK_FILE: &str = "track.ron";
const SCENERY_FILE: &str = "scenery.ron";
const WORKSPACE_FILE: &str = "editor.ron";
const YARD_FILE: &str = "yard.ron";
/// In `FILE_NAMES`.
const YARD_INDEX: usize = 4;
const FILE_COUNT: usize = 7;
const FILE_NAMES: [&str; FILE_COUNT] = [
    ROUTE_FILE,
    TRACK_FILE,
    SCENERY_FILE,
    WORKSPACE_FILE,
    YARD_FILE,
    BUILDINGS_FILE,
    VEGETATION_FILE,
];

const INCOMPLETE_SAVE: &str = ".saving";
const COMPLETE_SAVE: &str = ".saved";
/// Below it, lists and structures stay on one line.
const INDENTED_DEPTH: usize = 4;

/// Where everything is, for one route.
#[derive(Clone, Debug)]
pub struct RouteFolders {
    /// The files of the route, in git.
    pub route: PathBuf,
    /// Its content pack, outside git, with what can be imported again.
    pub pack: PathBuf,
    /// The files of the previous save.
    pub backup: PathBuf,
    /// Work that was not saved.
    pub autosave: PathBuf,
}

/// The files of a route, in the order of `FILE_NAMES`. One that is missing is left as it is on the
/// disk.
pub struct RouteFiles([Option<Vec<u8>>; FILE_COUNT]);

/// Fingerprints of the files as the editor last read or wrote them.
pub struct KnownFiles(HashMap<&'static str, Vec<u64>>);

pub struct LoadedFiles {
    pub content: RouteContent,
    pub workspace: Workspace,
    pub known_files: KnownFiles,
    /// Why imported buildings or vegetation are not in the content.
    pub warning: Option<String>,
}

impl RouteFolders {
    pub fn new(folder: &str) -> Self {
        let editor = Path::new("content-packs/editor");
        Self {
            route: Path::new("content/routes").join(folder),
            pack: Path::new("content-packs/routes").join(folder),
            backup: editor.join("backup").join(folder),
            autosave: editor.join("autosave").join(folder),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        if PACK_FILES.contains(&name) {
            self.pack.join(name)
        } else {
            self.route.join(name)
        }
    }
}

impl RouteFiles {
    pub fn new(content: &RouteContent, workspace: &Workspace) -> anyhow::Result<Self> {
        let (scenery, [buildings, vegetation]) = imported_scenery::split(&content.scenery);
        Ok(Self([
            Some(to_ron(&*content.route)?),
            Some(to_ron(&*content.track)?),
            Some(to_ron(&scenery)?),
            Some(to_ron(workspace)?),
            Some(to_ron(&*content.yard)?),
            buildings,
            vegetation,
        ]))
    }

    /// That file is often written by hand: it keeps its comments while the yards stay the same, and a
    /// route without any yard does not get one.
    pub fn leave_out_same_yard(&mut self, folders: &RouteFolders) -> anyhow::Result<()> {
        let on_disk = match fs::read(folders.path(YARD_FILE)) {
            Ok(bytes) => parse_file(&bytes).ok(),
            Err(_) => Some(YardFile::empty()),
        };
        if let Some(on_disk) = on_disk
            && self.0[YARD_INDEX] == Some(to_ron::<YardFile>(&on_disk)?)
        {
            self.0[YARD_INDEX] = None;
        }
        Ok(())
    }

    fn iter(&self) -> impl Iterator<Item = (&'static str, &[u8])> {
        FILE_NAMES
            .into_iter()
            .zip(&self.0)
            .filter_map(|(name, bytes)| Some((name, bytes.as_deref()?)))
    }
}

/// With the same options as the reader in `railer_sim::format`.
/// As the files of a route are written.
pub fn to_ron<T: Serialize>(value: &T) -> anyhow::Result<Vec<u8>> {
    let options = ron::Options::default()
        .with_default_extension(Extensions::IMPLICIT_SOME | Extensions::UNWRAP_VARIANT_NEWTYPES);
    let layout = PrettyConfig::new()
        .depth_limit(INDENTED_DEPTH)
        .new_line("\n");
    let mut text = options.to_string_pretty(value, layout)?;
    text.push('\n');
    Ok(text.into_bytes())
}

/// Scenery, editor state, yards and imported elements can be missing.
pub fn load(folders: &RouteFolders) -> anyhow::Result<LoadedFiles> {
    finish_interrupted_save(folders)?;
    let files = read_files(|name| folders.path(name))?;
    let known_files = KnownFiles(
        FILE_NAMES
            .into_iter()
            .zip(&files)
            .map(|(name, bytes)| (name, vec![fingerprint(bytes.as_deref())]))
            .collect(),
    );
    parse_files(&folders.route, &files, known_files)
}

fn parse_files(
    folder: &Path,
    [route, track, scenery, workspace, yard, pack @ ..]: &[Option<Vec<u8>>; FILE_COUNT],
    known_files: KnownFiles,
) -> anyhow::Result<LoadedFiles> {
    let invalid = |name: &str| format!("invalid file {}", folder.join(name).display());
    let mut scenery_file = match scenery {
        Some(bytes) => parse_file(bytes).with_context(|| invalid(SCENERY_FILE))?,
        None => SceneryFile::empty(),
    };
    let warning = imported_scenery::merge(&mut scenery_file, pack.each_ref().map(Option::as_deref))
        .err()
        .map(|error| format!("{error:#}"));
    if let Some(warning) = &warning {
        log::warn!("{}: {warning}", folder.display());
    }
    let required = |bytes: &Option<Vec<u8>>| bytes.clone().context("this file is missing");
    let content = RouteContent {
        route: Arc::new(
            required(route)
                .and_then(|bytes| parse_file(&bytes))
                .with_context(|| invalid(ROUTE_FILE))?,
        ),
        track: Arc::new(
            required(track)
                .and_then(|bytes| parse_file(&bytes))
                .with_context(|| invalid(TRACK_FILE))?,
        ),
        scenery: Arc::new(scenery_file),
        yard: Arc::new(match yard {
            Some(bytes) => parse_file(bytes).with_context(|| invalid(YARD_FILE))?,
            None => YardFile::empty(),
        }),
    };
    content
        .scenery
        .validate()
        .and_then(|()| content.scenery.validate_on(&content.track))
        .with_context(|| invalid(SCENERY_FILE))?;
    content
        .yard
        .validate_on(&content.track)
        .with_context(|| invalid(YARD_FILE))?;
    let workspace = match workspace {
        Some(bytes) => parse_file(bytes).with_context(|| invalid(WORKSPACE_FILE))?,
        None => Workspace::default(),
    };
    Ok(LoadedFiles {
        content,
        workspace,
        known_files,
        warning,
    })
}

fn parse_file<T: ContentFile>(bytes: &[u8]) -> anyhow::Result<T> {
    parse(std::str::from_utf8(bytes).context("expected text in UTF-8")?)
}

/// Refuses to erase the work of another program, unless `overwrite` is set.
pub fn save(
    folders: &RouteFolders,
    files: &RouteFiles,
    known_files: &mut KnownFiles,
    overwrite: bool,
) -> anyhow::Result<()> {
    finish_interrupted_save(folders)?;
    if !overwrite {
        let changed_files = changed_files(folders, known_files)?;
        ensure!(
            changed_files.is_empty(),
            "{} changed on disk since the route was opened: save with overwrite to replace the changes, or open the route again to lose yours",
            changed_files.join(", ")
        );
    }
    // Both versions are ours while the save is not finished.
    for (name, bytes) in files.iter() {
        known_files
            .0
            .entry(name)
            .or_default()
            .push(fingerprint(Some(bytes)));
    }
    replace_files(folders, files, &mut || Ok(()))?;
    for fingerprints in known_files.0.values_mut() {
        fingerprints.drain(..fingerprints.len() - 1);
    }
    remove_folder(&folders.autosave)
}

/// Names of the files another program changed since the editor read or wrote them.
pub fn changed_files(
    folders: &RouteFolders,
    known_files: &KnownFiles,
) -> anyhow::Result<Vec<&'static str>> {
    let files = read_files(|name| folders.path(name))?;
    Ok(FILE_NAMES
        .into_iter()
        .zip(&files)
        .filter(|(name, bytes)| {
            let known = known_files.0.get(name);
            !known.is_some_and(|known| known.contains(&fingerprint(bytes.as_deref())))
        })
        .map(|(name, _)| name)
        .collect())
}

impl KnownFiles {
    /// Of a route that does not exist yet.
    pub fn none() -> Self {
        Self(
            FILE_NAMES
                .into_iter()
                .map(|name| (name, vec![fingerprint(None)]))
                .collect(),
        )
    }
}

/// `before_step` runs before each change on the disk: tests stop there, like a crash would.
fn replace_files(
    folders: &RouteFolders,
    files: &RouteFiles,
    before_step: &mut dyn FnMut() -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let incomplete_save = folders.route.join(INCOMPLETE_SAVE);
    before_step()?;
    write_folder(&incomplete_save, files, before_step)?;

    before_step()?;
    back_up(folders)?;

    before_step()?;
    let complete_save = folders.route.join(COMPLETE_SAVE);
    fs::rename(&incomplete_save, &complete_save).with_context(|| cannot_write(&complete_save))?;
    put_in_place(folders, before_step)
}

fn write_folder(
    folder: &Path,
    files: &RouteFiles,
    before_step: &mut dyn FnMut() -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    remove_folder(folder)?;
    fs::create_dir_all(folder).with_context(|| cannot_write(folder))?;
    for (name, bytes) in files.iter() {
        before_step()?;
        let path = folder.join(name);
        let write = || {
            let mut file = File::create(&path)?;
            file.write_all(bytes)?;
            file.sync_all()
        };
        write().with_context(|| cannot_write(&path))?;
    }
    Ok(())
}

fn back_up(folders: &RouteFolders) -> anyhow::Result<()> {
    let new_backup = folders.backup.with_extension("new");
    remove_folder(&new_backup)?;
    fs::create_dir_all(&new_backup).with_context(|| cannot_write(&new_backup))?;
    for name in FILE_NAMES {
        let path = folders.path(name);
        match fs::copy(&path, new_backup.join(name)) {
            Err(error) if error.kind() != ErrorKind::NotFound => {
                return Err(error).with_context(|| format!("cannot back up {}", path.display()));
            }
            _ => {}
        }
    }
    remove_folder(&folders.backup)?;
    fs::rename(&new_backup, &folders.backup).with_context(|| cannot_write(&folders.backup))
}

/// To call before anything reads the files of a route.
pub fn finish_interrupted_save(folders: &RouteFolders) -> anyhow::Result<()> {
    remove_folder(&folders.route.join(INCOMPLETE_SAVE))?;
    if folders.route.join(COMPLETE_SAVE).exists() {
        put_in_place(folders, &mut || Ok(()))?;
    }
    Ok(())
}

/// Can be started again after an interruption: files already moved are no longer in the folder.
fn put_in_place(
    folders: &RouteFolders,
    before_step: &mut dyn FnMut() -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let complete_save = folders.route.join(COMPLETE_SAVE);
    for name in FILE_NAMES {
        let written_path = complete_save.join(name);
        if written_path.exists() {
            before_step()?;
            let path = folders.path(name);
            move_file(&written_path, &path).with_context(|| cannot_write(&path))?;
        }
    }
    before_step()?;
    remove_folder(&complete_save)
}

/// The content packs can be on another disk, where a file cannot be renamed to.
fn move_file(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    let copy = to.with_added_extension("new");
    fs::copy(from, &copy)?;
    File::options().write(true).open(&copy)?.sync_all()?;
    fs::rename(&copy, to)?;
    fs::remove_file(from)
}

/// Unsaved work, kept apart from the route.
pub fn write_autosave(folders: &RouteFolders, files: &RouteFiles) -> anyhow::Result<()> {
    let new_autosave = folders.autosave.with_extension("new");
    write_folder(&new_autosave, files, &mut || Ok(()))?;
    remove_folder(&folders.autosave)?;
    fs::rename(&new_autosave, &folders.autosave).with_context(|| cannot_write(&folders.autosave))
}

/// When the last autosave was written, if there is one.
pub fn autosave_time(folders: &RouteFolders) -> Option<SystemTime> {
    fs::metadata(folders.autosave.join(ROUTE_FILE))
        .and_then(|metadata| metadata.modified())
        .ok()
}

pub fn load_autosave(folders: &RouteFolders) -> anyhow::Result<LoadedFiles> {
    let mut files = read_files(|name| folders.autosave.join(name))?;
    // Those of the first versions knew nothing of the yards.
    if files[YARD_INDEX].is_none() {
        files[YARD_INDEX] = yard_that_fits(folders, files[1].as_deref())?;
    }
    parse_files(&folders.autosave, &files, KnownFiles::none())
}

/// That of the route, without the sidings whose track changed in the autosave.
fn yard_that_fits(folders: &RouteFolders, track: Option<&[u8]>) -> anyhow::Result<Option<Vec<u8>>> {
    let (Ok(yard), Some(track)) = (fs::read(folders.path(YARD_FILE)), track) else {
        return Ok(None);
    };
    let (mut yard, track): (YardFile, TrackFile) = (parse_file(&yard)?, parse_file(track)?);
    let fits = |siding: &Siding| {
        let alone = YardFile {
            sidings: vec![siding.clone()],
            ..YardFile::empty()
        };
        alone.validate_on(&track).is_ok()
    };
    for siding in yard.sidings.extract_if(.., |siding| !fits(siding)) {
        log::warn!("{} is left out: its track changed", siding.name);
    }
    let YardFile {
        sidings,
        standing_trains,
        ..
    } = &mut yard;
    standing_trains.retain(|entry| sidings.iter().any(|siding| siding.id == entry.siding));
    to_ron(&yard).map(Some)
}

pub fn remove_autosave(folders: &RouteFolders) -> anyhow::Result<()> {
    remove_folder(&folders.autosave)
}

fn read_files(path: impl Fn(&str) -> PathBuf) -> anyhow::Result<[Option<Vec<u8>>; FILE_COUNT]> {
    let mut files = [const { None }; FILE_COUNT];
    for (file, name) in files.iter_mut().zip(FILE_NAMES) {
        let path = path(name);
        *file = match fs::read(&path) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == ErrorKind::NotFound => None,
            Err(error) => {
                return Err(error).with_context(|| format!("cannot read {}", path.display()));
            }
        };
    }
    Ok(files)
}

fn remove_folder(path: &Path) -> anyhow::Result<()> {
    match fs::remove_dir_all(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(error).with_context(|| format!("cannot remove {}", path.display()))
        }
        _ => Ok(()),
    }
}

fn cannot_write(path: &Path) -> String {
    format!("cannot write {}", path.display())
}

/// 0 for a missing file.
fn fingerprint(bytes: Option<&[u8]>) -> u64 {
    bytes.map_or(0, |bytes| {
        let mut hasher = DefaultHasher::new();
        bytes.hash(&mut hasher);
        hasher.finish()
    })
}

#[cfg(test)]
mod tests {
    use anyhow::bail;

    use super::*;
    use crate::test_support::{TemporaryFolders, sample_content};

    #[test]
    fn an_interrupted_save_leaves_one_whole_version() {
        let folders = TemporaryFolders::new("interrupted_save");
        let old = sample_content("Old");
        let new = sample_content("New");
        let old_files = RouteFiles::new(&old, &Workspace::default()).unwrap();
        let new_files = RouteFiles::new(&new, &Workspace::default()).unwrap();
        let mut is_finished = false;
        let mut found_versions = Vec::new();
        for crash_step in 0.. {
            replace_files(&folders, &old_files, &mut || Ok(())).unwrap();
            let mut step = 0;
            let result = replace_files(&folders, &new_files, &mut || {
                step += 1;
                if step > crash_step {
                    bail!("crash");
                }
                Ok(())
            });
            let loaded = load(&folders).unwrap();
            let loaded_files = RouteFiles::new(&loaded.content, &loaded.workspace).unwrap();
            let is_new = loaded_files.0 == new_files.0;
            assert!(is_new || loaded_files.0 == old_files.0, "step {crash_step}");
            found_versions.push(is_new);
            if result.is_ok() {
                is_finished = is_new;
                break;
            }
        }
        assert!(is_finished);
        assert!(found_versions.is_sorted() && !found_versions[0]);
        // The files were moved one by one: some crashes happened in between.
        assert!(found_versions.iter().filter(|is_new| **is_new).count() > FILE_NAMES.len());
        assert_eq!(
            fs::read(folders.backup.join(ROUTE_FILE)).ok(),
            old_files.0[0]
        );
    }

    #[test]
    fn a_route_opens_without_its_imported_buildings_and_keeps_expecting_them() {
        let folders = TemporaryFolders::new("missing_buildings");
        let files = RouteFiles::new(&sample_content("Mine"), &Workspace::default()).unwrap();
        let scenery = String::from_utf8(files.0[2].clone().unwrap()).unwrap();
        assert!(!scenery.contains("BATIMENT1"), "{scenery}");
        let mut known_files = KnownFiles::none();
        save(&folders, &files, &mut known_files, false).unwrap();
        assert!(load(&folders).unwrap().warning.is_none());

        let pack = fs::read(folders.pack.join(BUILDINGS_FILE)).unwrap();
        fs::remove_file(folders.pack.join(BUILDINGS_FILE)).unwrap();
        let loaded = load(&folders).unwrap();
        assert!(loaded.warning.unwrap().contains("1 imported buildings"));
        assert!(loaded.content.scenery.buildings.is_empty());
        let files = RouteFiles::new(&loaded.content, &loaded.workspace).unwrap();
        save(&folders, &files, &mut { loaded.known_files }, false).unwrap();

        // The file comes back, for example with the content packs of another computer.
        fs::write(folders.pack.join(BUILDINGS_FILE), pack).unwrap();
        let loaded = load(&folders).unwrap();
        assert!(loaded.warning.is_none());
        assert_eq!(loaded.content.scenery.buildings.len(), 1);
    }

    #[test]
    fn changes_of_another_program_are_not_erased() {
        let folders = TemporaryFolders::new("changed_on_disk");
        let files = RouteFiles::new(&sample_content("Mine"), &Workspace::default()).unwrap();
        let mut known_files = KnownFiles::none();
        save(&folders, &files, &mut known_files, false).unwrap();
        save(&folders, &files, &mut known_files, false).unwrap();

        let route_path = folders.route.join(ROUTE_FILE);
        let theirs = fs::read_to_string(&route_path)
            .unwrap()
            .replace("Mine", "Theirs");
        fs::write(&route_path, &theirs).unwrap();
        let error = save(&folders, &files, &mut known_files, false).unwrap_err();
        assert!(error.to_string().contains(ROUTE_FILE), "{error}");
        assert_eq!(fs::read_to_string(&route_path).unwrap(), theirs);
        save(&folders, &files, &mut known_files, true).unwrap();
        assert!(changed_files(&folders, &known_files).unwrap().is_empty());
    }
}
