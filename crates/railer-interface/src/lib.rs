//! What is drawn over the 3D view. Every screen follows its mockup in docs/ui-mockups.

mod cab_label;
mod cab_screens;
mod career_panel;
mod contract_report;
mod debug_panel;
mod driving_display;
mod fast_forward;
mod launcher;
mod line_map;
mod loading_screen;
mod main_menu;
mod map_search;
mod map_switches;
mod next_trip;
mod on_foot;
mod options;
mod pause_menu;
mod photo_mode;
mod power_bars;
mod safety_alert;
mod safety_message;
mod saves;
mod shunting;
mod signals;
mod status_bar;
mod tool_panel;
mod traffic_map;
mod traffic_map_contracts;
mod traffic_map_route;
mod train_forces;
mod train_messages;
mod train_systems;
mod trip_report;

use egui::{
    Align2, Area, Color32, Context, CornerRadius, FontId, FullOutput, Id, LayerId, Order, Pos2,
    RawInput, Rect, Sense, Theme, Ui, ViewportId, pos2, vec2,
};
use winit::event::{KeyEvent, WindowEvent};
use winit::keyboard::PhysicalKey;
use winit::window::Window;

use cab_label::show_cab_label;
use cab_screens::CabScreens;
use contract_report::show_contract_report;
use debug_panel::{DEBUG_TITLE, DebugPanel};
use driving_display::{display_height, show_driving_display};
use fast_forward::show_fast_forward;
pub use launcher::Launcher;
use loading_screen::show_loading_screen;
use main_menu::MainMenu;
use next_trip::show_trip_notice;
use on_foot::show_on_foot;
use options::Options;
use pause_menu::show_pause_menu;
use photo_mode::show_photo_mode;
use railer_editor::view::EditorAction;
use railer_editor_interface::{BAR_HEIGHT, EditorInterface, show_test_bar};
use railer_game::game::{GameState, LauncherPage, PlayerCommand, Screen, Transition};
use railer_play::actions::Action;
use railer_play::trip_request::format_clock_time;
use railer_renderer::scene::Camera;
use railer_renderer::{InterfaceFrame, Renderer};
use railer_widgets::style::heading_font;
use railer_widgets::widgets::show_text_in;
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
const SHUNTING_WIDTH: f32 = 480.0;
const TRANSITION_TITLE_SIZE: f32 = 32.0;

pub struct Interface {
    context: Context,
    window_state: egui_winit::State,
    /// Kept from one trip to the next, with what was chosen.
    launcher: Launcher,
    main_menu: MainMenu,
    /// Only while the options are open.
    options: Option<Options>,
    debug_panel: DebugPanel,
    train_systems: TrainSystemsPanel,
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
            main_menu: MainMenu::default(),
            options: None,
            debug_panel: DebugPanel::default(),
            train_systems: TrainSystemsPanel::default(),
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
                // Under the map, the shunting panel takes nothing.
                || !self.traffic_map.is_open()
                    && self.shunting.take_key(*key, state.is_pressed()))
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
        let output = context.run_ui(input, |ui| {
            match state.screen {
                Screen::Launcher if matches!(state.launcher_page, LauncherPage::FreeDrive) => {
                    self.launcher.show(ui, &state.settings, &mut commands);
                }
                Screen::Launcher => self.main_menu.show(ui, state, &mut commands),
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
                            let contract = state
                                .shown_contract
                                .and_then(|index| state.simulation.contracts.done.get(index));
                            if let Some(contract) = contract {
                                show_contract_report(ui.ctx(), contract, &mut commands);
                            } else if let Some(finished) = state.shown_report() {
                                show_trip_report(ui.ctx(), finished, &mut commands);
                            }
                        }
                        _ => {}
                    }
                }
            }
            if let Some(transition) = state.transition() {
                show_transition(ui.ctx(), &transition);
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
            if state.panels.rendering_time {
                let top_right = pos2(screen.right() - VIEW_MARGIN, screen.top() + VIEW_MARGIN);
                let height = view_bottom - screen.top() - 2.0 * VIEW_MARGIN;
                let debug_panel = &mut self.debug_panel;
                if !debug_panel.show(context, top_right, height, state, renderer, commands) {
                    commands.push(PlayerCommand::Press(Action::RenderingTime));
                }
                let id = Id::unique(("tool panel", DEBUG_TITLE));
                context.move_to_top(LayerId::new(Order::Middle, id));
            }
            show_fast_forward(context, screen.top(), state);
            return;
        }
        self.traffic_map.close();
        let status_top = screen.bottom() - STATUS_BAR_HEIGHT;
        // It has nothing to show without a trip.
        let has_display = state.is_driving_display_open()
            && !state.is_on_foot()
            && state.simulation.trip().is_some();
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
        if state.screen == Screen::Driving {
            let view = Rect::from_min_max(screen.min, pos2(screen.right(), display_top));
            let bottom = alert_rect.map_or(display_top, |alert| alert.top());
            show_on_foot(context, view, bottom, state);
        }

        let mut view_top = screen.top();
        if let Some(edited) = state.editor.as_ref().filter(|editor| editor.is_testing()) {
            if show_test_bar(context, edited) {
                commands.push(PlayerCommand::Editor(EditorAction::StopTest));
            }
            view_top += BAR_HEIGHT;
        }
        show_fast_forward(context, view_top, state);
        let mut top_right = pos2(screen.right() - VIEW_MARGIN, view_top + VIEW_MARGIN);
        let largest_height = display_top - view_top - 2.0 * VIEW_MARGIN;
        if !state.panels.shunting || state.current_trip.is_none() {
            self.shunting.reset();
        } else if state.screen == Screen::Driving {
            let height = status_top - view_top - 2.0 * VIEW_MARGIN;
            self.shunting
                .show(context, top_right, height, state, commands);
            top_right.x -= SHUNTING_WIDTH + PANEL_SPACING;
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
                state,
                renderer,
                commands,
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

/// Black over everything, while the game jumps to another time and place.
fn show_transition(context: &Context, transition: &Transition) {
    let screen = context.content_rect();
    Area::new(Id::unique("transition"))
        .order(Order::Tooltip)
        .fixed_pos(screen.min)
        .default_size(screen.size())
        .fade_in(false)
        .show(context, |ui| {
            ui.allocate_rect(screen, Sense::click());
            ui.painter()
                .rect_filled(screen, CornerRadius::ZERO, Color32::BLACK);
            show_text_in(
                ui,
                screen.center(),
                Align2::CENTER_BOTTOM,
                &transition.title,
                FontId::new(TRANSITION_TITLE_SIZE, heading_font().family),
                Color32::WHITE,
            );
            show_text_in(
                ui,
                screen.center() + vec2(0.0, 12.0),
                Align2::CENTER_TOP,
                &format_clock_time(transition.clock_seconds),
                heading_font(),
                Color32::GRAY,
            );
        });
    context.move_to_top(LayerId::new(Order::Tooltip, Id::unique("transition")));
}

/// Whole euros, such as `12,480 €`.
fn money_text(amount: f64) -> String {
    let euros = amount.round() as i64;
    let digits = euros.unsigned_abs().to_string();
    let mut text = String::from(if euros < 0 { "-" } else { "" });
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text + " €"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_is_shown_in_whole_euros() {
        assert_eq!(money_text(0.0), "0 €");
        assert_eq!(money_text(999.6), "1,000 €");
        assert_eq!(money_text(-12_480.0), "-12,480 €");
        assert_eq!(money_text(1_234_567.0), "1,234,567 €");
    }
}
