// Players see no console. A development build keeps its own.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod control;

use std::fs::{self, File};
use std::path::{Path, PathBuf};

use anyhow::Context;
use app::{App, AppEvent};
use railer_play::settings::settings_path;
use winit::event_loop::EventLoop;

const DEFAULT_CONTROL_PORT: u16 = 4777;

fn main() -> anyhow::Result<()> {
    let log_path = start_log();
    let result = run();
    if let (Err(error), Some(log_path)) = (&result, &log_path) {
        log::error!("{error:#}");
        show_error(&format!(
            "Railer cannot go on.\n\n{error:#}\n\nDetails are in {}",
            log_path.display()
        ));
    }
    result
}

/// Without a console, the log goes to `railer.log`, beside the settings, whose path is returned.
fn start_log() -> Option<PathBuf> {
    let environment = env_logger::Env::default().default_filter_or("info,wgpu=warn");
    let mut builder = env_logger::Builder::from_env(environment);
    let log_path = settings_path()
        .filter(|_| !cfg!(debug_assertions))
        .map(|settings| settings.with_file_name("railer.log"));
    let file = log_path.as_ref().and_then(|path| {
        fs::create_dir_all(path.parent()?).ok()?;
        File::create(path).ok()
    });
    let Some(file) = file else {
        builder.init();
        return None;
    };
    builder
        .target(env_logger::Target::Pipe(Box::new(file)))
        .init();
    std::panic::set_hook(Box::new(|panic| log::error!("{panic}")));
    log_path
}

#[cfg(windows)]
fn show_error(message: &str) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(
            window: *const std::ffi::c_void,
            text: *const u16,
            title: *const u16,
            style: u32,
        ) -> i32;
    }

    const ERROR_ICON: u32 = 0x10;
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, title) = (wide(message), wide("Railer"));
    // SAFETY: both texts end with a zero and live until the box closes.
    unsafe {
        MessageBoxW(std::ptr::null(), text.as_ptr(), title.as_ptr(), ERROR_ICON);
    }
}

#[cfg(not(windows))]
fn show_error(message: &str) {
    eprintln!("{message}");
}

/// The content is read from the working directory. Started from elsewhere, the game goes to its own
/// folder.
fn find_content() -> anyhow::Result<()> {
    if !Path::new("content").is_dir() {
        let executable = std::env::current_exe()?;
        let folder = executable
            .parent()
            .context("the game has no folder of its own")?;
        std::env::set_current_dir(folder)?;
    }
    Ok(())
}

fn run() -> anyhow::Result<()> {
    find_content()?;
    railer_scenery::processor_cores::use_performance_cores();

    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let control_enabled =
        cfg!(debug_assertions) || arguments.iter().any(|argument| argument == "--control");
    let control_port = arguments
        .iter()
        .position(|argument| argument == "--control-port")
        .map(|index| {
            arguments
                .get(index + 1)
                .and_then(|port| port.parse().ok())
                .context("--control-port: expected a port number after it")
        })
        .transpose()?
        .unwrap_or(DEFAULT_CONTROL_PORT);

    let edited_route = arguments
        .iter()
        .position(|argument| argument == "--editor")
        .map(|index| {
            arguments
                .get(index + 1)
                .cloned()
                .context("--editor: expected the folder of a route after it")
        })
        .transpose()?;

    let event_loop = EventLoop::<AppEvent>::with_user_event().build()?;
    let mut app = App::new(
        event_loop.create_proxy(),
        control_enabled.then_some(control_port),
        edited_route,
    );
    event_loop.run_app(&mut app)?;
    app.into_result()
}
