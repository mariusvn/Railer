//! The saved trips, over the menu or the pause. Mockup: docs/ui-mockups/saves.html.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use egui::{
    Align, Align2, Color32, Context, CornerRadius, FontId, Id, Key, LayerId, Layout, Order, Rect,
    ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

use super::VIEW_MARGIN;
use super::next_trip::short_time;
use super::pause_menu::show_dialog;
use railer_game::game::{GameState, PlayerCommand};
use railer_play::saves::SaveSummary;
use railer_widgets::style::{DARK, heading_font, text_font};
use railer_widgets::widgets::{
    ButtonKind, FIELD_HEIGHT, FOOTER_HEIGHT, PRIMARY_BUTTON_WIDTH, WINDOW_PADDING, child_ui,
    show_button, show_focus, show_paragraph, text_width,
};

/// Inside the borders.
const WIDTH: f32 = 718.0;
const LIST_HEIGHT: f32 = 256.0;
const HEAD_HEIGHT: f32 = 28.0;
const ROW_HEIGHT: f32 = 38.0;
const NOTE_HEIGHT: f32 = 40.0;
const NOTE_PADDING_Y: f32 = 10.0;
/// Of the columns: saved, line, train, where.
const COLUMN_WIDTHS: [f32; 4] = [200.0, 170.0, 162.0, 186.0];
const CELL_PADDING: f32 = 12.0;
const AUTOMATIC_SIZE: f32 = 13.0;
const AUTOMATIC_SPACING: f32 = 8.0;
const BUTTON_PADDING: f32 = 14.0;
const BUTTON_SPACING: f32 = 8.0;

const NOTICE_DURATION: Duration = Duration::from_secs(3);
const NOTICE_HEIGHT: f32 = 44.0;
const NOTICE_PADDING: f32 = 14.0;
const NOTICE_SIZE: f32 = 18.0;
const NOTICE_DISTANCE_TO_EDGE: f32 = 16.0;

#[derive(Default)]
pub struct SavesPanel {
    /// The most recent one when missing.
    chosen: Option<PathBuf>,
    /// Delete was clicked once.
    is_deleting: bool,
}

impl SavesPanel {
    pub fn show(
        &mut self,
        context: &Context,
        state: &GameState,
        commands: &mut Vec<PlayerCommand>,
    ) {
        let saves = &state.saves;
        let index = saves
            .iter()
            .position(|save| Some(&save.file) == self.chosen.as_ref())
            .unwrap_or(0);
        let chosen = saves.get(index);
        let fault = chosen.and_then(|save| save.fault.as_deref());
        let can_resume = chosen.is_some() && fault.is_none();

        if context.input(|input| input.key_pressed(Key::Escape)) {
            commands.push(PlayerCommand::CloseSaves);
        }
        // A focused row or button takes Enter for itself.
        if can_resume
            && context.memory(|memory| memory.focused().is_none())
            && context.input(|input| input.key_pressed(Key::Enter))
            && let Some(save) = chosen
        {
            commands.push(PlayerCommand::ResumeTrip(save.file.clone()));
        }

        let size = vec2(WIDTH, LIST_HEIGHT + NOTE_HEIGHT + FOOTER_HEIGHT);
        show_dialog(context, "Saved trips", size, |ui, content| {
            let list = Rect::from_min_size(content.min, vec2(content.width(), LIST_HEIGHT));
            ui.painter()
                .rect_filled(list, CornerRadius::ZERO, DARK.field);
            ui.painter().hline(
                list.x_range(),
                list.bottom() - 0.5,
                Stroke::new(1.0, DARK.border),
            );
            self.show_list(ui, list.with_max_y(list.bottom() - 1.0), saves, index);

            let (note, color) = if let Some(fault) = fault {
                (fault, DARK.warning)
            } else if self.is_deleting {
                (
                    "Click Delete again to erase this trip for good.",
                    DARK.warning,
                )
            } else if saves.is_empty() {
                (
                    "Save from the pause menu. The game also saves by itself at each stop, and \
                     keeps the last three.",
                    DARK.muted,
                )
            } else {
                (
                    "Everything comes back as it was: the train, the other trains, the signals \
                     and the clock.",
                    DARK.muted,
                )
            };
            let position = pos2(
                content.left() + CELL_PADDING,
                list.bottom() + NOTE_PADDING_Y,
            );
            let note_width = content.width() - 2.0 * CELL_PADDING;
            show_paragraph(ui, position, note_width, note, color);

            let footer = content.with_min_y(content.bottom() - FOOTER_HEIGHT);
            ui.painter().hline(
                footer.x_range(),
                footer.top() + 0.5,
                Stroke::new(1.0, DARK.border),
            );
            let top = footer.center().y - FIELD_HEIGHT / 2.0;
            let button = |left: f32, width: f32| {
                Rect::from_min_size(pos2(left, top), vec2(width, FIELD_HEIGHT))
            };
            let width_of = |ui: &Ui, title| text_width(ui, title) + 2.0 * BUTTON_PADDING;

            let delete = button(footer.left() + WINDOW_PADDING, width_of(ui, "Delete"));
            let delete_kind = if chosen.is_some() {
                ButtonKind::Normal
            } else {
                ButtonKind::Disabled
            };
            if show_button(ui, delete, "delete save", "Delete", delete_kind, &DARK)
                && let Some(save) = chosen
            {
                if self.is_deleting {
                    commands.push(PlayerCommand::DeleteSave(save.file.clone()));
                    self.chosen = None;
                } else {
                    self.chosen = Some(save.file.clone());
                }
                self.is_deleting = !self.is_deleting;
            }

            let resume_left = footer.right() - WINDOW_PADDING - PRIMARY_BUTTON_WIDTH;
            let resume = button(resume_left, PRIMARY_BUTTON_WIDTH);
            let close_width = width_of(ui, "Close");
            let close = button(resume_left - BUTTON_SPACING - close_width, close_width);
            if show_button(ui, close, "close saves", "Close", ButtonKind::Normal, &DARK) {
                commands.push(PlayerCommand::CloseSaves);
            }
            let resume_kind = if can_resume {
                ButtonKind::Primary
            } else {
                ButtonKind::Disabled
            };
            if show_button(ui, resume, "resume save", "Resume", resume_kind, &DARK)
                && let Some(save) = chosen
            {
                commands.push(PlayerCommand::ResumeTrip(save.file.clone()));
            }
        });
    }

    fn show_list(&mut self, ui: &mut Ui, rect: Rect, saves: &[SaveSummary], chosen_index: usize) {
        let mut list_ui = child_ui(ui, rect.min, rect.size(), Layout::top_down(Align::Min));
        list_ui.set_clip_rect(rect.intersect(ui.clip_rect()));
        list_ui.spacing_mut().item_spacing = Vec2::ZERO;
        if saves.is_empty() {
            let position = rect.min + vec2(CELL_PADDING, 16.0);
            let width = rect.width() - 2.0 * CELL_PADDING;
            show_paragraph(&list_ui, position, width, "No saved trip.", DARK.muted);
            return;
        }
        ScrollArea::vertical()
            .id_salt("saves")
            .auto_shrink(false)
            .show(&mut list_ui, |ui| {
                let size = vec2(ui.available_width(), HEAD_HEIGHT);
                let (head, _) = ui.allocate_exact_size(size, Sense::hover());
                let titles = ["Saved", "Line", "Train", "Where"];
                for (cell, title) in cells(head).into_iter().zip(titles) {
                    show_cell(ui, cell, title, DARK.muted);
                }
                for (index, save) in saves.iter().enumerate() {
                    let size = vec2(ui.available_width(), ROW_HEIGHT);
                    let (row, response) = ui.allocate_exact_size(size, Sense::click());
                    let is_chosen = index == chosen_index;
                    if is_chosen {
                        ui.painter()
                            .rect_filled(row, CornerRadius::ZERO, DARK.accent);
                    } else if response.hovered() {
                        ui.painter()
                            .rect_filled(row, CornerRadius::ZERO, DARK.hover);
                    }
                    ui.painter().hline(
                        row.x_range(),
                        row.top() + 0.5,
                        Stroke::new(1.0, DARK.window),
                    );
                    show_focus(ui, row.shrink(3.0), &response, DARK.text);
                    let color = if save.fault.is_some() {
                        DARK.muted
                    } else if is_chosen {
                        Color32::WHITE
                    } else {
                        DARK.text
                    };
                    let when = date_time_text(save.saved_at);
                    let place = format!("{}, {}", save.place, short_time(save.clock_seconds));
                    let [when_cell, line_cell, train_cell, place_cell] = cells(row);
                    let when_right = show_cell(ui, when_cell, &when, color);
                    if save.is_automatic {
                        let small_color = if is_chosen { color } else { DARK.muted };
                        ui.painter_at(when_cell).text(
                            pos2(when_right + AUTOMATIC_SPACING, when_cell.center().y),
                            Align2::LEFT_CENTER,
                            "automatic",
                            FontId::proportional(AUTOMATIC_SIZE),
                            small_color,
                        );
                    }
                    show_cell(ui, line_cell, &save.line, color);
                    show_cell(ui, train_cell, &save.train, color);
                    show_cell(ui, place_cell, &place, color);
                    if response.clicked() {
                        self.chosen = Some(save.file.clone());
                        self.is_deleting = false;
                    }
                }
            });
    }
}

fn cells(row: Rect) -> [Rect; 4] {
    let mut left = row.left();
    COLUMN_WIDTHS.map(|width| {
        let cell = Rect::from_min_size(pos2(left, row.top()), vec2(width, row.height()));
        left += width;
        cell
    })
}

/// Returns the right edge of the text.
fn show_cell(ui: &Ui, cell: Rect, text: &str, color: Color32) -> f32 {
    let position = pos2(cell.left() + CELL_PADDING, cell.center().y);
    ui.painter_at(cell)
        .text(position, Align2::LEFT_CENTER, text, text_font(), color)
        .right()
}

/// Says that the trip was saved, for a moment. `bottom` is that of the 3D view. Stays above what is
/// already there. Returns where the notice is, if there is one.
pub fn show_saved_notice(
    context: &Context,
    bottom: f32,
    below: Option<Rect>,
    state: &GameState,
) -> Option<Rect> {
    state
        .saved_at
        .filter(|instant| instant.elapsed() < NOTICE_DURATION)?;
    let bottom = below.map_or(bottom - NOTICE_DISTANCE_TO_EDGE, |rect| {
        rect.top() - VIEW_MARGIN
    });
    // Over the shade of the pause menu.
    let painter = context.layer_painter(LayerId::new(Order::Tooltip, Id::unique("saved notice")));
    let font = FontId::new(NOTICE_SIZE, heading_font().family);
    let galley = painter.layout_no_wrap("Trip saved".to_owned(), font, DARK.text);
    let size = vec2(galley.size().x + 2.0 * NOTICE_PADDING, NOTICE_HEIGHT);
    let center = pos2(
        context.content_rect().center().x,
        bottom - NOTICE_HEIGHT / 2.0,
    );
    let rect = Rect::from_min_size((center - size / 2.0).round(), size.round());
    painter.rect(
        rect,
        CornerRadius::ZERO,
        DARK.window,
        Stroke::new(1.0, DARK.border),
        StrokeKind::Inside,
    );
    let position = rect.center() - galley.size() / 2.0;
    painter.galley(position, galley, DARK.text);
    Some(rect)
}

/// Such as `Today 08:30`, in local time.
pub(super) fn date_time_text(time: SystemTime) -> String {
    let now = SystemTime::now();
    let today = local_time(now).date;
    let yesterday = local_time(now - Duration::from_secs(24 * 3600)).date;
    let local = local_time(time);
    let day = day_title(local.date, today, yesterday);
    format!("{day} {:02}:{:02}", local.hour, local.minute)
}

struct LocalTime {
    /// Year, month, day.
    date: (u16, u16, u16),
    hour: u16,
    minute: u16,
}

/// Such as `Today` or `28 December`.
fn day_title(date: (u16, u16, u16), today: (u16, u16, u16), yesterday: (u16, u16, u16)) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    if date == today {
        "Today".to_owned()
    } else if date == yesterday {
        "Yesterday".to_owned()
    } else {
        let month = MONTHS
            .get(usize::from(date.1).wrapping_sub(1))
            .copied()
            .unwrap_or_default();
        format!("{} {month}", date.2)
    }
}

#[cfg(windows)]
fn local_time(time: SystemTime) -> LocalTime {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        /// Both halves of a count of 100 ns since 1601, the low one first.
        fn FileTimeToSystemTime(file_time: *const [u32; 2], system_time: *mut [u16; 8]) -> i32;
        /// Year, month, day of the week, day, hour, minute, second, millisecond. A null zone is
        /// that of the computer.
        fn SystemTimeToTzSpecificLocalTime(
            zone: *const std::ffi::c_void,
            universal: *const [u16; 8],
            local: *mut [u16; 8],
        ) -> i32;
    }

    const SECONDS_FROM_1601_TO_1970: u64 = 11_644_473_600;
    let since_1970 = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    let ticks = (since_1970.as_secs() + SECONDS_FROM_1601_TO_1970) * 10_000_000;
    let file_time = [ticks as u32, (ticks >> 32) as u32];
    let mut universal = [0; 8];
    let mut local = [0; 8];
    // SAFETY: the system reads and fills structures of these sizes, and keeps nothing.
    unsafe {
        if FileTimeToSystemTime(&file_time, &mut universal) != 0 {
            SystemTimeToTzSpecificLocalTime(std::ptr::null(), &universal, &mut local);
        }
    }
    let [year, month, _, day, hour, minute, ..] = local;
    LocalTime {
        date: (year, month, day),
        hour,
        minute,
    }
}

/// shortcut: universal time, when the game is released for another system than Windows.
#[cfg(not(windows))]
fn local_time(time: SystemTime) -> LocalTime {
    let seconds = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    // Days to a date, counted in eras of 400 years that start in March.
    let days = seconds / 86_400 + 719_468;
    let day_of_era = days % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = (month_from_march + 2) % 12 + 1;
    let year = days / 146_097 * 400 + year_of_era + u64::from(month <= 2);
    LocalTime {
        date: (year as u16, month as u16, day as u16),
        hour: (seconds / 3600 % 24) as u16,
        minute: (seconds / 60 % 60) as u16,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_named_from_today() {
        let (today, yesterday) = ((2027, 1, 1), (2026, 12, 31));
        assert_eq!(day_title(today, today, yesterday), "Today");
        assert_eq!(day_title(yesterday, today, yesterday), "Yesterday");
        assert_eq!(day_title((2026, 12, 28), today, yesterday), "28 December");
    }
}
