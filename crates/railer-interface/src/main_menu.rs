//! The main menu and the companies: the first screens of the game, before the free drive.

use std::path::PathBuf;

use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Key, Layout, Rect, ScrollArea, Sense, TextEdit,
    Ui, Vec2, pos2, vec2,
};

use super::money_text;
use super::saves::date_time_text;
use super::traffic_map::{SELECTED_ROW, STRIPE, time_text};
use railer_game::game::{GameState, LauncherPage, PlayerCommand, Screen};
use railer_play::trip_request::HandlingChoice;
use railer_widgets::style::{DESKTOP, STUDIO, heading_font};
use railer_widgets::widgets::{
    ButtonKind, child_ui, show_button, show_focus, show_text, show_text_in, show_text_within,
};

const TITLE_SIZE: f32 = 40.0;
const COLUMN_WIDTH: f32 = 320.0;
const SMALLEST_MARGIN: f32 = 40.0;
const BUTTON_HEIGHT: f32 = 40.0;
const BUTTON_STEP: f32 = 48.0;
const GROUP_GAP: f32 = 24.0;
const LINE_HEIGHT: f32 = 20.0;
const CHOICE_HEIGHT: f32 = 48.0;
const LIST_WIDTH: f32 = 760.0;
const ROW_HEIGHT: f32 = 48.0;
const ROW_PADDING: f32 = 10.0;
const ROW_BUTTON_WIDTH: f32 = 84.0;
const ROW_BUTTON_HEIGHT: f32 = 26.0;
const NAME_LENGTH: usize = 32;
const DEFAULT_NAME: &str = "My railway";

#[derive(Default)]
pub(super) struct MainMenu {
    /// Missing until the new company page shows it.
    name: Option<String>,
    handling: HandlingChoice,
    delete_asked: Option<PathBuf>,
}

impl MainMenu {
    pub fn show(&mut self, ui: &mut Ui, state: &GameState, commands: &mut Vec<PlayerCommand>) {
        let screen = ui.ctx().content_rect();
        ui.painter()
            .rect_filled(screen, CornerRadius::ZERO, DESKTOP);
        let left =
            screen.left() + ((screen.width() / 3.0 - COLUMN_WIDTH) / 2.0).max(SMALLEST_MARGIN);
        let top = screen.top() + screen.height() * 0.18;
        show_text_in(
            ui,
            pos2(left, top),
            Align2::LEFT_TOP,
            "RAILER",
            FontId::new(TITLE_SIZE, heading_font().family),
            STUDIO.text,
        );
        let column = Rect::from_min_max(
            pos2(left, top + TITLE_SIZE + 2.0 * GROUP_GAP),
            pos2(left + COLUMN_WIDTH, screen.bottom()),
        );
        if !matches!(state.launcher_page, LauncherPage::NewCompany) {
            self.name = None;
        }
        if !matches!(state.launcher_page, LauncherPage::Companies) {
            self.delete_asked = None;
        }
        match state.launcher_page {
            LauncherPage::NewCompany => self.show_new_company(ui, column, commands),
            LauncherPage::Companies => {
                let right = (column.left() + LIST_WIDTH).min(screen.right() - SMALLEST_MARGIN);
                self.show_companies(ui, column.with_max_x(right), state, commands);
            }
            _ => show_home(ui, column, state, commands),
        }
    }

    fn show_new_company(&mut self, ui: &mut Ui, column: Rect, commands: &mut Vec<PlayerCommand>) {
        let mut top = column.top();
        let line = |top: f32, height: f32| {
            Rect::from_min_size(pos2(column.left(), top), vec2(column.width(), height))
        };
        show_text_within(ui, line(top, LINE_HEIGHT), "Company name", STUDIO.muted);
        top += LINE_HEIGHT + 4.0;
        let name = self.name.get_or_insert_with(|| DEFAULT_NAME.to_owned());
        let field = line(top, BUTTON_HEIGHT);
        let text_edit = TextEdit::singleline(name)
            .char_limit(NAME_LENGTH)
            .margin(egui::Margin::symmetric(8, 2))
            .align(Align2::LEFT_CENTER)
            .min_size(field.size());
        ui.place(field, text_edit);
        top += BUTTON_HEIGHT + GROUP_GAP;

        show_text_within(ui, line(top, LINE_HEIGHT), "Handling", STUDIO.muted);
        top += LINE_HEIGHT + 4.0;
        for choice in HandlingChoice::ALL {
            let row = line(top, CHOICE_HEIGHT);
            let id = ui.make_persistent_id(choice.title());
            let response = ui.interact(row, id, Sense::click());
            let fill = if self.handling == choice {
                SELECTED_ROW
            } else if response.hovered() {
                STUDIO.hover
            } else {
                STUDIO.window
            };
            ui.painter().rect_filled(row, CornerRadius::ZERO, fill);
            show_focus(ui, row.shrink(2.0), &response, STUDIO.accent);
            let text_rect = row.shrink2(vec2(ROW_PADDING, 4.0));
            let upper = text_rect.with_max_y(text_rect.center().y);
            show_text_within(ui, upper, choice.title(), STUDIO.text);
            let lower = text_rect.with_min_y(text_rect.center().y);
            show_text_within(ui, lower, choice.explanation(), STUDIO.muted);
            if response.clicked() {
                self.handling = choice;
            }
            top += CHOICE_HEIGHT + 2.0;
        }
        top += GROUP_GAP;

        let name = name_of(self.name.as_deref());
        let (is_enter, is_escape) = ui.input(|input| {
            (
                input.key_pressed(Key::Enter),
                input.key_pressed(Key::Escape),
            )
        });
        let kind = if name.is_some() {
            ButtonKind::Primary
        } else {
            ButtonKind::Disabled
        };
        let is_started = show_button(
            ui,
            line(top, BUTTON_HEIGHT),
            "start company",
            "Start",
            kind,
            &STUDIO,
        );
        if (is_started || is_enter)
            && let Some(name) = name
        {
            commands.push(PlayerCommand::NewCompany {
                name,
                handling: self.handling,
            });
        }
        let back = line(top + BUTTON_STEP, BUTTON_HEIGHT);
        if show_button(ui, back, "back", "Back", ButtonKind::Normal, &STUDIO) || is_escape {
            commands.push(PlayerCommand::ShowLauncherPage(LauncherPage::Home));
        }
    }

    fn show_companies(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        state: &GameState,
        commands: &mut Vec<PlayerCommand>,
    ) {
        let list_height = (state.companies.len() as f32 * ROW_HEIGHT)
            .min(area.height() - BUTTON_STEP - GROUP_GAP - SMALLEST_MARGIN)
            .max(ROW_HEIGHT);
        let list = area.with_max_y(area.top() + list_height);
        ui.painter()
            .rect_filled(list, CornerRadius::ZERO, STUDIO.window);
        let mut list_ui = child_ui(ui, list.min, list.size(), Layout::top_down(Align::Min));
        list_ui.set_clip_rect(list.intersect(ui.clip_rect()));
        list_ui.spacing_mut().item_spacing = Vec2::ZERO;
        ScrollArea::vertical()
            .id_salt("companies")
            .auto_shrink(false)
            .show(&mut list_ui, |ui| {
                for (index, company) in state.companies.iter().enumerate() {
                    let size = vec2(ui.available_width(), ROW_HEIGHT);
                    let row = ui.allocate_exact_size(size, Sense::hover()).0;
                    if index % 2 == 1 {
                        ui.painter().rect_filled(row, CornerRadius::ZERO, STRIPE);
                    }
                    let button = |right: f32| {
                        Rect::from_center_size(
                            pos2(right - ROW_BUTTON_WIDTH / 2.0, row.center().y),
                            vec2(ROW_BUTTON_WIDTH, ROW_BUTTON_HEIGHT),
                        )
                    };
                    let delete = button(row.right() - ROW_PADDING);
                    let resume = button(delete.left() - 6.0);
                    let text_rect = row
                        .with_max_x(resume.left() - ROW_PADDING)
                        .shrink2(vec2(ROW_PADDING, 4.0));
                    let upper = text_rect.with_max_y(text_rect.center().y);
                    let title = format!("{}, {}", company.name, money_text(company.money));
                    show_text_within(ui, upper, &title, STUDIO.text);
                    let contracts = match company.contract_count {
                        1 => "1 contract done".to_owned(),
                        count => format!("{count} contracts done"),
                    };
                    let place = company
                        .place
                        .as_ref()
                        .map_or_else(String::new, |place| format!("  ·  {place}"));
                    let played = date_time_text(company.saved_at);
                    let note = format!("{contracts}{place}  ·  played {played}");
                    let lower = text_rect.with_min_y(text_rect.center().y);
                    show_text_within(ui, lower, &note, STUDIO.muted);

                    let name = format!("continue company {index}");
                    if show_button(ui, resume, &name, "Continue", ButtonKind::Normal, &STUDIO) {
                        commands.push(PlayerCommand::ContinueCompany(company.file.clone()));
                    }
                    let is_sure_asked = self.delete_asked.as_ref() == Some(&company.file);
                    let title = if is_sure_asked { "Sure?" } else { "Delete" };
                    let name = format!("delete company {index}");
                    if show_button(ui, delete, &name, title, ButtonKind::Normal, &STUDIO) {
                        if is_sure_asked {
                            commands.push(PlayerCommand::DeleteCompany(company.file.clone()));
                            self.delete_asked = None;
                        } else {
                            self.delete_asked = Some(company.file.clone());
                        }
                    }
                }
                if state.companies.is_empty() {
                    let position = list.left_top() + vec2(ROW_PADDING, ROW_HEIGHT / 2.0);
                    show_text(
                        ui,
                        position,
                        Align2::LEFT_CENTER,
                        "No company yet.",
                        STUDIO.muted,
                    );
                }
            });
        let back = Rect::from_min_size(
            pos2(area.left(), list.bottom() + GROUP_GAP),
            vec2(COLUMN_WIDTH, BUTTON_HEIGHT),
        );
        if show_button(ui, back, "back", "Back", ButtonKind::Normal, &STUDIO)
            || ui.input(|input| input.key_pressed(Key::Escape))
        {
            commands.push(PlayerCommand::ShowLauncherPage(LauncherPage::Home));
        }
    }
}

/// Without the spaces around it. Missing when nothing is left.
fn name_of(typed: Option<&str>) -> Option<String> {
    typed
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
}

fn show_home(ui: &Ui, column: Rect, state: &GameState, commands: &mut Vec<PlayerCommand>) {
    let mut top = column.top();
    let button = |top: f32, title: &str, kind: ButtonKind| {
        let rect = Rect::from_min_size(
            pos2(column.left(), top),
            vec2(column.width(), BUTTON_HEIGHT),
        );
        show_button(ui, rect, title, title, kind, &STUDIO)
    };
    if let Some(company) = state.companies.first() {
        if button(top, "Continue", ButtonKind::Primary) {
            commands.push(PlayerCommand::ContinueCompany(company.file.clone()));
        }
        top += BUTTON_HEIGHT + 4.0;
        let place = company
            .place
            .as_ref()
            .map_or_else(String::new, |place| format!("{place}, "));
        let notes: [(String, Color32); 2] = [
            (
                format!("{}, {}", company.name, money_text(company.money)),
                STUDIO.text,
            ),
            (
                format!("{place}{}", time_text(company.clock_seconds)),
                STUDIO.muted,
            ),
        ];
        for (note, colour) in notes {
            let line =
                Rect::from_min_size(pos2(column.left(), top), vec2(column.width(), LINE_HEIGHT));
            show_text_within(ui, line, &note, colour);
            top += LINE_HEIGHT;
        }
        top += 8.0;
    }
    if button(top, "New company", ButtonKind::Normal) {
        commands.push(PlayerCommand::ShowLauncherPage(LauncherPage::NewCompany));
    }
    top += BUTTON_STEP;
    let load_kind = if state.companies.is_empty() {
        ButtonKind::Disabled
    } else {
        ButtonKind::Normal
    };
    if button(top, "Load company", load_kind) {
        commands.push(PlayerCommand::ShowLauncherPage(LauncherPage::Companies));
    }
    top += BUTTON_STEP + GROUP_GAP;
    if button(top, "Free drive", ButtonKind::Normal) {
        commands.push(PlayerCommand::ShowLauncherPage(LauncherPage::FreeDrive));
    }
    top += BUTTON_STEP;
    if button(top, "Options", ButtonKind::Normal) {
        commands.push(PlayerCommand::ShowScreen(Screen::Options));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_company_needs_a_name() {
        assert_eq!(name_of(Some("  ")), None);
        assert_eq!(name_of(Some(" Sud ")), Some("Sud".to_owned()));
    }
}
