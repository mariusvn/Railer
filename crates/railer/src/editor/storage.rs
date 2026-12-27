//! Safe saving. The files of a route are written together in a side folder, which is renamed once
//! complete: from then on the save is finished, even if the game stops before the files are in
//! place. The next opening puts them there.

use std::collections::HashMap;
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use anyhow::{Context, ensure};
use railer_sim::format::parse;
use railer_sim::format::scenery::SceneryFile;
use ron::extensions::Extensions;
use ron::ser::PrettyConfig;
use serde::Serialize;

use super::document::RouteContent;
use super::workspace::Workspace;

const ROUTE_FILE: &str = "route.ron";
const TRACK_FILE: &str = "track.ron";
const SCENERY_FILE: &str = "scenery.ron";
const WORKSPACE_FILE: &str = "editor.ron";
const FILE_NAMES: [&str; 4] = [ROUTE_FILE, TRACK_FILE, SCENERY_FILE, WORKSPACE_FILE];

const INCOMPLETE_SAVE: &str = ".saving";
const COMPLETE_SAVE: &str = ".saved";
/// Below it, lists and structures stay on one line.
const INDENTED_DEPTH: usize = 4;

/// Where everything is, for one route.
#[derive(Clone, Debug)]
pub struct RouteFolders {
    /// The files of the route, in git.
    pub route: PathBuf,
    /// The files of the previous save.
    pub backup: PathBuf,
    /// Work that was not saved.
    pub autosave: PathBuf,
}

/// The texts of the files of a route, in the order of `FILE_NAMES`.
pub struct RouteTexts([String; 4]);

/// Fingerprints of the files as the editor last read or wrote them.
pub struct KnownFiles(HashMap<&'static str, Vec<u64>>);

pub struct LoadedFiles {
    pub content: RouteContent,
    pub workspace: Workspace,
    pub known_files: KnownFiles,
}

impl RouteFolders {
    pub fn new(folder: &str) -> Self {
        let editor = Path::new("content-packs/editor");
        Self {
            route: Path::new("content/routes").join(folder),
            backup: editor.join("backup").join(folder),
            autosave: editor.join("autosave").join(folder),
        }
    }
}

impl RouteTexts {
    pub fn new(content: &RouteContent, workspace: &Workspace) -> anyhow::Result<Self> {
        Ok(Self([
            to_ron(&*content.route)?,
            to_ron(&*content.track)?,
            to_ron(&*content.scenery)?,
            to_ron(workspace)?,
        ]))
    }

    fn files(&self) -> impl Iterator<Item = (&'static str, &str)> {
        FILE_NAMES
            .into_iter()
            .zip(self.0.iter().map(String::as_str))
    }
}

/// With the same options as the reader in `railer_sim::format`.
fn to_ron<T: Serialize>(value: &T) -> anyhow::Result<String> {
    let options = ron::Options::default()
        .with_default_extension(Extensions::IMPLICIT_SOME | Extensions::UNWRAP_VARIANT_NEWTYPES);
    let layout = PrettyConfig::new()
        .depth_limit(INDENTED_DEPTH)
        .new_line("\n");
    let mut text = options.to_string_pretty(value, layout)?;
    text.push('\n');
    Ok(text)
}

/// Scenery and editor state are missing from a route written by hand.
pub fn load(folders: &RouteFolders) -> anyhow::Result<LoadedFiles> {
    finish_interrupted_save(&folders.route)?;
    let texts = read_texts(&folders.route)?;
    let known_files = KnownFiles(
        FILE_NAMES
            .into_iter()
            .zip(&texts)
            .map(|(name, text)| (name, vec![fingerprint(text.as_deref())]))
            .collect(),
    );
    let (content, workspace) = parse_texts(&folders.route, &texts)?;
    Ok(LoadedFiles {
        content,
        workspace,
        known_files,
    })
}

fn parse_texts(
    folder: &Path,
    [route, track, scenery, workspace]: &[Option<String>; 4],
) -> anyhow::Result<(RouteContent, Workspace)> {
    let invalid = |name: &str| format!("invalid file {}", folder.join(name).display());
    let required = |text: &Option<String>| text.clone().context("this file is missing");
    let content = RouteContent {
        route: Arc::new(
            required(route)
                .and_then(|text| parse(&text))
                .with_context(|| invalid(ROUTE_FILE))?,
        ),
        track: Arc::new(
            required(track)
                .and_then(|text| parse(&text))
                .with_context(|| invalid(TRACK_FILE))?,
        ),
        scenery: Arc::new(match scenery {
            Some(text) => parse(text).with_context(|| invalid(SCENERY_FILE))?,
            None => SceneryFile::empty(),
        }),
    };
    content
        .scenery
        .validate_on(&content.track)
        .with_context(|| invalid(SCENERY_FILE))?;
    let workspace = match workspace {
        Some(text) => parse(text).with_context(|| invalid(WORKSPACE_FILE))?,
        None => Workspace::default(),
    };
    Ok((content, workspace))
}

/// Refuses to erase the work of another program, unless `overwrite` is set.
pub fn save(
    folders: &RouteFolders,
    texts: &RouteTexts,
    known_files: &mut KnownFiles,
    overwrite: bool,
) -> anyhow::Result<()> {
    finish_interrupted_save(&folders.route)?;
    if !overwrite {
        let changed_files = changed_files(folders, known_files)?;
        ensure!(
            changed_files.is_empty(),
            "{} changed on disk since the route was opened: save with overwrite to replace the changes, or open the route again to lose yours",
            changed_files.join(", ")
        );
    }
    // Both versions are ours while the save is not finished.
    for (name, text) in texts.files() {
        known_files
            .0
            .entry(name)
            .or_default()
            .push(fingerprint(Some(text)));
    }
    replace_files(folders, texts, &mut || Ok(()))?;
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
    let texts = read_texts(&folders.route)?;
    Ok(FILE_NAMES
        .into_iter()
        .zip(&texts)
        .filter(|(name, text)| {
            let known = known_files.0.get(name);
            !known.is_some_and(|known| known.contains(&fingerprint(text.as_deref())))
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
    texts: &RouteTexts,
    before_step: &mut dyn FnMut() -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let incomplete_save = folders.route.join(INCOMPLETE_SAVE);
    before_step()?;
    write_folder(&incomplete_save, texts, before_step)?;

    before_step()?;
    back_up(folders)?;

    before_step()?;
    let complete_save = folders.route.join(COMPLETE_SAVE);
    fs::rename(&incomplete_save, &complete_save).with_context(|| cannot_write(&complete_save))?;
    put_in_place(&folders.route, before_step)
}

fn write_folder(
    folder: &Path,
    texts: &RouteTexts,
    before_step: &mut dyn FnMut() -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    remove_folder(folder)?;
    fs::create_dir_all(folder).with_context(|| cannot_write(folder))?;
    for (name, text) in texts.files() {
        before_step()?;
        let path = folder.join(name);
        let write = || {
            let mut file = File::create(&path)?;
            file.write_all(text.as_bytes())?;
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
        let path = folders.route.join(name);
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
pub fn finish_interrupted_save(route: &Path) -> anyhow::Result<()> {
    remove_folder(&route.join(INCOMPLETE_SAVE))?;
    if route.join(COMPLETE_SAVE).exists() {
        put_in_place(route, &mut || Ok(()))?;
    }
    Ok(())
}

/// Can be started again after an interruption: files already moved are no longer in the folder.
fn put_in_place(
    route: &Path,
    before_step: &mut dyn FnMut() -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let complete_save = route.join(COMPLETE_SAVE);
    for name in FILE_NAMES {
        let written_path = complete_save.join(name);
        if written_path.exists() {
            before_step()?;
            let path = route.join(name);
            fs::rename(&written_path, &path).with_context(|| cannot_write(&path))?;
        }
    }
    before_step()?;
    remove_folder(&complete_save)
}

/// Unsaved work, kept apart from the route.
pub fn write_autosave(folders: &RouteFolders, texts: &RouteTexts) -> anyhow::Result<()> {
    let new_autosave = folders.autosave.with_extension("new");
    write_folder(&new_autosave, texts, &mut || Ok(()))?;
    remove_folder(&folders.autosave)?;
    fs::rename(&new_autosave, &folders.autosave).with_context(|| cannot_write(&folders.autosave))
}

/// When the last autosave was written, if there is one.
pub fn autosave_time(folders: &RouteFolders) -> Option<SystemTime> {
    fs::metadata(folders.autosave.join(ROUTE_FILE))
        .and_then(|metadata| metadata.modified())
        .ok()
}

pub fn load_autosave(folders: &RouteFolders) -> anyhow::Result<(RouteContent, Workspace)> {
    parse_texts(&folders.autosave, &read_texts(&folders.autosave)?)
}

pub fn remove_autosave(folders: &RouteFolders) -> anyhow::Result<()> {
    remove_folder(&folders.autosave)
}

fn read_texts(folder: &Path) -> anyhow::Result<[Option<String>; 4]> {
    let mut texts = [const { None }; 4];
    for (text, name) in texts.iter_mut().zip(FILE_NAMES) {
        let path = folder.join(name);
        *text = match fs::read_to_string(&path) {
            Ok(content) => Some(content),
            Err(error) if error.kind() == ErrorKind::NotFound => None,
            Err(error) => {
                return Err(error).with_context(|| format!("cannot read {}", path.display()));
            }
        };
    }
    Ok(texts)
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
fn fingerprint(text: Option<&str>) -> u64 {
    text.map_or(0, |text| {
        let mut hasher = DefaultHasher::new();
        text.hash(&mut hasher);
        hasher.finish()
    })
}

#[cfg(test)]
mod tests {
    use anyhow::bail;

    use super::*;
    use crate::editor::test_support::{TemporaryFolders, sample_content};

    #[test]
    fn an_interrupted_save_leaves_one_whole_version() {
        let folders = TemporaryFolders::new("interrupted_save");
        let old = sample_content("Old");
        let new = sample_content("New");
        let old_texts = RouteTexts::new(&old, &Workspace::default()).unwrap();
        let new_texts = RouteTexts::new(&new, &Workspace::default()).unwrap();
        let mut is_finished = false;
        let mut found_versions = Vec::new();
        for crash_step in 0.. {
            replace_files(&folders, &old_texts, &mut || Ok(())).unwrap();
            let mut step = 0;
            let result = replace_files(&folders, &new_texts, &mut || {
                step += 1;
                if step > crash_step {
                    bail!("crash");
                }
                Ok(())
            });
            let loaded = load(&folders).unwrap();
            let loaded_texts = RouteTexts::new(&loaded.content, &loaded.workspace).unwrap();
            let is_new = loaded_texts.0 == new_texts.0;
            assert!(is_new || loaded_texts.0 == old_texts.0, "step {crash_step}");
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
            fs::read_to_string(folders.backup.join(ROUTE_FILE)).unwrap(),
            old_texts.0[0]
        );
    }

    #[test]
    fn changes_of_another_program_are_not_erased() {
        let folders = TemporaryFolders::new("changed_on_disk");
        let texts = RouteTexts::new(&sample_content("Mine"), &Workspace::default()).unwrap();
        let mut known_files = KnownFiles::none();
        save(&folders, &texts, &mut known_files, false).unwrap();
        save(&folders, &texts, &mut known_files, false).unwrap();

        let route_path = folders.route.join(ROUTE_FILE);
        let theirs = fs::read_to_string(&route_path)
            .unwrap()
            .replace("Mine", "Theirs");
        fs::write(&route_path, &theirs).unwrap();
        let error = save(&folders, &texts, &mut known_files, false).unwrap_err();
        assert!(error.to_string().contains(ROUTE_FILE), "{error}");
        assert_eq!(fs::read_to_string(&route_path).unwrap(), theirs);
        save(&folders, &texts, &mut known_files, true).unwrap();
        assert!(changed_files(&folders, &known_files).unwrap().is_empty());
    }
}
