//! The images saved from photo mode, written away from the main thread: in the pictures of the player,
//! named after the date and the time.

use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};

use anyhow::{Context, anyhow};

use crate::Screenshot;

const FOLDER: &str = "Railer";

/// Where the image is, or why it could not be written.
pub type SaveResult = Result<PathBuf, String>;

pub struct PhotoWriter {
    result_sender: mpsc::Sender<SaveResult>,
    result_receiver: mpsc::Receiver<SaveResult>,
    threads: Vec<JoinHandle<()>>,
}

impl Default for PhotoWriter {
    fn default() -> Self {
        Self::new()
    }
}

impl PhotoWriter {
    pub fn new() -> Self {
        let (result_sender, result_receiver) = mpsc::channel();
        Self {
            result_sender,
            result_receiver,
            threads: Vec::new(),
        }
    }

    /// Returns at once. The result comes from `take_result`, and also goes to `reply_sender`.
    pub fn write(&mut self, image: Screenshot, reply_sender: Option<mpsc::Sender<SaveResult>>) {
        let result_sender = self.result_sender.clone();
        self.threads.retain(|thread| !thread.is_finished());
        self.threads.push(thread::spawn(move || {
            let result = write_in_pictures(&image).map_err(|error| format!("{error:#}"));
            match &result {
                Ok(path) => log::info!("saved {}", path.display()),
                Err(problem) => log::error!("image not saved: {problem}"),
            }
            // They only fail when nobody waits for the result any more.
            if let Some(reply_sender) = reply_sender {
                let _ = reply_sender.send(result.clone());
            }
            let _ = result_sender.send(result);
        }));
    }

    pub fn take_result(&self) -> Option<SaveResult> {
        self.result_receiver.try_recv().ok()
    }
}

impl Drop for PhotoWriter {
    /// The game may be closed just after an image was saved: it must not stay half written.
    fn drop(&mut self) {
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

fn write_in_pictures(image: &Screenshot) -> anyhow::Result<PathBuf> {
    let pictures = pictures_folder().context("this system gives no folder for pictures")?;
    write_new_file(&pictures.join(FOLDER), &date_and_time()?, image)
}

fn write_new_file(folder: &Path, date: &str, image: &Screenshot) -> anyhow::Result<PathBuf> {
    fs::create_dir_all(folder)
        .map_err(|error| describe(&error))
        .with_context(|| format!("cannot open the folder {}", folder.display()))?;
    let (path, file) = create_file(folder, date)
        .map_err(|error| describe(&error))
        .with_context(|| format!("cannot write in {}", folder.display()))?;
    if let Err(error) = fill_file(&file, image) {
        drop(file);
        // What was written is of no use.
        let _ = fs::remove_file(&path);
        return Err(error);
    }
    Ok(path)
}

/// Never an existing file: images of the same second are numbered.
fn create_file(folder: &Path, date: &str) -> io::Result<(PathBuf, File)> {
    let mut number = 1;
    loop {
        let name = match number {
            1 => format!("Railer {date}.png"),
            _ => format!("Railer {date} ({number}).png"),
        };
        let path = folder.join(name);
        match File::create_new(&path) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => number += 1,
            result => return Ok((path, result?)),
        }
    }
}

fn fill_file(file: &File, image: &Screenshot) -> anyhow::Result<()> {
    let mut output = BufWriter::new(file);
    image.write_png(&mut output).map_err(|error| match error {
        png::EncodingError::IoError(error) => describe(&error),
        error => anyhow!("cannot encode the image: {error}"),
    })?;
    output.flush().map_err(|error| describe(&error))?;
    file.sync_all().map_err(|error| describe(&error))
}

/// The usual ones in English, whatever the language of the system.
fn describe(error: &io::Error) -> anyhow::Error {
    match error.kind() {
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => anyhow!("the disk is full"),
        io::ErrorKind::PermissionDenied => anyhow!("writing there is not allowed"),
        io::ErrorKind::NotFound => anyhow!("this place does not exist"),
        _ => anyhow!("{error}"),
    }
}

/// The player can have moved it, for example to OneDrive.
#[cfg(windows)]
fn pictures_folder() -> Option<PathBuf> {
    use std::ffi::{OsString, c_void};
    use std::os::windows::ffi::OsStringExt;
    use std::ptr;

    /// `FOLDERID_Pictures`, {33E28130-4E1E-4676-835A-98395C3BC3BB}, as it is in memory.
    const PICTURES: [u32; 4] = [0x33E2_8130, 0x4676_4E1E, 0x3998_5A83, 0xBBC3_3B5C];
    /// `KF_FLAG_DONT_VERIFY`: a missing folder is created later.
    const EVEN_IF_MISSING: u32 = 0x4000;

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHGetKnownFolderPath(
            folder: *const [u32; 4],
            flags: u32,
            user: *mut c_void,
            path: *mut *mut u16,
        ) -> i32;
    }
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoTaskMemFree(memory: *mut c_void);
    }

    let mut text: *mut u16 = ptr::null_mut();
    // SAFETY: on success the text ends with a zero. It is freed once, which also accepts a null pointer.
    unsafe {
        let result = SHGetKnownFolderPath(&PICTURES, EVEN_IF_MISSING, ptr::null_mut(), &mut text);
        let folder = (result >= 0 && !text.is_null()).then(|| {
            let length = (0..).take_while(|index| *text.add(*index) != 0).count();
            OsString::from_wide(std::slice::from_raw_parts(text, length)).into()
        });
        CoTaskMemFree(text.cast());
        folder
    }
}

#[cfg(not(windows))]
fn pictures_folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join("Pictures"))
}

/// Local, such as `2026-07-15 08-32-47`.
#[cfg(windows)]
fn date_and_time() -> anyhow::Result<String> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        /// Year, month, day of the week, day, hour, minute, second, millisecond.
        fn GetLocalTime(time: *mut [u16; 8]);
    }

    let mut time = [0; 8];
    // SAFETY: the system fills a structure of eight 16-bit numbers, and keeps nothing.
    unsafe { GetLocalTime(&mut time) };
    let [year, month, _, day, hour, minute, second, _] = time;
    Ok(format!(
        "{year}-{month:02}-{day:02} {hour:02}-{minute:02}-{second:02}"
    ))
}

#[cfg(not(windows))]
fn date_and_time() -> anyhow::Result<String> {
    let output = std::process::Command::new("date")
        .arg("+%Y-%m-%d %H-%M-%S")
        .output()
        .context("cannot read the time")?;
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_never_replaces_another_and_a_failure_is_explained() {
        let root = std::env::temp_dir().join(format!("railer-photos-{}", std::process::id()));
        let folder = root.join("Pictures").join("Railer");
        let image = |brightness| Screenshot {
            width: 2,
            height: 1,
            rgba: vec![brightness; 8],
        };
        let date = "2026-07-15 08-32-47";
        let first = write_new_file(&folder, date, &image(10)).unwrap();
        let first_content = fs::read(&first).unwrap();
        let second = write_new_file(&folder, date, &image(200)).unwrap();
        let third = write_new_file(&folder, date, &image(90)).unwrap();
        assert_eq!(first, folder.join("Railer 2026-07-15 08-32-47.png"));
        assert_eq!(second, folder.join("Railer 2026-07-15 08-32-47 (2).png"));
        assert_eq!(third, folder.join("Railer 2026-07-15 08-32-47 (3).png"));
        assert_eq!(fs::read(&first).unwrap(), first_content);
        assert_ne!(fs::read(&second).unwrap(), first_content);

        // A file stands where the folder should be.
        let error = write_new_file(&first, date, &image(10)).unwrap_err();
        assert!(format!("{error:#}").contains("cannot open the folder"));
        assert_eq!(fs::read(&first).unwrap(), first_content);
        fs::remove_dir_all(root).unwrap();
    }
}
