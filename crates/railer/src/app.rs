use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, anyhow};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::window::{Fullscreen, Window, WindowId};

use crate::control::{self, ControlRequest, ControlServer};
use railer_audio::{Audio, Volumes};
use railer_editor::Editor;
use railer_game::game::{GameState, Screen};
use railer_interface::{Interface, Launcher};
use railer_play::input::InputState;
use railer_play::settings::{FrameRateLimit, SoundSettings, UserSettings, WindowMode};
use railer_renderer::{CpuStep, Renderer, WindowSurface};
use railer_scenery::vegetation::PlantLibrary;

/// Without a displayed frame, nothing waits for the screen and the loop would use a whole core.
const SKIPPED_FRAME_PAUSE: Duration = Duration::from_millis(10);
/// Without any event for this long, the editor is drawn less often: the last image is complete.
const IDLE_DELAY: Duration = Duration::from_secs(1);
const IDLE_FRAME_INTERVAL: Duration = Duration::from_millis(100);

pub enum AppEvent {
    Control(ControlRequest),
    Prepared(Box<anyhow::Result<PreparedGame>>),
}

/// The slow part of the start. Prepared away from the thread of the window, which keeps answering.
pub struct PreparedGame {
    renderer: Renderer,
    launcher: Launcher,
    audio: Audio,
    /// When the game starts in it.
    editor: Option<Editor>,
}

pub struct RunningGame {
    window: Arc<Window>,
    window_mode: WindowMode,
    last_frame_start: Instant,
    /// From the window or from the control API.
    last_event: Instant,
    audio: Audio,
    /// Those given to the audio engine.
    sound_settings: SoundSettings,
    is_window_focused: bool,
    pub renderer: Renderer,
    pub interface: Interface,
    pub state: GameState,
}

pub struct App {
    event_proxy: EventLoopProxy<AppEvent>,
    control_port: Option<u16>,
    /// Folder of a route to edit instead of showing the launcher.
    edited_route: Option<String>,
    /// Open before the game is there.
    window: Option<Arc<Window>>,
    /// Closed before the game was there.
    is_closing: bool,
    start: Instant,
    game: Option<RunningGame>,
    control_server: Option<ControlServer>,
    result: anyhow::Result<()>,
}

impl App {
    pub fn new(
        event_proxy: EventLoopProxy<AppEvent>,
        control_port: Option<u16>,
        edited_route: Option<String>,
    ) -> Self {
        Self {
            event_proxy,
            control_port,
            edited_route,
            window: None,
            is_closing: false,
            start: Instant::now(),
            game: None,
            control_server: None,
            result: Ok(()),
        }
    }

    pub fn into_result(self) -> anyhow::Result<()> {
        self.result
    }

    fn start_game(&mut self, event_loop: &ActiveEventLoop, prepared: anyhow::Result<PreparedGame>) {
        if self.is_closing {
            return event_loop.exit();
        }
        let Some(window) = &self.window else { return };
        let game = prepared.and_then(|prepared| RunningGame::start(Arc::clone(window), prepared));
        match game {
            Ok(game) => {
                log::info!("ready in {:.2} s", self.start.elapsed().as_secs_f64());
                game.window.request_redraw();
                self.game = Some(game);
            }
            Err(error) => return self.fail(event_loop, error),
        }
        if let Some(port) = self.control_port {
            match ControlServer::start(port, self.event_proxy.clone()) {
                Ok(server) => self.control_server = Some(server),
                Err(error) => log::error!("control API disabled: {error:#}"),
            }
        }
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, error: anyhow::Error) {
        self.result = Err(error);
        event_loop.exit();
    }
}

impl PreparedGame {
    fn new(
        surface: WindowSurface,
        settings: &UserSettings,
        edited_route: Option<&str>,
    ) -> anyhow::Result<Self> {
        let start = Instant::now();
        let seconds = || start.elapsed().as_secs_f64();
        thread::scope(|scope| {
            let launcher = scope.spawn(|| {
                let launcher = Launcher::new();
                log::debug!("menu read after {:.2} s", seconds());
                launcher
            });
            let plants = scope.spawn(|| PlantLibrary::read(Path::new("content-packs/plants")));
            let audio = scope.spawn(|| {
                let audio = Audio::new(Path::new("content-packs"));
                log::debug!("sound started after {:.2} s", seconds());
                audio
            });
            let editor = edited_route.map(|route| {
                scope.spawn(move || {
                    let editor = Editor::open(route, None);
                    log::debug!("edited route read after {:.2} s", seconds());
                    editor
                })
            });
            let mut renderer = Renderer::new(surface, settings.quality, settings.upscaling)
                .context("cannot start the renderer")?;
            log::debug!("renderer started after {:.2} s", seconds());
            const STOPPED: &str = "a part of the start stopped, see the log";
            match plants.join().map_err(|_| anyhow!(STOPPED))? {
                Ok(library) => renderer.load_plants(&library),
                Err(error) => log::error!("no plants but the grass: {error:#}"),
            }
            let editor = editor
                .map(|editor| editor.join().map_err(|_| anyhow!(STOPPED))?)
                .transpose()?
                .map(|mut editor| {
                    editor.load_models(&mut renderer);
                    log::debug!("its models read after {:.2} s", seconds());
                    editor
                });
            Ok(Self {
                editor,
                renderer,
                launcher: launcher.join().map_err(|_| anyhow!(STOPPED))?,
                audio: audio.join().map_err(|_| anyhow!(STOPPED))?,
            })
        })
    }
}

impl RunningGame {
    fn open_window(event_loop: &ActiveEventLoop) -> anyhow::Result<Arc<Window>> {
        let window_attributes = Window::default_attributes()
            .with_title("Railer")
            .with_inner_size(LogicalSize::new(1280.0, 720.0))
            // The status bar and the launcher need this much.
            .with_min_inner_size(LogicalSize::new(1100.0, 600.0));
        Ok(Arc::new(event_loop.create_window(window_attributes)?))
    }

    fn start(window: Arc<Window>, prepared: PreparedGame) -> anyhow::Result<Self> {
        let PreparedGame {
            mut renderer,
            launcher,
            audio,
            editor,
        } = prepared;
        // It may have changed since the renderer started.
        let size = window.inner_size();
        if (size.width, size.height) != renderer.window_size() {
            renderer.resize(size.width, size.height);
        }
        let settings = UserSettings::load();
        let mut game = Self {
            window_mode: WindowMode::Windowed,
            last_frame_start: Instant::now(),
            last_event: Instant::now(),
            audio,
            sound_settings: settings.sound,
            is_window_focused: window.has_focus(),
            renderer,
            interface: Interface::new(&window, launcher),
            state: GameState::new(settings, InputState::new())?,
            window,
        };
        game.apply_sound_settings();
        if let Some(editor) = editor {
            game.state.show_editor(editor, &mut game.renderer);
        }
        Ok(game)
    }

    fn draw_frame(&mut self) -> anyhow::Result<()> {
        let now = Instant::now();
        let frame_time = now - self.last_frame_start;
        self.last_frame_start = now;
        self.renderer.cpu_timings.begin_frame();

        self.apply_window_mode();
        self.state.update(frame_time, &mut self.renderer);
        self.audio.update(&self.state.sound, frame_time);
        if self.sound_settings != self.state.settings.sound {
            self.sound_settings = self.state.settings.sound;
            self.apply_sound_settings();
        }
        self.renderer.cpu_timings.record(CpuStep::Sound);
        let settings = &self.state.settings;
        self.renderer
            .set_quality(settings.quality, settings.upscaling);
        self.renderer.reload_changed_files();
        let (interface_frame, commands) =
            self.interface
                .run_for_window(&self.window, &self.state, &mut self.renderer);
        for command in commands {
            if let Err(error) = self.state.execute(command, &mut self.renderer) {
                log::warn!("{error:#}");
            }
        }
        self.state.prepare_image(&mut self.renderer);
        if self
            .renderer
            .render_to_window(&self.state.scene, interface_frame)?
        {
            self.renderer.cpu_timings.finish_frame();
        } else {
            thread::sleep(SKIPPED_FRAME_PAUSE);
        }
        if let FrameRateLimit::FramesPerSecond(frame_rate) = self.state.settings.frame_rate_limit {
            let shortest_frame = Duration::from_secs(1) / frame_rate.max(1);
            thread::sleep(shortest_frame.saturating_sub(now.elapsed()));
        }
        Ok(())
    }

    /// After an event, draws at the full rate again.
    fn wake_up(&mut self) {
        self.last_event = Instant::now();
        self.window.request_redraw();
    }

    fn is_idle(&self) -> bool {
        self.state.screen == Screen::Editor
            && self.last_event.elapsed() > IDLE_DELAY
            && self.state.editor.as_ref().is_some_and(Editor::is_still)
    }

    fn apply_sound_settings(&mut self) {
        let settings = self.sound_settings;
        let volume = |percentage: u8| f64::from(percentage) / 100.0;
        self.audio.set_volumes(Volumes {
            master: volume(settings.master_volume),
            own_train: volume(settings.own_train_volume),
            cab_equipment: volume(settings.cab_equipment_volume),
            surroundings: volume(settings.surroundings_volume),
        });
        let is_active = self.is_window_focused || !settings.is_muted_in_background;
        self.audio.set_window_active(is_active);
    }

    fn apply_window_mode(&mut self) {
        let window_mode = self.state.settings.window_mode;
        if window_mode != self.window_mode {
            self.window_mode = window_mode;
            self.window.set_fullscreen(match window_mode {
                WindowMode::BorderlessFullScreen => Some(Fullscreen::Borderless(None)),
                WindowMode::Windowed => None,
            });
        }
    }
}

impl ApplicationHandler<AppEvent> for App {
    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. })
            && let Some(game) = &self.game
        {
            game.window.request_redraw();
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let window = match RunningGame::open_window(event_loop) {
            Ok(window) => window,
            Err(error) => return self.fail(event_loop, error),
        };
        self.window = Some(Arc::clone(&window));
        let surface = match WindowSurface::new(window).context("cannot start the renderer") {
            Ok(surface) => surface,
            Err(error) => return self.fail(event_loop, error),
        };
        let event_proxy = self.event_proxy.clone();
        let edited_route = self.edited_route.take();
        thread::spawn(move || {
            let prepared =
                PreparedGame::new(surface, &UserSettings::load(), edited_route.as_deref());
            // Fails when the window was closed meanwhile.
            let _ = event_proxy.send_event(AppEvent::Prepared(Box::new(prepared)));
        });
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: AppEvent) {
        match event {
            AppEvent::Prepared(prepared) => self.start_game(event_loop, *prepared),
            AppEvent::Control(request) => {
                if let Some(game) = &mut self.game {
                    control::execute(request, game);
                    game.wake_up();
                }
            }
        }
        let is_over = |game: &RunningGame| game.state.quit_requested;
        if self.game.as_ref().is_some_and(is_over) {
            event_loop.exit();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(game) = &mut self.game else {
            // The graphics card is still being used: it ends when that is over.
            if let (WindowEvent::CloseRequested, Some(window)) = (event, &self.window) {
                window.set_visible(false);
                self.is_closing = true;
            }
            return;
        };
        if !matches!(event, WindowEvent::RedrawRequested) {
            game.wake_up();
        }
        let is_for_interface =
            game.interface
                .handle_window_event(&game.window, &event, game.state.screen);
        game.state
            .input
            .handle_window_event(&event, is_for_interface);
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => game.renderer.resize(size.width, size.height),
            WindowEvent::Focused(is_focused) => {
                game.is_window_focused = is_focused;
                game.apply_sound_settings();
            }
            WindowEvent::RedrawRequested => {
                if let Err(error) = game.draw_frame() {
                    return self.fail(event_loop, error);
                }
                if game.is_idle() {
                    let next_frame = Instant::now() + IDLE_FRAME_INTERVAL;
                    event_loop.set_control_flow(ControlFlow::WaitUntil(next_frame));
                } else {
                    event_loop.set_control_flow(ControlFlow::Wait);
                    game.window.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        if let Some(game) = &mut self.game {
            game.state.input.handle_device_event(&event);
        }
    }
}
