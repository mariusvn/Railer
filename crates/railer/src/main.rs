mod actions;
mod app;
mod audio;
mod building_mesh;
mod cab;
mod cameras;
mod catalogue;
mod control;
mod driving;
mod editor;
mod fast_run;
mod free_camera;
mod game;
mod input;
mod interface;
mod level_crossings;
mod loading;
mod night;
mod photo;
mod photo_file;
mod platform_furniture;
mod platform_mesh;
mod processor_cores;
mod rain;
mod renderer;
mod safety_watch;
mod scene;
mod scenery_objects;
mod settings;
mod sign_painter;
mod signal_placement;
mod signal_scenery;
mod simulation;
mod sound_state;
mod streaming;
mod terrain;
mod track_mesh;
mod train_modules;
mod trip_request;
mod vegetation;
mod vehicle_animation;
mod weather;

use anyhow::Context;
use app::{App, AppEvent};
use winit::event_loop::EventLoop;

fn main() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,wgpu=warn"))
        .init();
    processor_cores::use_performance_cores();

    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let control_enabled =
        cfg!(debug_assertions) || arguments.iter().any(|argument| argument == "--control");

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
    let mut app = App::new(event_loop.create_proxy(), control_enabled, edited_route);
    event_loop.run_app(&mut app)?;
    app.into_result()
}
