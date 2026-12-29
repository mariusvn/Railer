//! Results that take long to compute, kept in `content-packs/routes/<route>/cache/`. They are never a
//! source: a file made from other sources, or by another version of the game, is computed again.
//!
//! Little-endian: `RLCH`, then the key on 8 bytes, then the content.

use std::fs;
use std::path::{Path, PathBuf};

const SIGNATURE: [u8; 4] = *b"RLCH";
const HEADER_SIZE: usize = 12;

pub struct RouteCache {
    directory: PathBuf,
}

impl RouteCache {
    pub fn new(route: &str) -> Self {
        Self {
            directory: Path::new("content-packs/routes").join(route).join("cache"),
        }
    }

    /// `key` is a hash of everything that the content depends on. Without the same one on disk,
    /// computes the content and writes it.
    pub fn read_or_compute(
        &self,
        name: &str,
        key: u64,
        compute: impl FnOnce() -> Vec<u8>,
    ) -> Vec<u8> {
        let path = self.directory.join(name);
        if let Ok(mut bytes) = fs::read(&path)
            && bytes.starts_with(&header(key))
        {
            return bytes.split_off(HEADER_SIZE);
        }
        let content = compute();
        let bytes = [header(key).as_slice(), &content].concat();
        if let Err(error) = replace_file(&path, &bytes) {
            log::warn!("cannot write {}: {error}", path.display());
        }
        content
    }
}

fn header(key: u64) -> [u8; HEADER_SIZE] {
    let mut header = [0; HEADER_SIZE];
    header[..4].copy_from_slice(&SIGNATURE);
    header[4..].copy_from_slice(&key.to_le_bytes());
    header
}

/// Goes through a temporary file, so that a crash never leaves half a file.
fn replace_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)?;
    }
    let temporary_path = path.with_added_extension("tmp");
    fs::write(&temporary_path, bytes)?;
    fs::rename(&temporary_path, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_used_until_a_source_changes() {
        let cache = RouteCache {
            directory: std::env::temp_dir().join(format!("railer_cache_::{}", std::process::id())),
        };
        let read = |key, content: &[u8]| cache.read_or_compute("tile", key, || content.to_vec());
        assert_eq!(read(1, b"first"), b"first");
        assert_eq!(read(1, b"never computed"), b"first");
        assert_eq!(read(2, b"second"), b"second");
        assert_eq!(read(2, b"never computed"), b"second");
        fs::remove_dir_all(&cache.directory).unwrap();
    }
}
