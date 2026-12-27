//! What is drawn over the 3D view. Every screen follows its mockup in docs/ui-mockups.

mod debug_panel;
mod style;

use std::time::Duration;

use egui::{FullOutput, Pos2, RawInput, Rect, ViewportId, vec2};
use winit::event::{KeyEvent, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::Window;

use crate::renderer::{InterfaceFrame, Renderer};
use debug_panel::DebugPanel;

const DEBUG_PANEL_KEY: KeyCode = KeyCode::F3;

pub struct Interface {
    pub is_debug_panel_open: bool,
    context: egui::Context,
    window_state: egui_winit::State,
    debug_panel: DebugPanel,
}

impl Interface {
    pub fn new(window: &Window) -> Self {
        let context = egui::Context::default();
        style::apply(&context);
        let window_state = egui_winit::State::new(
            context.clone(),
            ViewportId::ROOT,
            window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );
        Self {
            is_debug_panel_open: false,
            context,
            window_state,
            debug_panel: DebugPanel::default(),
        }
    }

    /// Returns true when the event is for the interface, and not for the game behind it.
    pub fn handle_window_event(&mut self, window: &Window, event: &WindowEvent) -> bool {
        if let WindowEvent::KeyboardInput {
            event:
                KeyEvent {
                    physical_key: PhysicalKey::Code(DEBUG_PANEL_KEY),
                    state,
                    repeat,
                    ..
                },
            ..
        } = event
        {
            if state.is_pressed() && !repeat {
                self.is_debug_panel_open = !self.is_debug_panel_open;
            }
            return true;
        }
        self.window_state.on_window_event(window, event).consumed
    }

    /// Runs even when nothing is open, so that egui always knows what it covers.
    pub fn run_for_window(
        &mut self,
        window: &Window,
        frame_time: Duration,
        renderer: &mut Renderer,
    ) -> InterfaceFrame {
        let input = self.window_state.take_egui_input(window);
        let mut output = self.run(input, frame_time, renderer);
        let platform_output = std::mem::take(&mut output.platform_output);
        self.window_state
            .handle_platform_output(window, platform_output);
        self.build_frame(output)
    }

    /// For a screenshot of another size than the window, with the same text size.
    pub fn run_for_screenshot(
        &mut self,
        width: u32,
        height: u32,
        frame_time: Duration,
        renderer: &mut Renderer,
    ) -> InterfaceFrame {
        let size = vec2(width as f32, height as f32) / self.context.pixels_per_point();
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        };
        let viewport = input.viewports.entry(ViewportId::ROOT).or_default();
        viewport.native_pixels_per_point = self.context.native_pixels_per_point();
        // A panel that just opened is only measured by the first run, and drawn by the second.
        let mut output = self.run(input.clone(), frame_time, renderer);
        output.append(self.run(input, frame_time, renderer));
        self.build_frame(output)
    }

    fn run(
        &mut self,
        input: RawInput,
        frame_time: Duration,
        renderer: &mut Renderer,
    ) -> FullOutput {
        self.context.run_ui(input, |ui| {
            if self.is_debug_panel_open {
                self.is_debug_panel_open = self.debug_panel.show(ui.ctx(), frame_time, renderer);
            }
        })
    }

    fn build_frame(&self, output: FullOutput) -> InterfaceFrame {
        InterfaceFrame {
            textures: output.textures_delta,
            primitives: self
                .context
                .tessellate(output.shapes, output.pixels_per_point),
            pixels_per_point: output.pixels_per_point,
        }
    }
}
