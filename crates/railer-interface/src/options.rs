//! Settings of the player. Mockup: docs/ui-mockups/options.html.

use egui::{
    Align, Align2, CornerRadius, Layout, Rect, ScrollArea, Sense, Slider, Stroke, Ui, Vec2, pos2,
    vec2,
};
use winit::keyboard::KeyCode;

use railer_game::game::{OptionsPage, PlayerCommand};
use railer_play::actions::{ACTIONS, Action, key_label};
use railer_play::settings::{FrameRateLimit, SoundSettings, UserSettings, WindowMode};
use railer_renderer::{QUALITY_LEVELS, UPSCALING_MODES};
use railer_widgets::style::STUDIO;
use railer_widgets::widgets::{
    ButtonKind, CONTROL_HEIGHT, FIELD_HEIGHT, PANEL_PADDING, PRIMARY_BUTTON_WIDTH, allocate_row,
    child_ui, show_button, show_checkbox, show_choice, show_focus, show_panel_head, show_screen,
    show_slider, show_text, show_text_within,
};

const TAB_HEIGHT: f32 = 25.0;
/// The settings do not stretch with the screen.
const PAGE_WIDTH: f32 = 600.0;

// Positions from the top left of the page.
const PAGE_MARGIN: Vec2 = vec2(16.0, 12.0);
const FIELD_LEFT: f32 = 198.0;
const FIELD_WIDTH: f32 = 260.0;
const PERCENTAGE_RIGHT: f32 = 518.0;
const CHOICE_STEP: f32 = 30.0;
const SLIDER_STEP: f32 = 28.0;

// Columns of the controls page.
const HEADER_HEIGHT: f32 = 24.0;
const BINDING_ROW_HEIGHT: f32 = 28.0;
const ACTION_LEFT: f32 = 8.0;
const KEY_LEFT: f32 = 215.0;
const KEY_WIDTH: f32 = 130.0;
const GAMEPAD_LEFT: f32 = 413.0;

/// The settings being changed. They only reach the game with the OK button.
pub struct Options {
    settings: UserSettings,
    /// The action whose new key is awaited.
    listening_action: Option<Action>,
    problem: Option<String>,
}

impl Options {
    pub fn new(settings: &UserSettings) -> Self {
        Self {
            settings: settings.clone(),
            listening_action: None,
            problem: None,
        }
    }

    /// Returns true when the key was awaited.
    pub fn take_key(&mut self, key: KeyCode) -> bool {
        let Some(action) = self.listening_action.take() else {
            return false;
        };
        if let Err(current_use) = self.settings.bind_key(action, key) {
            let label = key_label(key);
            self.problem = Some(format!("{label} is already used by \"{current_use}\"."));
        }
        true
    }

    pub fn show(&mut self, ui: &mut Ui, page: OptionsPage, commands: &mut Vec<PlayerCommand>) {
        // Clicking anywhere else gives up waiting for a key. A click on another key starts again.
        if ui.input(|input| input.pointer.any_pressed()) {
            self.listening_action = None;
        }
        let frame = show_screen(ui, "Options", &STUDIO);
        let tabs = show_panel_head(ui, frame.side, "Settings", &STUDIO);
        show_tabs(ui, tabs, page, commands);
        let title = match page {
            OptionsPage::Graphics => "Graphics",
            OptionsPage::Sound => "Sound",
            OptionsPage::Controls => "Controls",
        };
        let content = show_panel_head(ui, frame.main, title, &STUDIO);
        let page_rect = content.with_max_x(content.right().min(content.left() + PAGE_WIDTH));
        match page {
            OptionsPage::Graphics => self.show_graphics(ui, page_rect),
            OptionsPage::Sound => self.show_sound(ui, page_rect),
            OptionsPage::Controls => self.show_controls(ui, page_rect),
        }
        self.show_footer(ui, frame.bottom_bar, commands);
    }

    fn show_graphics(&mut self, ui: &mut Ui, page: Rect) {
        let mut top = page.top() + PAGE_MARGIN.y;
        let field = show_label(ui, page, top, "Window mode");
        let modes = [WindowMode::BorderlessFullScreen, WindowMode::Windowed];
        let titles = ["Borderless full screen", "Windowed"];
        let selected = position_of(&modes, &self.settings.window_mode);
        if let Some(index) =
            show_choice(ui, field, "window mode", titles[selected], &titles, |_| {
                true
            })
        {
            self.settings.window_mode = modes[index];
        }

        top += CHOICE_STEP;
        let field = show_label(ui, page, top, "Frame rate limit");
        let limits = [
            FrameRateLimit::MonitorRefreshRate,
            FrameRateLimit::FramesPerSecond(60),
            FrameRateLimit::FramesPerSecond(30),
        ];
        // The renderer always waits for the screen, so the last one cannot be chosen yet.
        let titles = ["Monitor refresh rate", "60 fps", "30 fps", "None"];
        let selected = position_of(&limits, &self.settings.frame_rate_limit);
        if let Some(index) = show_choice(
            ui,
            field,
            "frame rate limit",
            titles[selected],
            &titles,
            |index| index < limits.len(),
        ) {
            self.settings.frame_rate_limit = limits[index];
        }

        top += CHOICE_STEP;
        let field = show_label(ui, page, top, "Quality");
        let titles = QUALITY_LEVELS.each_ref().map(|level| level.title);
        let selected = titles[self.settings.quality as usize];
        if let Some(index) = show_choice(ui, field, "quality", selected, &titles, |_| true) {
            self.settings.choose_quality(QUALITY_LEVELS[index].quality);
        }

        top += CHOICE_STEP;
        let field = show_label(ui, page, top, "Upscaling");
        let titles = UPSCALING_MODES.each_ref().map(|mode| mode.title);
        let selected = titles[self.settings.upscaling as usize];
        if let Some(index) = show_choice(ui, field, "upscaling", selected, &titles, |_| true) {
            self.settings.upscaling = UPSCALING_MODES[index].upscaling;
        }

        // Without any effect yet: shown as they will be, but greyed out.
        top += CHOICE_STEP;
        for (label, percentage) in [
            ("Motion blur", 40),
            ("Bloom", 50),
            ("Sharpening", 30),
            ("Film grain", 0),
        ] {
            show_percentage(ui, page, top, label, &mut { percentage }, false);
            top += SLIDER_STEP;
        }
        show_option(
            ui,
            page,
            top,
            "Depth of field",
            "Enable in external views",
            &mut self.settings.external_depth_of_field,
            true,
        );
    }

    fn show_sound(&mut self, ui: &mut Ui, page: Rect) {
        let mut top = page.top() + PAGE_MARGIN.y;
        let field = show_label(ui, page, top, "Output device");
        let device = "System default";
        show_choice(ui, field, "output device", device, &[device], |_| true);
        top += CHOICE_STEP;

        let SoundSettings {
            master_volume,
            own_train_volume,
            cab_equipment_volume,
            surroundings_volume,
            is_muted_in_background,
        } = &mut self.settings.sound;
        for (label, volume) in [
            ("Master volume", master_volume),
            ("Own train", own_train_volume),
            ("Cab equipment", cab_equipment_volume),
            ("Surroundings", surroundings_volume),
        ] {
            show_percentage(ui, page, top, label, volume, true);
            top += SLIDER_STEP;
        }
        show_option(
            ui,
            page,
            top,
            "In background",
            "Mute when the window is not active",
            is_muted_in_background,
            true,
        );
    }

    fn show_controls(&mut self, ui: &mut Ui, page: Rect) {
        let header = Rect::from_min_size(page.min, vec2(page.width(), HEADER_HEIGHT));
        for (x, title) in [
            (ACTION_LEFT, "Action"),
            (KEY_LEFT, "Keyboard"),
            (GAMEPAD_LEFT, "Gamepad"),
        ] {
            let position = header.left_center() + vec2(x, 0.0);
            show_text(ui, position, Align2::LEFT_CENTER, title, STUDIO.muted);
        }
        ui.painter().hline(
            header.x_range(),
            header.bottom() - 0.5,
            Stroke::new(1.0, STUDIO.border),
        );

        let rows = page.with_min_y(header.bottom());
        let layout = Layout::top_down(Align::Min);
        let mut rows_ui = child_ui(ui, rows.min, rows.size(), layout);
        rows_ui.spacing_mut().item_spacing = Vec2::ZERO;
        ScrollArea::vertical()
            .id_salt("controls")
            .auto_shrink(false)
            .show(&mut rows_ui, |ui| {
                for description in &ACTIONS {
                    let row = allocate_row(ui, BINDING_ROW_HEIGHT);
                    let action = description.action;
                    let position = row.left_center() + vec2(ACTION_LEFT, 0.0);
                    show_text(
                        ui,
                        position,
                        Align2::LEFT_CENTER,
                        description.title,
                        STUDIO.text,
                    );

                    let button = Rect::from_center_size(
                        row.left_center() + vec2(KEY_LEFT + KEY_WIDTH / 2.0, 0.0),
                        vec2(KEY_WIDTH, CONTROL_HEIGHT),
                    );
                    let text = if self.listening_action == Some(action) {
                        "Press a key".to_owned()
                    } else {
                        self.settings.key(action).map(key_label).unwrap_or_default()
                    };
                    let kind = ButtonKind::Normal;
                    if show_button(ui, button, description.title, &text, kind, &STUDIO) {
                        self.listening_action = Some(action);
                        self.problem = None;
                    }

                    let gamepad = self
                        .settings
                        .gamepad_input(action)
                        .map_or("Not assigned", |input| input.title());
                    let position = row.left_center() + vec2(GAMEPAD_LEFT, 0.0);
                    show_text(ui, position, Align2::LEFT_CENTER, gamepad, STUDIO.text);
                }
            });
    }

    fn show_footer(&mut self, ui: &Ui, bar: Rect, commands: &mut Vec<PlayerCommand>) {
        let button = |left: f32, width: f32, height: f32| {
            let top = bar.center().y - height / 2.0;
            Rect::from_min_size(pos2(left, top), vec2(width, height))
        };
        let restore = button(bar.left() + PANEL_PADDING, 129.0, CONTROL_HEIGHT);
        let accept = button(
            bar.right() - PANEL_PADDING - PRIMARY_BUTTON_WIDTH,
            PRIMARY_BUTTON_WIDTH,
            FIELD_HEIGHT,
        );
        let cancel = button(accept.left() - 8.0 - 71.0, 71.0, CONTROL_HEIGHT);

        let normal = ButtonKind::Normal;
        if show_button(ui, restore, "restore", "Restore defaults", normal, &STUDIO) {
            *self = Self::new(&UserSettings::default());
        }
        if show_button(ui, cancel, "cancel", "Cancel", normal, &STUDIO) {
            commands.push(PlayerCommand::CloseOptions);
        }
        if show_button(ui, accept, "accept", "OK", ButtonKind::Primary, &STUDIO) {
            commands.push(PlayerCommand::ChangeSettings(self.settings.clone()));
        }
        if let Some(problem) = &self.problem {
            let rect = Rect::from_min_max(
                restore.right_top() + vec2(16.0, 0.0),
                cancel.left_bottom() - vec2(8.0, 0.0),
            );
            show_text_within(ui, rect, problem, STUDIO.danger);
        }
    }
}

fn show_tabs(ui: &Ui, tabs: Rect, page: OptionsPage, commands: &mut Vec<PlayerCommand>) {
    for (index, (title, tab_page)) in [
        ("Graphics", OptionsPage::Graphics),
        ("Sound", OptionsPage::Sound),
        ("Controls", OptionsPage::Controls),
    ]
    .into_iter()
    .enumerate()
    {
        let tab = Rect::from_min_size(
            tabs.min + vec2(0.0, index as f32 * TAB_HEIGHT),
            vec2(tabs.width(), TAB_HEIGHT),
        );
        let response = ui.interact(tab, ui.make_persistent_id(title), Sense::click());
        let (fill, color) = if tab_page == page {
            (STUDIO.accent, STUDIO.on_accent)
        } else if response.hovered() {
            (STUDIO.hover, STUDIO.text)
        } else {
            (STUDIO.window, STUDIO.text)
        };
        ui.painter().rect_filled(tab, CornerRadius::ZERO, fill);
        show_focus(ui, tab.shrink(3.0), &response, STUDIO.text);
        let position = tab.left_center() + vec2(PANEL_PADDING, 0.0);
        show_text(ui, position, Align2::LEFT_CENTER, title, color);
        if response.clicked() {
            commands.push(PlayerCommand::ShowOptionsPage(tab_page));
        }
    }
}

/// Returns the place of the field beside it.
fn show_label(ui: &Ui, page: Rect, top: f32, label: &str) -> Rect {
    let field = Rect::from_min_size(
        pos2(page.left() + FIELD_LEFT, top),
        vec2(FIELD_WIDTH, CONTROL_HEIGHT),
    );
    let position = pos2(page.left() + PAGE_MARGIN.x, field.center().y);
    show_text(ui, position, Align2::LEFT_CENTER, label, STUDIO.text);
    field
}

fn show_percentage(
    ui: &mut Ui,
    page: Rect,
    top: f32,
    label: &str,
    percentage: &mut u8,
    is_enabled: bool,
) {
    let field = show_label(ui, page, top, label);
    show_slider(
        ui,
        field,
        Slider::new(percentage, 0..=100),
        is_enabled,
        &STUDIO,
    );
    let position = pos2(page.left() + PERCENTAGE_RIGHT, field.center().y);
    let color = if is_enabled {
        STUDIO.text
    } else {
        STUDIO.muted
    };
    let text = format!("{percentage} %");
    show_text(ui, position, Align2::RIGHT_CENTER, &text, color);
}

fn show_option(
    ui: &mut Ui,
    page: Rect,
    top: f32,
    label: &str,
    title: &str,
    is_checked: &mut bool,
    is_enabled: bool,
) {
    let field = show_label(ui, page, top, label);
    let layout = Layout::left_to_right(Align::Center);
    let mut field_ui = child_ui(ui, field.min, field.size(), layout);
    if !is_enabled {
        field_ui.disable();
    }
    field_ui.add_space(4.0);
    show_checkbox(&mut field_ui, is_checked, title, &STUDIO);
}

fn position_of<T: PartialEq>(values: &[T], value: &T) -> usize {
    values
        .iter()
        .position(|candidate| candidate == value)
        .unwrap_or(0)
}
