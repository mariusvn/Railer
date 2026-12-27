use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use anyhow::Context;
use glam::DVec3;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

use crate::control::{self, ControlRequest, ControlServer};
use crate::free_camera::FreeCamera;
use crate::input::InputState;
use crate::interface::Interface;
use crate::renderer::Renderer;
use crate::scene::{Camera, Scene};
use crate::simulation::{self, Simulation, TrainRequest};
use crate::track_mesh::build_track_meshes;

const CONTROL_PORT: u16 = 4777;
const ROUTE: &str = "test_route";
/// A long pause (window dragged, computer asleep) must not throw the camera far away.
const MAXIMUM_FRAME_TIME: Duration = Duration::from_millis(100);
/// Without a displayed frame, nothing waits for the screen and the loop would use a whole core.
const SKIPPED_FRAME_PAUSE: Duration = Duration::from_millis(10);

pub enum AppEvent {
    Control(ControlRequest),
}

/// Everything the control API and the interface can read or change.
pub struct GameState {
    pub scene: Scene,
    pub simulation: Simulation,
    pub interface: Interface,
    pub frame_time: Duration,
    pub quit_requested: bool,
}

struct RunningGame {
    window: Arc<Window>,
    renderer: Renderer,
    state: GameState,
    input: InputState,
    free_camera: FreeCamera,
    last_frame_start: Instant,
}

pub struct App {
    event_proxy: EventLoopProxy<AppEvent>,
    control_enabled: bool,
    game: Option<RunningGame>,
    control_server: Option<ControlServer>,
    result: anyhow::Result<()>,
}

impl App {
    pub fn new(event_proxy: EventLoopProxy<AppEvent>, control_enabled: bool) -> Self {
        Self {
            event_proxy,
            control_enabled,
            game: None,
            control_server: None,
            result: Ok(()),
        }
    }

    pub fn into_result(self) -> anyhow::Result<()> {
        self.result
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, error: anyhow::Error) {
        self.result = Err(error);
        event_loop.exit();
    }
}

impl RunningGame {
    fn start(event_loop: &ActiveEventLoop) -> anyhow::Result<Self> {
        let window_attributes = Window::default_attributes()
            .with_title("Railer")
            .with_inner_size(LogicalSize::new(1280.0, 720.0));
        let window = Arc::new(event_loop.create_window(window_attributes)?);
        let mut renderer = Renderer::new(window.clone()).context("cannot start the renderer")?;

        let mut camera = Camera {
            position: DVec3::new(14.0, 4.0, -120.0),
            yaw: 0.0,
            pitch: 0.0,
            vertical_field_of_view: 60_f32.to_radians(),
        };
        camera.look_at(DVec3::new(0.0, 1.5, -150.0));
        let scene = Scene {
            camera,
            direction_to_sun: crate::renderer::direction_to_sun(
                43.4,
                3.7,
                &crate::renderer::UniversalTime {
                    year: 2026,
                    month: 6,
                    day: 21,
                    hours: 9.0,
                },
            ),
            instances: Vec::new(),
        };

        let (track_file, track) = simulation::load_track(&Path::new("content/routes").join(ROUTE))?;
        for mesh in build_track_meshes(&track_file, &track) {
            renderer.add_static_mesh(mesh);
        }
        let mut simulation = Simulation::new(track);
        simulation.place_train(
            &TrainRequest {
                vehicles: vec!["articulated_test".to_owned(), "eaos_wagon".to_owned()],
                segments: vec![1, 3, 4, 5],
                front_distance: 160.0,
                speed_kilometres_per_hour: 0.0,
            },
            &mut renderer,
        )?;

        let interface = Interface::new(&window);
        Ok(Self {
            window,
            renderer,
            state: GameState {
                scene,
                simulation,
                interface,
                frame_time: Duration::ZERO,
                quit_requested: false,
            },
            input: InputState::default(),
            free_camera: FreeCamera::default(),
            last_frame_start: Instant::now(),
        })
    }

    fn draw_frame(&mut self) -> anyhow::Result<()> {
        let now = Instant::now();
        self.state.frame_time = now - self.last_frame_start;
        self.last_frame_start = now;

        self.free_camera.update(
            &mut self.state.scene.camera,
            &self.input,
            self.state.frame_time.min(MAXIMUM_FRAME_TIME),
        );
        self.input.end_frame();
        self.state.simulation.advance(self.state.frame_time);
        self.state.scene.instances = self.state.simulation.model_instances();
        self.renderer.reload_changed_files();
        let interface_frame = self.state.interface.run_for_window(
            &self.window,
            self.state.frame_time,
            &mut self.renderer,
        );
        if !self
            .renderer
            .render_to_window(&self.state.scene, interface_frame)?
        {
            thread::sleep(SKIPPED_FRAME_PAUSE);
        }
        Ok(())
    }
}

impl ApplicationHandler<AppEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.game.is_some() {
            return;
        }
        match RunningGame::start(event_loop) {
            Ok(game) => {
                game.window.request_redraw();
                self.game = Some(game);
            }
            Err(error) => return self.fail(event_loop, error),
        }
        if self.control_enabled {
            match ControlServer::start(CONTROL_PORT, self.event_proxy.clone()) {
                Ok(server) => self.control_server = Some(server),
                Err(error) => log::error!("control API disabled: {error:#}"),
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: AppEvent) {
        let Some(game) = &mut self.game else { return };
        match event {
            AppEvent::Control(request) => {
                control::execute(request, &mut game.state, &mut game.renderer);
            }
        }
        if game.state.quit_requested {
            event_loop.exit();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(game) = &mut self.game else { return };
        let is_for_interface = game
            .state
            .interface
            .handle_window_event(&game.window, &event);
        game.input.handle_window_event(&event, is_for_interface);
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => game.renderer.resize(size.width, size.height),
            WindowEvent::RedrawRequested => {
                if let Err(error) = game.draw_frame() {
                    return self.fail(event_loop, error);
                }
                game.window.request_redraw();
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
            game.input.handle_device_event(&event);
        }
    }
}
