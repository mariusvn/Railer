mod app;
mod control;
mod free_camera;
mod input;
mod renderer;
mod scene;

use app::{App, AppEvent};
use winit::event_loop::EventLoop;

fn main() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,wgpu=warn"))
        .init();

    let control_enabled =
        cfg!(debug_assertions) || std::env::args().any(|argument| argument == "--control");

    let event_loop = EventLoop::<AppEvent>::with_user_event().build()?;
    let mut app = App::new(event_loop.create_proxy(), control_enabled);
    event_loop.run_app(&mut app)?;
    app.into_result()
}
