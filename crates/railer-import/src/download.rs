//! Downloads with a cache on disk, kept outside git. Cached data is used without any network access.

use std::collections::HashSet;
use std::fs;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, anyhow, bail, ensure};
use sha2::{Digest, Sha256};
use ureq::Agent;
use url::Url;

use crate::source::{Location, Source, check_address};

const USER_AGENT: &str = "Railer";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
/// Overpass computes the whole answer before sending it.
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(180);
const BODY_TIMEOUT: Duration = Duration::from_secs(600);
/// The 2018 list of curves takes 123 MB.
const LARGEST_RESPONSE: usize = 256 << 20;
const REDIRECTS: usize = 5;
const ATTEMPTS: u32 = 4;
const FIRST_WAIT: Duration = Duration::from_secs(2);
const LONGEST_WAIT: Duration = Duration::from_secs(60);
const CANCELLATION_CHECK: Duration = Duration::from_millis(100);
const EXCERPT_CHARACTERS: usize = 300;

pub struct Downloader {
    agent: Agent,
    cache_folder: PathBuf,
    source_folder: PathBuf,
    offline: bool,
    cancelled: Arc<AtomicBool>,
}

enum Failure {
    /// Worth trying again, after the delay asked by the server if any.
    Temporary(anyhow::Error, Option<Duration>),
    Final(anyhow::Error),
}

impl Downloader {
    /// `source_folder` is the folder of the source file, from which its local paths start.
    /// Setting `cancelled` makes the current import fail, within the network timeouts at worst.
    pub fn new(
        cache_folder: PathBuf,
        source_folder: PathBuf,
        offline: bool,
        cancelled: Arc<AtomicBool>,
    ) -> Self {
        let agent = Agent::config_builder()
            .user_agent(USER_AGENT)
            .http_status_as_error(false)
            .max_redirects(0)
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_recv_response(Some(RESPONSE_TIMEOUT))
            .timeout_recv_body(Some(BODY_TIMEOUT))
            .build()
            .new_agent();
        Self {
            agent,
            cache_folder,
            source_folder,
            offline,
            cancelled,
        }
    }

    /// Reads the answer to one request of a source. Only an answer that `decode` accepts is cached.
    pub(crate) fn fetch<T>(
        &self,
        source: &Source,
        values: &[(&str, String)],
        decode: impl Fn(&[u8]) -> anyhow::Result<T>,
    ) -> anyhow::Result<T> {
        self.ensure_not_cancelled()?;
        let address = match source.request(values)? {
            Location::Network(address) => address,
            Location::File(path) => {
                let path = self.source_folder.join(path);
                return read_limited(&path)
                    .and_then(|bytes| decode(&bytes))
                    .with_context(|| format!("invalid file {}", path.display()));
            }
        };

        let key = cache_key(address.as_str());
        let data_path = self.cache_folder.join(format!("{key}.data"));
        if let Ok(bytes) = fs::read(&data_path) {
            match decode(&bytes) {
                Ok(content) => return Ok(content),
                Err(error) if self.offline => {
                    return Err(error.context(format!("invalid file {}", data_path.display())));
                }
                // Damaged: downloaded again below.
                Err(_) => {}
            }
        }
        ensure!(
            !self.offline,
            "not in the cache, and downloads are off: {address}"
        );

        let bytes = self.download(&address)?;
        let content = decode(&bytes)
            .with_context(|| format!("unexpected answer from {address}: {}", excerpt(&bytes)))?;
        self.store(source, &address, &key, &bytes)
            .with_context(|| {
                format!("cannot write to the cache {}", self.cache_folder.display())
            })?;
        Ok(content)
    }

    fn store(&self, source: &Source, address: &Url, key: &str, bytes: &[u8]) -> anyhow::Result<()> {
        fs::create_dir_all(&self.cache_folder)?;
        let description = serde_json::json!({
            "source": source.name,
            "address": address.as_str(),
            "licence": source.licence,
            "attribution": source.attribution,
            "downloaded_at_unix_seconds": SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
        });
        // The description comes first, so that data never exists without its licence.
        self.replace_file(
            &format!("{key}.json"),
            &serde_json::to_vec_pretty(&description)?,
        )?;
        self.replace_file(&format!("{key}.data"), bytes)
    }

    fn replace_file(&self, name: &str, bytes: &[u8]) -> anyhow::Result<()> {
        let temporary_path = self
            .cache_folder
            .join(format!("{name}.{}.part", std::process::id()));
        fs::write(&temporary_path, bytes)?;
        fs::rename(&temporary_path, self.cache_folder.join(name))?;
        Ok(())
    }

    fn download(&self, address: &Url) -> anyhow::Result<Vec<u8>> {
        let mut wait = FIRST_WAIT;
        let mut attempt = 1;
        loop {
            match self.request(address) {
                Ok(bytes) => return Ok(bytes),
                Err(Failure::Temporary(_, asked_wait)) if attempt < ATTEMPTS => {
                    self.sleep(asked_wait.unwrap_or(wait).min(LONGEST_WAIT))?;
                    wait *= 2;
                    attempt += 1;
                }
                Err(Failure::Temporary(error, _) | Failure::Final(error)) => {
                    return Err(error.context(format!("cannot download {address}")));
                }
            }
        }
    }

    fn request(&self, address: &Url) -> Result<Vec<u8>, Failure> {
        let mut address = address.clone();
        for _ in 0..=REDIRECTS {
            self.ensure_not_cancelled().map_err(Failure::Final)?;
            let mut response = self.agent.get(address.as_str()).call().map_err(|error| {
                let temporary = matches!(error, ureq::Error::Io(_) | ureq::Error::Timeout(_));
                let error = anyhow!("{error}");
                if temporary {
                    Failure::Temporary(error, None)
                } else {
                    Failure::Final(error)
                }
            })?;
            let status = response.status().as_u16();
            let header = |name: &str| {
                response
                    .headers()
                    .get(name)
                    .and_then(|value| value.to_str().ok())
                    .map(str::to_owned)
            };
            let location = header("location");
            let asked_wait = header("retry-after")
                .and_then(|seconds| seconds.parse().ok())
                .map(Duration::from_secs);

            match status {
                200 => return self.read_body(response.body_mut().as_reader()),
                301 | 302 | 303 | 307 | 308 => {
                    address = redirect(&address, location.as_deref()).map_err(Failure::Final)?;
                }
                _ => {
                    let bytes = self.read_body(response.body_mut().as_reader())?;
                    let error = anyhow!("the server answered {status}: {}", excerpt(&bytes));
                    return Err(match status {
                        429 | 500 | 502 | 503 | 504 => Failure::Temporary(error, asked_wait),
                        _ => Failure::Final(error),
                    });
                }
            }
        }
        Err(Failure::Final(anyhow!("more than {REDIRECTS} redirects")))
    }

    fn read_body(&self, mut reader: impl Read) -> Result<Vec<u8>, Failure> {
        let mut bytes = Vec::new();
        let mut chunk = vec![0; 64 << 10];
        loop {
            self.ensure_not_cancelled().map_err(Failure::Final)?;
            let length = match reader.read(&mut chunk) {
                Ok(0) => return Ok(bytes),
                Ok(length) => length,
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                Err(error) => {
                    return Err(Failure::Temporary(
                        anyhow!("the answer was cut: {error}"),
                        None,
                    ));
                }
            };
            if bytes.len() + length > LARGEST_RESPONSE {
                return Err(Failure::Final(too_large()));
            }
            bytes.extend_from_slice(&chunk[..length]);
        }
    }

    fn sleep(&self, duration: Duration) -> anyhow::Result<()> {
        let end = Instant::now() + duration;
        while Instant::now() < end {
            self.ensure_not_cancelled()?;
            thread::sleep(CANCELLATION_CHECK);
        }
        Ok(())
    }

    fn ensure_not_cancelled(&self) -> anyhow::Result<()> {
        ensure!(!self.cancelled.load(Ordering::Relaxed), "cancelled");
        Ok(())
    }
}

fn cache_key(address: &str) -> String {
    Sha256::digest(address)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Names of the files in the cache. Listing the folder once is much faster than looking at each of its
/// thousands of files, which may be on a hard disk.
pub struct DownloadedFiles(HashSet<String>);

impl DownloadedFiles {
    /// Empty when the folder cannot be read.
    pub fn list(cache_folder: &Path) -> Self {
        let entries = fs::read_dir(cache_folder).into_iter().flatten();
        let names = entries.filter_map(|entry| entry.ok()?.file_name().into_string().ok());
        Self(names.collect())
    }

    /// Whether the answer to this request is in the cache.
    pub fn contains(&self, address: &str) -> bool {
        // Requests are made with the address as `Url` writes it.
        Url::parse(address).is_ok_and(|url| {
            self.0
                .contains(&format!("{}.data", cache_key(url.as_str())))
        })
    }
}

/// The user has only been shown the server of the source, so a redirect stays on it.
fn redirect(address: &Url, location: Option<&str>) -> anyhow::Result<Url> {
    let location = location.context("redirect without an address")?;
    let target = address
        .join(location)
        .with_context(|| format!("redirect to an invalid address `{location}`"))?;
    check_address(&target)?;
    if target.origin() != address.origin() {
        bail!("redirect to another server or scheme refused: {target}");
    }
    Ok(target)
}

fn read_limited(path: &Path) -> anyhow::Result<Vec<u8>> {
    let length = fs::metadata(path)?.len();
    ensure!(length <= LARGEST_RESPONSE as u64, too_large());
    Ok(fs::read(path)?)
}

fn too_large() -> anyhow::Error {
    anyhow!("larger than the limit of {} MB", LARGEST_RESPONSE >> 20)
}

fn excerpt(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(&bytes[..bytes.len().min(4 * EXCERPT_CHARACTERS)]);
    if text.starts_with(char::REPLACEMENT_CHARACTER) || text.contains('\0') {
        return "binary data".to_owned();
    }
    text.chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .take(EXCERPT_CHARACTERS)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downloaded_files_are_found_by_address() {
        let folder = std::env::temp_dir().join(format!("railer-cache-test-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let key = cache_key("https://example.org/a%20b");
        fs::write(folder.join(format!("{key}.data")), "").unwrap();
        let files = DownloadedFiles::list(&folder);
        fs::remove_dir_all(&folder).unwrap();
        assert!(files.contains("https://example.org/a b"));
        assert!(!files.contains("https://example.org/a"));
        assert!(!DownloadedFiles::list(&folder).contains("https://example.org/a b"));
    }

    #[test]
    fn redirects_stay_on_the_same_server() {
        let address = Url::parse("https://data.example.org/a?b=c").unwrap();
        assert_eq!(
            redirect(&address, Some("/d")).unwrap().as_str(),
            "https://data.example.org/d"
        );
        for refused in [
            "http://data.example.org/a",
            "https://other.example.org/a",
            "file:///etc/passwd",
        ] {
            assert!(redirect(&address, Some(refused)).is_err(), "{refused}");
        }
    }
}
