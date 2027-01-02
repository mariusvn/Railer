//! Safe saving. The files of a route are written together in a side folder, which is renamed once
//! complete: from then on the save is finished, even if the game stops before the files are in
//! place. The next opening puts them there.
//!
//! Only the files that changed are written, so that working in one square of a long route leaves the
//! others alone. Files are named from the folder of the route or of its content pack.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use anyhow::{Context, ensure};
use railer_sim::format::imported_scenery::{self, PACK_FILES};
use railer_sim::format::network::NetworkFile;
use railer_sim::format::route_files::{
    FileReader, NETWORK_FILE, ROUTE_FILE, SCENERY_FILE, SQUARES_FILE, TRACK_FILE, is_in_pack,
    parse_route, parse_scenery, parse_track, read_bytes,
};
use railer_sim::format::scenery::SceneryFile;
use railer_sim::format::squares::{
    SquareEntry, SquareIndexFile, scenery_extent, split_scenery, split_track, track_extent,
};
use railer_sim::format::track::TrackFile;
use railer_sim::format::yard::{Siding, YardFile};
use railer_sim::format::{ContentFile, parse};
use ron::extensions::Extensions;
use ron::ser::PrettyConfig;
use serde::Serialize;

use super::document::RouteContent;
use super::workspace::Workspace;

const WORKSPACE_FILE: &str = "editor.ron";
const YARD_FILE: &str = "yard.ron";

const INCOMPLETE_SAVE: &str = ".saving";
const COMPLETE_SAVE: &str = ".saved";
/// Added to the name of a file that a save removes, in the folder of that save.
const REMOVED: &str = "removed";
/// Below it, lists and structures stay on one line.
const INDENTED_DEPTH: usize = 4;
/// The same for the atlas: each segment on its line.
const NETWORK_DEPTH: usize = 2;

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

/// The files of a route, by name.
pub struct RouteFiles {
    written: BTreeMap<String, Vec<u8>>,
    /// Files of the content pack that could not be read: they stay as they are on the disk.
    kept: BTreeSet<String>,
}

/// Fingerprints of the files as the editor last read or wrote them. 0 for one that did not exist, as
/// for those that are not there.
pub struct KnownFiles(HashMap<String, Vec<u64>>);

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
        if is_in_pack(name) {
            self.pack.join(name)
        } else {
            self.route.join(name)
        }
    }
}

impl RouteFiles {
    pub fn new(content: &RouteContent, workspace: &Workspace) -> anyhow::Result<Self> {
        let mut files = Self {
            written: BTreeMap::new(),
            kept: BTreeSet::new(),
        };
        files.write(ROUTE_FILE, to_ron(&*content.route)?);
        files.write(WORKSPACE_FILE, to_ron(workspace)?);
        files.write(YARD_FILE, to_ron(&*content.yard)?);
        let Some(side) = content.route.square_side else {
            files.write(TRACK_FILE, to_ron(&*content.track)?);
            files.write_scenery(&content.scenery, str::to_owned)?;
            return Ok(files);
        };

        let tracks = split_track(&content.track, side);
        let (shared, sceneries) = split_scenery(&content.scenery, &content.track, side);
        files.write(SCENERY_FILE, to_ron(&shared)?);
        // Until the whole files of before the cut are read, their elements are in no square.
        for (name, is_expected) in PACK_FILES.into_iter().zip([
            shared.imported_buildings.is_some(),
            shared.imported_vegetation.is_some(),
        ]) {
            if is_expected {
                files.kept.insert(name.to_owned());
            }
        }
        let ids: BTreeSet<_> = tracks.keys().chain(sceneries.keys()).copied().collect();
        let mut squares = Vec::new();
        for id in ids {
            let (track, scenery) = (tracks.get(&id), sceneries.get(&id));
            if let Some(track) = track {
                files.write(&id.file(TRACK_FILE), to_ron(track)?);
            }
            if let Some(scenery) = scenery {
                files.write_scenery(scenery, |name| id.file(name))?;
            }
            squares.push(SquareEntry {
                id,
                track: track.and_then(track_extent),
                scenery: scenery.and_then(scenery_extent),
            });
        }
        let index = SquareIndexFile {
            version: SquareIndexFile::VERSION,
            squares,
        };
        files.write(SQUARES_FILE, to_ron(&index)?);
        let network = NetworkFile::from_track(&content.track);
        files.write(NETWORK_FILE, to_indented_ron(&network, NETWORK_DEPTH)?);
        Ok(files)
    }

    /// The file of the yards is often written by hand: it keeps its comments while they stay the same, and a
    /// route without any yard does not get one.
    pub fn leave_out_same_yard(&mut self, folders: &RouteFolders) -> anyhow::Result<()> {
        let on_disk = match read_bytes(&folders.path(YARD_FILE))? {
            Some(bytes) => parse_file(&bytes).ok(),
            None => Some(YardFile::empty()),
        };
        if let Some(on_disk) = on_disk
            && self.written.get(YARD_FILE) == Some(&to_ron::<YardFile>(&on_disk)?)
        {
            self.written.remove(YARD_FILE);
            self.kept.insert(YARD_FILE.to_owned());
        }
        Ok(())
    }

    fn write(&mut self, name: &str, bytes: Vec<u8>) {
        self.written.insert(name.to_owned(), bytes);
    }

    /// With the files of its content pack.
    fn write_scenery(
        &mut self,
        scenery: &SceneryFile,
        full_name: impl Fn(&str) -> String,
    ) -> anyhow::Result<()> {
        let (file, contents) = imported_scenery::split(scenery);
        self.write(&full_name(SCENERY_FILE), to_ron(&file)?);
        let are_expected = [
            file.imported_buildings.is_some(),
            file.imported_vegetation.is_some(),
        ];
        for ((name, content), is_expected) in PACK_FILES.into_iter().zip(contents).zip(are_expected)
        {
            let name = full_name(name);
            match content {
                None => {
                    self.kept.insert(name);
                }
                Some(bytes) if is_expected => self.write(&name, bytes),
                // Without any imported element, there is no file.
                Some(_) => {}
            }
        }
        Ok(())
    }
}

/// As the files of a route are written, with the same options as the reader in `railer_sim::format`.
pub fn to_ron<T: Serialize>(value: &T) -> anyhow::Result<Vec<u8>> {
    to_indented_ron(value, INDENTED_DEPTH)
}

fn to_indented_ron<T: Serialize>(value: &T, depth: usize) -> anyhow::Result<Vec<u8>> {
    let options = ron::Options::default()
        .with_default_extension(Extensions::IMPLICIT_SOME | Extensions::UNWRAP_VARIANT_NEWTYPES);
    let layout = PrettyConfig::new().depth_limit(depth).new_line("\n");
    let mut text = options.to_string_pretty(value, layout)?;
    text.push('\n');
    Ok(text.into_bytes())
}

/// Scenery, editor state, yards and imported elements can be missing.
pub fn load(folders: &RouteFolders) -> anyhow::Result<LoadedFiles> {
    finish_interrupted_save(folders)?;
    let known_files = RefCell::new(KnownFiles::none());
    let read = |name: &str| {
        let bytes = read_bytes(&folders.path(name))?;
        let fingerprint = fingerprint(bytes.as_deref());
        let mut known_files = known_files.borrow_mut();
        known_files.0.insert(name.to_owned(), vec![fingerprint]);
        Ok(bytes)
    };
    let (content, workspace, warning) = parse_files(&folders.route, &read)?;
    // Made from the others, or not read any more once the route is cut.
    for name in [NETWORK_FILE, TRACK_FILE].into_iter().chain(PACK_FILES) {
        if !known_files.borrow().0.contains_key(name) {
            read(name)?;
        }
    }
    Ok(LoadedFiles {
        content,
        workspace,
        known_files: known_files.into_inner(),
        warning,
    })
}

fn parse_files(
    folder: &Path,
    read: &FileReader,
) -> anyhow::Result<(RouteContent, Workspace, Option<String>)> {
    let parse_content = || {
        let route = parse_route(read)?;
        let track = parse_track(&route, read, None)?;
        let (scenery, warning) = parse_scenery(&route, read, None)?;
        scenery
            .validate()
            .and_then(|()| scenery.validate_on(&track))
            .with_context(|| format!("invalid file {SCENERY_FILE}"))?;
        let yard = match read(YARD_FILE)? {
            Some(bytes) => parse_file(&bytes),
            None => Ok(YardFile::empty()),
        };
        let yard = yard
            .and_then(|yard: YardFile| yard.validate_on_file(&track).map(|()| yard))
            .with_context(|| format!("invalid file {YARD_FILE}"))?;
        let content = RouteContent {
            route: Arc::new(route),
            track: Arc::new(track),
            scenery: Arc::new(scenery),
            yard: Arc::new(yard),
        };
        let workspace = match read(WORKSPACE_FILE)? {
            Some(bytes) => {
                parse_file(&bytes).with_context(|| format!("invalid file {WORKSPACE_FILE}"))?
            }
            None => Workspace::default(),
        };
        anyhow::Ok((content, workspace, warning))
    };
    let parsed = parse_content().with_context(|| folder.display().to_string())?;
    if let Some(warning) = &parsed.2 {
        log::warn!("{}: {warning}", folder.display());
    }
    Ok(parsed)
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
        let names: BTreeSet<&str> = known_files.names().chain(files.names()).collect();
        let changed_files = changed_among(folders, known_files, names)?;
        ensure!(
            changed_files.is_empty(),
            "{} changed on disk since the route was opened: save with overwrite to replace the changes, or open the route again to lose yours",
            changed_files.join(", ")
        );
    }
    let changes = Changes::to(folders, files, known_files)?;
    // Both versions are ours while the save is not finished.
    for (name, bytes) in &changes.0 {
        let known = known_files.0.entry(name.clone()).or_default();
        known.push(fingerprint(*bytes));
    }
    changes.apply(folders, &mut || Ok(()))?;
    for fingerprints in known_files.0.values_mut() {
        fingerprints.drain(..fingerprints.len() - 1);
    }
    remove_folder(&folders.autosave)
}

/// Changes a route without the editor: for tools. Returns why imported elements are missing.
pub fn rewrite(
    route: &str,
    change: impl FnOnce(&mut RouteContent) -> anyhow::Result<()>,
) -> anyhow::Result<Option<String>> {
    let folders = RouteFolders::new(route);
    let mut loaded = load(&folders)?;
    change(&mut loaded.content)?;
    loaded.content.validate()?;
    let mut files = RouteFiles::new(&loaded.content, &loaded.workspace)?;
    files.leave_out_same_yard(&folders)?;
    save(&folders, &files, &mut loaded.known_files, false)?;
    Ok(loaded.warning)
}

/// Names of the files another program changed since the editor read or wrote them.
pub fn changed_files(
    folders: &RouteFolders,
    known_files: &KnownFiles,
) -> anyhow::Result<Vec<String>> {
    changed_among(folders, known_files, known_files.names())
}

fn changed_among<'a>(
    folders: &RouteFolders,
    known_files: &KnownFiles,
    names: impl IntoIterator<Item = &'a str>,
) -> anyhow::Result<Vec<String>> {
    let mut changed = Vec::new();
    for name in names {
        let found = fingerprint(read_bytes(&folders.path(name))?.as_deref());
        let is_known = match known_files.0.get(name) {
            Some(known) => known.contains(&found),
            None => found == fingerprint(None),
        };
        if !is_known {
            changed.push(name.to_owned());
        }
    }
    changed.sort();
    Ok(changed)
}

impl RouteFiles {
    fn names(&self) -> impl Iterator<Item = &str> {
        self.written.keys().map(String::as_str)
    }
}

impl KnownFiles {
    /// Of a route that does not exist yet.
    pub fn none() -> Self {
        let names = [ROUTE_FILE, SCENERY_FILE, WORKSPACE_FILE];
        Self(
            names
                .into_iter()
                .map(|name| (name.to_owned(), vec![fingerprint(None)]))
                .collect(),
        )
    }

    fn names(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }
}

/// What a save does to the files on the disk: their new content, or None for those to remove.
struct Changes<'a>(BTreeMap<String, Option<&'a [u8]>>);

impl<'a> Changes<'a> {
    fn to(
        folders: &RouteFolders,
        files: &'a RouteFiles,
        known_files: &KnownFiles,
    ) -> anyhow::Result<Self> {
        let mut changes = BTreeMap::new();
        for (name, bytes) in &files.written {
            if read_bytes(&folders.path(name))?.as_deref() != Some(bytes) {
                changes.insert(name.clone(), Some(bytes.as_slice()));
            }
        }
        // Such as those of a square that is now empty.
        for name in known_files.names() {
            let is_left = files.written.contains_key(name) || files.kept.contains(name);
            if !is_left && folders.path(name).exists() {
                changes.insert(name.to_owned(), None);
            }
        }
        Ok(Self(changes))
    }

    /// `before_step` runs before each change on the disk: tests stop there, like a crash would.
    fn apply(
        &self,
        folders: &RouteFolders,
        before_step: &mut dyn FnMut() -> anyhow::Result<()>,
    ) -> anyhow::Result<()> {
        if self.0.is_empty() {
            return Ok(());
        }
        let incomplete_save = folders.route.join(INCOMPLETE_SAVE);
        before_step()?;
        remove_folder(&incomplete_save)?;
        for (name, bytes) in &self.0 {
            before_step()?;
            match bytes {
                Some(bytes) => write_file(&incomplete_save.join(name), bytes)?,
                None => {
                    let path = incomplete_save.join(name).with_added_extension(REMOVED);
                    write_file(&path, &[])?;
                }
            }
        }

        before_step()?;
        self.back_up(folders)?;

        before_step()?;
        let complete_save = folders.route.join(COMPLETE_SAVE);
        fs::rename(&incomplete_save, &complete_save)
            .with_context(|| cannot_write(&complete_save))?;
        put_in_place(folders, before_step)
    }

    fn back_up(&self, folders: &RouteFolders) -> anyhow::Result<()> {
        let new_backup = folders.backup.with_extension("new");
        remove_folder(&new_backup)?;
        fs::create_dir_all(&new_backup).with_context(|| cannot_write(&new_backup))?;
        for name in self.0.keys() {
            let path = folders.path(name);
            if path.exists() {
                let copy = new_backup.join(name);
                create_parent(&copy)
                    .and_then(|()| fs::copy(&path, &copy))
                    .with_context(|| format!("cannot back up {}", path.display()))?;
            }
        }
        remove_folder(&folders.backup)?;
        fs::rename(&new_backup, &folders.backup).with_context(|| cannot_write(&folders.backup))
    }
}

fn write_file(path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    let write = || {
        create_parent(path)?;
        let mut file = File::create(path)?;
        file.write_all(bytes)?;
        file.sync_all()
    };
    write().with_context(|| cannot_write(path))
}

fn create_parent(path: &Path) -> io::Result<()> {
    path.parent().map_or(Ok(()), fs::create_dir_all)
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
    for name in files_under(&complete_save, "")? {
        before_step()?;
        let written_path = complete_save.join(&name);
        let removed = name.strip_suffix(REMOVED);
        if let Some(name) = removed.and_then(|name| name.strip_suffix('.')) {
            let path = folders.path(name);
            remove_file(&path)
                .and_then(|()| remove_file(&written_path))
                .with_context(|| format!("cannot remove {}", path.display()))?;
            // The folder of a square, which stays while it holds something else.
            if let Some(folder) = path.parent().filter(|_| name.contains('/')) {
                let _ = fs::remove_dir(folder);
            }
        } else {
            let path = folders.path(&name);
            move_file(&written_path, &path).with_context(|| cannot_write(&path))?;
        }
    }
    before_step()?;
    remove_folder(&complete_save)
}

/// Their names from `folder`, in order, with `/` between folders. `inside` is where to look from
/// there, empty or with a `/` at its end.
fn files_under(folder: &Path, inside: &str) -> anyhow::Result<Vec<String>> {
    let path = folder.join(inside);
    let mut names = Vec::new();
    for entry in fs::read_dir(&path).with_context(|| format!("cannot read {}", path.display()))? {
        let entry = entry?;
        let name = format!("{inside}{}", entry.file_name().to_string_lossy());
        if entry.file_type()?.is_dir() {
            names.extend(files_under(folder, &format!("{name}/"))?);
        } else {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

/// Nothing when it is already gone.
fn remove_file(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// The content packs can be on another disk, where a file cannot be renamed to.
fn move_file(from: &Path, to: &Path) -> io::Result<()> {
    create_parent(to)?;
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    let copy = to.with_added_extension("new");
    fs::copy(from, &copy)?;
    File::options().write(true).open(&copy)?.sync_all()?;
    fs::rename(&copy, to)?;
    fs::remove_file(from)
}

/// Unsaved work, kept apart from the route, with all its files.
pub fn write_autosave(folders: &RouteFolders, files: &RouteFiles) -> anyhow::Result<()> {
    let new_autosave = folders.autosave.with_extension("new");
    remove_folder(&new_autosave)?;
    for (name, bytes) in &files.written {
        write_file(&new_autosave.join(name), bytes)?;
    }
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
    let read = |name: &str| read_bytes(&folders.autosave.join(name));
    let (mut content, workspace, warning) = parse_files(&folders.autosave, &read)?;
    // Those of the first versions knew nothing of the yards.
    if !folders.autosave.join(YARD_FILE).exists() {
        content.yard = Arc::new(yard_that_fits(folders, &content.track)?);
    }
    Ok(LoadedFiles {
        content,
        workspace,
        known_files: KnownFiles::none(),
        warning,
    })
}

/// That of the route, without the sidings whose track changed in the autosave.
fn yard_that_fits(folders: &RouteFolders, track: &TrackFile) -> anyhow::Result<YardFile> {
    let Some(yard) = read_bytes(&folders.path(YARD_FILE))? else {
        return Ok(YardFile::empty());
    };
    let mut yard: YardFile = parse_file(&yard)?;
    let fits = |siding: &Siding| {
        let alone = YardFile {
            sidings: vec![siding.clone()],
            ..YardFile::empty()
        };
        alone.validate_on_file(track).is_ok()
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
    Ok(yard)
}

pub fn remove_autosave(folders: &RouteFolders) -> anyhow::Result<()> {
    remove_folder(&folders.autosave)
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
    use railer_sim::format::imported_scenery::BUILDINGS_FILE;
    use railer_sim::format::route::RouteFile;

    use super::*;
    use crate::test_support::{TemporaryFolders, sample_content};

    /// The sample route, cut when it has a side.
    fn sample_files(name: &str, square_side: Option<u32>) -> RouteFiles {
        let mut content = sample_content(name);
        content.route = Arc::new(RouteFile {
            square_side,
            ..(*content.route).clone()
        });
        RouteFiles::new(&content, &Workspace::default()).unwrap()
    }

    fn files_on_disk(folders: &RouteFolders) -> RouteFiles {
        let loaded = load(folders).unwrap();
        assert!(loaded.warning.is_none(), "{:?}", loaded.warning);
        RouteFiles::new(&loaded.content, &loaded.workspace).unwrap()
    }

    #[test]
    fn an_interrupted_save_leaves_one_whole_version() {
        let folders = TemporaryFolders::new("interrupted_save");
        let old_files = sample_files("Old", None);
        // Files appear, change and disappear.
        let new_files = sample_files("New", Some(1000));
        let mut is_finished = false;
        let mut found_versions = Vec::new();
        for crash_step in 0.. {
            let mut known_files = load(&folders).map_or(KnownFiles::none(), |it| it.known_files);
            save(&folders, &old_files, &mut known_files, true).unwrap();
            let mut step = 0;
            let changes = Changes::to(&folders, &new_files, &known_files).unwrap();
            let result = changes.apply(&folders, &mut || {
                step += 1;
                if step > crash_step {
                    bail!("crash");
                }
                Ok(())
            });
            let loaded_files = files_on_disk(&folders);
            let is_new = loaded_files.written == new_files.written;
            assert!(
                is_new || loaded_files.written == old_files.written,
                "step {crash_step}"
            );
            found_versions.push(is_new);
            if result.is_ok() {
                is_finished = is_new;
                break;
            }
        }
        assert!(is_finished);
        assert!(found_versions.is_sorted() && !found_versions[0]);
        // The files were moved one by one: some crashes happened in between.
        let moved_count = found_versions.iter().filter(|is_new| **is_new).count();
        assert!(moved_count > new_files.written.len());
        assert_eq!(
            fs::read(folders.backup.join(ROUTE_FILE)).ok().as_ref(),
            old_files.written.get(ROUTE_FILE)
        );
        assert!(!folders.route.join(TRACK_FILE).exists());
        assert!(!folders.pack.join(BUILDINGS_FILE).exists());
    }

    #[test]
    fn a_save_only_writes_the_squares_that_changed() {
        let folders = TemporaryFolders::new("changed_squares");
        let mut content = sample_content("Cut");
        content.route = Arc::new(RouteFile {
            square_side: Some(1000),
            ..(*content.route).clone()
        });
        let files = RouteFiles::new(&content, &Workspace::default()).unwrap();
        assert!(
            files
                .written
                .keys()
                .filter(|name| name.ends_with(TRACK_FILE))
                .count()
                > 1
        );
        save(&folders, &files, &mut KnownFiles::none(), false).unwrap();
        let known_files = load(&folders).unwrap().known_files;

        let signal = content.track.signals[0].segment;
        Arc::make_mut(&mut content.track).signals[0].distance += 1.0;
        let files = RouteFiles::new(&content, &Workspace::default()).unwrap();
        let changes = Changes::to(&folders, &files, &known_files).unwrap();
        let segment = content.track.segments.iter().find(|it| it.id == signal);
        let start = segment.unwrap().start;
        let square =
            railer_sim::format::squares::SquareId::containing([start.east, start.north], 1000);
        assert_eq!(Vec::from_iter(changes.0.keys()), [&square.file(TRACK_FILE)]);
    }

    #[test]
    fn a_route_opens_without_its_imported_buildings_and_keeps_expecting_them() {
        for (square_side, building_file) in [
            (None, BUILDINGS_FILE),
            (Some(1000), "squares/0_0/buildings.bin"),
        ] {
            let folders = TemporaryFolders::new("missing_buildings");
            let files = sample_files("Mine", square_side);
            let scenery = files
                .written
                .iter()
                .filter(|(name, _)| name.ends_with(SCENERY_FILE));
            for (_, bytes) in scenery {
                assert!(!String::from_utf8_lossy(bytes).contains("BATIMENT1"));
            }
            save(&folders, &files, &mut KnownFiles::none(), false).unwrap();
            assert!(load(&folders).unwrap().warning.is_none());

            let pack = fs::read(folders.pack.join(building_file)).unwrap();
            fs::remove_file(folders.pack.join(building_file)).unwrap();
            let loaded = load(&folders).unwrap();
            assert!(loaded.warning.unwrap().contains("1 imported buildings"));
            assert!(loaded.content.scenery.buildings.is_empty());
            let files = RouteFiles::new(&loaded.content, &loaded.workspace).unwrap();
            save(&folders, &files, &mut { loaded.known_files }, false).unwrap();

            // The file comes back, for example with the content packs of another computer.
            fs::write(folders.pack.join(building_file), pack).unwrap();
            let loaded = load(&folders).unwrap();
            assert!(loaded.warning.is_none());
            assert_eq!(loaded.content.scenery.buildings.len(), 1);
        }
    }

    /// In git, a route may be cut on a computer that does not have its content pack.
    #[test]
    fn a_route_cut_without_its_pack_finds_it_back_later() {
        let folders = TemporaryFolders::new("cut_without_pack");
        let files = sample_files("Mine", None);
        save(&folders, &files, &mut KnownFiles::none(), false).unwrap();
        let pack_path = folders.pack.join(BUILDINGS_FILE);
        let pack = fs::read(&pack_path).unwrap();
        fs::remove_file(&pack_path).unwrap();

        let mut loaded = load(&folders).unwrap();
        Arc::make_mut(&mut loaded.content.route).square_side = Some(1000);
        let files = RouteFiles::new(&loaded.content, &loaded.workspace).unwrap();
        save(&folders, &files, &mut loaded.known_files, false).unwrap();
        fs::write(&pack_path, pack).unwrap();

        let mut loaded = load(&folders).unwrap();
        assert!(loaded.warning.is_none());
        assert_eq!(loaded.content.scenery.buildings.len(), 1);
        let files = RouteFiles::new(&loaded.content, &loaded.workspace).unwrap();
        save(&folders, &files, &mut loaded.known_files, false).unwrap();
        assert!(!pack_path.exists());
        assert_eq!(load(&folders).unwrap().content.scenery.buildings.len(), 1);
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
