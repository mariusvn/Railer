use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

/// A file reloaded when its modification time changes.
#[derive(Clone)]
pub struct WatchedFile {
    path: PathBuf,
    last_modified: Option<SystemTime>,
}

impl WatchedFile {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            last_modified: None,
        }
    }

    /// The first call always returns the text. A file that cannot be read is tried again on the
    /// next call: some editors delete or lock it while saving.
    pub fn read_if_changed(&mut self) -> Option<String> {
        let modified = fs::metadata(&self.path).ok()?.modified().ok()?;
        if self.last_modified == Some(modified) {
            return None;
        }
        let text = fs::read_to_string(&self.path).ok()?;
        self.last_modified = Some(modified);
        Some(text)
    }
}
