//! What is drawn over the 3D view. Every screen follows its mockup in docs/ui-mockups.

mod cab_label;
mod cab_screens;
mod debug_panel;
mod driving_display;
mod launcher;
mod line_map;
mod loading_screen;
mod next_trip;
mod options;
mod pause_menu;
mod photo_mode;
mod safety_alert;
mod safety_message;
mod saves;
mod shunting;
mod signals;
mod status_bar;
mod tool_panel;
mod traffic_map;
mod train_forces;
mod train_messages;
mod train_systems;
mod trip_report;

use egui::{
    Area, Color32, Context, FullOutput, Id, LayerId, Order, Pos2, RawInput, Rect, Sense, Theme, Ui,
    ViewportId, pos2, vec2,
};
use winit::event::{KeyEvent, WindowEvent};
use winit::keyboard::PhysicalKey;
use winit::window::Window;

use cab_label::show_cab_label;
use cab_screens::CabScreens;
use debug_panel::DebugPanel;
use driving_display::{display_height, show_driving_display};
pub use launcher::Launcher;
use loading_screen::show_loading_screen;
use next_trip::{NEXT_TRIP_WIDTH, NextTripPanel, show_trip_notice};
use options::Options;
use pause_menu::show_pause_menu;
use photo_mode::show_photo_mode;
use railer_editor::view::EditorAction;
use railer_editor_interface::{BAR_HEIGHT, EditorInterface, show_test_bar};
use railer_game::game::{GameState, PlayerCommand, Screen};
use railer_play::actions::Action;
use railer_renderer::scene::Camera;
use railer_renderer::{InterfaceFrame, Renderer};
use safety_alert::show_safety_alert;
use safety_message::show_safety_message;
use saves::{SavesPanel, show_saved_notice};
use shunting::ShuntingPanel;
use status_bar::{STATUS_BAR_HEIGHT, show_status_bar};
use tool_panel::PANEL_WIDTH;
use traffic_map::{BOTTOM_BAR_HEIGHT, TrafficMap};
use train_forces::show_train_forces;
use train_messages::show_train_messages;
use train_systems::TrainSystemsPanel;
pub use trip_report::show_trip_report;

/// Around the panels opened over the 3D view.
const VIEW_MARGIN: f32 = 12.0;
const PANEL_SPACING: f32 = 10.0;

pub struct Interface {
    context: Context,
    window_state: egui_winit::State,
    /// Kept from one trip to the next, with what was chosen.
    launcher: Launcher,
    /// Only while the options are open.
    options: Option<Options>,
    debug_panel: DebugPanel,
    train_systems: TrainSystemsPanel,
    next_trip: NextTripPanel,
    shunting: ShuntingPanel,
    traffic_map: TrafficMap,
    saves: SavesPanel,
    /// Only while a route is edited.
    editor: Option<EditorInterface>,
    /// The mouse holds the acknowledge button down: now, and as the game knows it.
    is_acknowledge_held: bool,
    was_acknowledge_held: bool,
    pub cab_screens: CabScreens,
}

impl Interface {
    pub fn new(window: &Window, launcher: Launcher) -> Self {
        let context = Context::default();
        railer_widgets::style::apply(&context);
        let window_state = egui_winit::State::new(
            context.clone(),
            ViewportId::ROOT,
            window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );
        Self {
            context,
            window_state,
            launcher,
            options: None,
            debug_panel: DebugPanel::default(),
            train_systems: TrainSystemsPanel::default(),
            next_trip: NextTripPanel::default(),
            shunting: ShuntingPanel::default(),
            traffic_map: TrafficMap::default(),
            saves: SavesPanel::default(),
            editor: None,
            is_acknowledge_held: false,
            was_acknowledge_held: false,
            cab_screens: CabScreens::new(),
        }
    }

    /// Returns true when the event is for the interface, and not for the game behind it.
    pub fn handle_window_event(
        &mut self,
        window: &Window,
        event: &WindowEvent,
        screen: Screen,
    ) -> bool {
        if let WindowEvent::KeyboardInput {
            event:
                KeyEvent {
                    physical_key: PhysicalKey::Code(key),
                    state,
                    repeat: false,
                    ..
                },
            ..
        } = event
            && state.is_pressed()
            && let Some(options) = &mut self.options
            && options.take_key(*key)
        {
            return true;
        }
        if screen == Screen::Driving
            && let WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(key),
                        state,
                        ..
                    },
                ..
            } = event
            && (self.traffic_map.take_key(*key, state.is_pressed())
                // Under the map, the panels of the next trip and of shunting take nothing.
                || !self.traffic_map.is_open()
                    && (self.next_trip.take_key(*key, state.is_pressed())
                        || self.shunting.take_key(*key, state.is_pressed())))
        {
            return true;
        }
        // There, everything belongs to the interface, the view included.
        if screen == Screen::Editor {
            let _ = self.window_state.on_window_event(window, event);
            return true;
        }
        // Escape, Enter and N are those of the dialog. Releases still reach the game.
        if matches!(screen, Screen::Saves | Screen::Report)
            && matches!(event, WindowEvent::KeyboardInput { event, .. } if event.state.is_pressed())
        {
            let _ = self.window_state.on_window_event(window, event);
            return true;
        }
        // While driving, keys never move from button to button nor press one: they drive. The driver
        // may still hold the one that acknowledges when the message of the safety systems opens.
        let is_key = matches!(event, WindowEvent::KeyboardInput { .. });
        if is_key
            && matches!(screen, Screen::Driving | Screen::SafetyStop | Screen::Photo)
            && !self.context.text_edit_focused()
        {
            return false;
        }
        let is_consumed = self.window_state.on_window_event(window, event).consumed;
        // egui leaves the movements over its panels to the game.
        is_consumed
            || (matches!(event, WindowEvent::CursorMoved { .. })
                && self.context.is_pointer_over_egui())
    }

    /// Runs even when nothing is open, so that egui always knows what it covers. Also returns what
    /// the player asked for.
    pub fn run_for_window(
        &mut self,
        window: &Window,
        state: &GameState,
        renderer: &mut Renderer,
    ) -> (InterfaceFrame, Vec<PlayerCommand>) {
        self.cab_screens.refresh(state, renderer);
        let input = self.window_state.take_egui_input(window);
        let (mut output, mut commands) = self.run(input, state, renderer);
        if self.is_acknowledge_held != self.was_acknowledge_held {
            self.was_acknowledge_held = self.is_acknowledge_held;
            let command = PlayerCommand::Hold(Action::Acknowledge, self.is_acknowledge_held);
            commands.push(command);
        }
        self.train_systems.push_button_commands(&mut commands);
        let platform_output = std::mem::take(&mut output.platform_output);
        self.window_state
            .handle_platform_output(window, platform_output);
        let frame = InterfaceFrame {
            hides_scene: matches!(state.screen, Screen::Launcher | Screen::Loading)
                || state.screen == Screen::Saves && state.simulation.player_train().is_none(),
            ..self.build_frame(output)
        };
        (frame, commands)
    }

    /// For a screenshot of another size than the window, with the same text size.
    pub fn run_for_screenshot(
        &mut self,
        width: u32,
        height: u32,
        state: &GameState,
        renderer: &mut Renderer,
    ) -> InterfaceFrame {
        let size = vec2(width as f32, height as f32) / self.context.pixels_per_point();
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        };
        let viewport = input.viewports.entry(ViewportId::ROOT).or_default();
        viewport.native_pixels_per_point = self.context.native_pixels_per_point();
        // A panel that just opened is only measured by the first run, and drawn by the second. This
        // input holds no click, so the player asks for nothing.
        let (mut output, _) = self.run(input.clone(), state, renderer);
        output.append(self.run(input, state, renderer).0);
        self.build_frame(output)
    }

    fn run(
        &mut self,
        input: RawInput,
        state: &GameState,
        renderer: &mut Renderer,
    ) -> (FullOutput, Vec<PlayerCommand>) {
        if state.screen != Screen::Options {
            self.options = None;
        }
        if state.screen != Screen::Saves {
            self.saves = SavesPanel::default();
        }
        if state.editor.is_none() {
            self.editor = None;
        }
        self.is_acknowledge_held = false;
        self.train_systems.begin_frame(&state.simulation);
        let mut commands = Vec::new();
        let mut editor_actions = Vec::new();
        let context = self.context.clone();
        // The saved trips open over the menu or over the trip.
        let has_train = state.simulation.player_train().is_some();
        context.set_theme(match state.screen {
            Screen::Saves if !has_train => Theme::Light,
            Screen::Saves
            | Screen::Driving
            | Screen::PauseMenu
            | Screen::SafetyStop
            | Screen::Report
            | Screen::Photo
            | Screen::Editor => Theme::Dark,
            Screen::Launcher | Screen::Loading | Screen::Options => Theme::Light,
        });
        let output = context.run_ui(input, |ui| match state.screen {
            Screen::Launcher => self.launcher.show(ui, &state.settings, &mut commands),
            Screen::Editor => {
                if let Some(edited) = &state.editor {
                    self.editor.get_or_insert_with(EditorInterface::new).show(
                        ui,
                        edited,
                        &mut editor_actions,
                    );
                }
            }
            Screen::Loading => {
                if let Some(loading) = &state.loading {
                    show_loading_screen(ui, loading, &mut commands);
                }
            }
            Screen::Options => self
                .options
                .get_or_insert_with(|| Options::new(&state.settings))
                .show(ui, state.options_page, &mut commands),
            Screen::Saves => {
                if has_train {
                    self.show_driving_screen(ui.ctx(), state, renderer, &mut commands);
                } else {
                    // Only seen behind the dialog: nothing it asks for counts.
                    self.launcher.show(ui, &state.settings, &mut Vec::new());
                }
                self.saves.show(ui.ctx(), state, &mut commands);
            }
            Screen::Photo => {
                show_photo_mode(ui.ctx(), state, renderer.window_image_size(), &mut commands);
            }
            Screen::Driving | Screen::PauseMenu | Screen::SafetyStop | Screen::Report => {
                let fade = state.fade();
                if fade > 0.0 {
                    // Under every area: the panels and menus stay.
                    let black = Color32::from_black_alpha((fade * 255.0).round() as u8);
                    let screen = ui.ctx().content_rect();
                    let painter = ui.ctx().layer_painter(LayerId::background());
                    painter.rect_filled(screen, 0.0, black);
                }
                self.show_driving_screen(ui.ctx(), state, renderer, &mut commands);
                match state.screen {
                    Screen::PauseMenu => {
                        show_pause_menu(ui.ctx(), state, &mut commands);
                    }
                    Screen::SafetyStop => show_safety_message(ui.ctx(), state, &mut commands),
                    Screen::Report => {
                        if let Some(finished) = state.simulation.missions.done.last() {
                            show_trip_report(
                                ui.ctx(),
                                &finished.title,
                                &finished.report,
                                &mut commands,
                            );
                        }
                    }
                    _ => {}
                }
            }
        });
        commands.extend(editor_actions.into_iter().map(PlayerCommand::Editor));
        (output, commands)
    }

    pub fn editor_camera(&self) -> Option<Camera> {
        self.editor.as_ref()?.camera()
    }

    fn show_driving_screen(
        &mut self,
        context: &Context,
        state: &GameState,
        renderer: &mut Renderer,
        commands: &mut Vec<PlayerCommand>,
    ) {
        let screen = context.content_rect();
        if state.panels.traffic_map && state.screen == Screen::Driving {
            self.traffic_map.show(context, state, commands);
            // The safety systems do not wait: their alert stays over the map.
            let view_bottom = screen.bottom() - BOTTOM_BAR_HEIGHT;
            if let Some((_, is_button_down)) = show_safety_alert(context, view_bottom, state) {
                self.is_acknowledge_held = is_button_down;
                let alert = LayerId::new(Order::Middle, Id::unique("safety alert"));
                context.move_to_top(alert);
            }
            return;
        }
        self.traffic_map.close();
        let status_top = screen.bottom() - STATUS_BAR_HEIGHT;
        // It has nothing to show without a trip.
        let has_display = state.is_driving_display_open() && state.simulation.trip().is_some();
        let display_top = if has_display {
            status_top - display_height(screen.width(), &state.simulation)
        } else {
            status_top
        };
        if state.screen == Screen::Driving {
            let view = Rect::from_min_max(screen.min, pos2(screen.right(), display_top));
            show_cab_label(context, view, state);
        }
        let status_rect = Rect::from_min_max(pos2(screen.left(), status_top), screen.max);
        show_fixed_area(context, "status bar", status_rect, |ui| {
            show_status_bar(ui, status_rect, state, commands);
        });
        if has_display {
            let display_rect = Rect::from_min_max(
                pos2(screen.left(), display_top),
                pos2(screen.right(), status_top),
            );
            show_fixed_area(context, "driving display", display_rect, |ui| {
                show_driving_display(ui, display_rect, &state.simulation);
            });
        }

        // The message says the same, and more.
        let mut alert_rect = None;
        if !matches!(state.screen, Screen::SafetyStop | Screen::Report) {
            if let Some((rect, is_button_down)) = show_safety_alert(context, display_top, state) {
                alert_rect = Some(rect);
                self.is_acknowledge_held = is_button_down;
            } else {
                alert_rect = show_trip_notice(context, display_top, state, commands);
            }
        }
        if matches!(state.screen, Screen::Driving | Screen::PauseMenu) {
            alert_rect = show_saved_notice(context, display_top, alert_rect, state).or(alert_rect);
        }
        show_train_messages(context, display_top, alert_rect, state);

        let mut view_top = screen.top();
        if let Some(edited) = state.editor.as_ref().filter(|editor| editor.is_testing()) {
            if show_test_bar(context, edited) {
                commands.push(PlayerCommand::Editor(EditorAction::StopTest));
            }
            view_top += BAR_HEIGHT;
        }
        let mut top_right = pos2(screen.right() - VIEW_MARGIN, view_top + VIEW_MARGIN);
        let largest_height = display_top - view_top - 2.0 * VIEW_MARGIN;
        // Reset under a report, so that it opens on the missions afterwards.
        if !state.panels.next_trip || state.current_trip.is_none() || state.screen == Screen::Report
        {
            self.next_trip.reset();
        } else if state.screen == Screen::Driving {
            let height = status_top - view_top - 2.0 * VIEW_MARGIN;
            self.next_trip
                .show(context, top_right, height, state, commands);
            top_right.x -= NEXT_TRIP_WIDTH + PANEL_SPACING;
        }
        if !state.panels.shunting || state.current_trip.is_none() {
            self.shunting.reset();
        } else if state.screen == Screen::Driving {
            let height = status_top - view_top - 2.0 * VIEW_MARGIN;
            self.shunting
                .show(context, top_right, height, state, commands);
            // As wide as the panel of the next trip, which is never open with it.
            top_right.x -= NEXT_TRIP_WIDTH + PANEL_SPACING;
        }
        if state.panels.train_forces {
            if !show_train_forces(context, top_right, largest_height, &state.simulation) {
                commands.push(PlayerCommand::Press(Action::TrainForces));
            }
            top_right.x -= PANEL_WIDTH + PANEL_SPACING;
        }
        if state.panels.rendering_time
            && !self.debug_panel.show(
                context,
                top_right,
                largest_height,
                state.frame_time,
                renderer,
            )
        {
            commands.push(PlayerCommand::Press(Action::RenderingTime));
        }
        if state.panels.rendering_time {
            top_right.x -= PANEL_WIDTH + PANEL_SPACING;
        }
        if state.panels.train_systems
            && !self
                .train_systems
                .show(context, top_right, largest_height, state, commands)
        {
            commands.push(PlayerCommand::Press(Action::TrainSystems));
        }
    }

    fn build_frame(&mut self, output: FullOutput) -> InterfaceFrame {
        InterfaceFrame {
            textures: output.textures_delta,
            primitives: self
                .context
                .tessellate(output.shapes, output.pixels_per_point),
            map_lines: self
                .editor
                .as_mut()
                .and_then(|editor| editor.map_lines.take()),
            pixels_per_point: output.pixels_per_point,
            hides_scene: false,
        }
    }
}

/// A part of the screen that belongs to the interface: the mouse no longer reaches the game there.
fn show_fixed_area(context: &Context, name: &str, rect: Rect, add_contents: impl FnOnce(&mut Ui)) {
    Area::new(Id::unique(name))
        .fixed_pos(rect.min)
        .default_size(rect.size())
        .fade_in(false)
        .show(context, |ui| {
            ui.allocate_rect(rect, Sense::hover());
            add_contents(ui);
        });
}
