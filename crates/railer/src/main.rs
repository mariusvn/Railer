mod app;
mod control;

use anyhow::Context;
use app::{App, AppEvent};
use winit::event_loop::EventLoop;

fn main() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,wgpu=warn"))
        .init();
    railer_scenery::processor_cores::use_performance_cores();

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
