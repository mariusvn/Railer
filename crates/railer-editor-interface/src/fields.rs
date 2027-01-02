//! Buttons with their key, headers of panels, and the rows of a panel of properties.

use egui::text::CCursorRange;
use egui::text_edit::TextEditState;
use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, Id, Key, Layout, Margin, PointerButton, Pos2,
    Rect, Response, Sense, Slider, Stroke, StrokeKind, TextEdit, Ui, Vec2, pos2, vec2,
};

use railer_widgets::style::{DARK, heading_font, text_font};
use railer_widgets::widgets::{
    ButtonKind, FIELD_HEIGHT, PRIMARY_BUTTON_WIDTH, allocate_row, child_ui, show_button,
    show_checkbox, show_choice, show_focus, show_paragraph, show_slider, show_text, show_text_in,
    show_text_within, text_width,
};

pub const PANEL_HEADER_HEIGHT: f32 = 29.0;
const BUTTON_PADDING: f32 = 10.0;
const KEY_SPACING: f32 = 6.0;

const LABEL_WIDTH: f32 = 104.0;
const VALUE_LEFT: f32 = 114.0;
const NUMBER_WIDTH: f32 = 84.0;
const PAIR_WIDTH: f32 = 62.0;
const TEXT_HEIGHT: f32 = 20.0;
const PERCENT_WIDTH: f32 = 42.0;
const CHECK_HEIGHT: f32 = 24.0;
const SWATCH_SIZE: f32 = 18.0;
const SMALL_SWATCH_SIZE: f32 = 10.0;
/// From the right edge of a row to its note, before the value.
const NOTE_RIGHT: f32 = 66.0;
const ROW_SPACING: f32 = 4.0;
/// From the right edge of a table to that of its column of values.
const TABLE_VALUE_RIGHT: f32 = 76.0;
/// Of the name of an element, after its place.
const LINK_LEFT: f32 = 62.0;

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum KeyButtonLook {
    Normal,
    Pressed,
    /// Of the chosen mode.
    Active,
    Disabled,
}

impl KeyButtonLook {
    pub fn pressed_if(is_pressed: bool) -> Self {
        if is_pressed {
            Self::Pressed
        } else {
            Self::Normal
        }
    }

    pub fn enabled_if(is_enabled: bool) -> Self {
        if is_enabled {
            Self::Normal
        } else {
            Self::Disabled
        }
    }
}

pub fn key_button_width(ui: &Ui, text: &str, key: &str) -> f32 {
    let key_width = if key.is_empty() {
        0.0
    } else {
        KEY_SPACING + text_width(ui, key)
    };
    2.0 * BUTTON_PADDING + text_width(ui, text) + key_width
}

/// The text and the key tell it apart from the other buttons.
pub fn show_key_button(
    ui: &Ui,
    left_top: Pos2,
    text: &str,
    key: &str,
    look: KeyButtonLook,
) -> Response {
    let size = vec2(key_button_width(ui, text, key), FIELD_HEIGHT);
    let rect = Rect::from_min_size(left_top, size);
    let sense = if look == KeyButtonLook::Disabled {
        Sense::hover()
    } else {
        Sense::click()
    };
    let response = ui.interact(rect, ui.make_persistent_id((text, key)), sense);
    let hovered_fill = if response.hovered() {
        DARK.hover
    } else {
        DARK.field
    };
    let (fill, border, text_colour, key_colour) = match look {
        KeyButtonLook::Normal => (hovered_fill, DARK.border, DARK.text, DARK.muted),
        KeyButtonLook::Pressed => (DARK.hover, DARK.text, DARK.text, DARK.muted),
        KeyButtonLook::Active => (DARK.accent, DARK.accent, DARK.on_accent, DARK.on_accent),
        KeyButtonLook::Disabled => (Color32::TRANSPARENT, DARK.border, DARK.muted, DARK.muted),
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(2),
        fill,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    show_focus(ui, rect, &response, DARK.accent);
    let position = rect.left_center() + vec2(BUTTON_PADDING, 0.0);
    let text_rect = show_text(ui, position, Align2::LEFT_CENTER, text, text_colour);
    let position = pos2(text_rect.right() + KEY_SPACING, position.y);
    show_text(ui, position, Align2::LEFT_CENTER, key, key_colour);
    response
}

/// The bar of a panel, with its bottom line, for a panel that cannot be closed by itself.
pub fn show_panel_title(ui: &Ui, panel: Rect, title: &str) -> Rect {
    let rect = Rect::from_min_size(panel.min, vec2(panel.width(), PANEL_HEADER_HEIGHT));
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::ZERO, DARK.caption);
    painter.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, DARK.border),
    );
    show_text_in(
        ui,
        pos2(rect.left() + 10.0, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        heading_font(),
        DARK.text,
    );
    rect
}

/// Returns true when the cross is clicked.
pub fn show_panel_header(ui: &Ui, panel: Rect, title: &str) -> bool {
    let rect = show_panel_title(ui, panel, title);
    let cross = Rect::from_min_size(
        rect.right_top() - vec2(FIELD_HEIGHT, 0.0),
        Vec2::splat(FIELD_HEIGHT),
    );
    let name = format!("close {title}");
    show_button(ui, cross, &name, "×", ButtonKind::Bare, &DARK)
}

/// What is typed in a field, until it is accepted or given up.
pub struct FieldEdit {
    id: Id,
    text: String,
}

#[derive(Clone, Copy)]
pub struct FieldLook {
    pub is_number: bool,
    pub is_enabled: bool,
}

/// Returns what was typed, with Enter or by leaving the field. Escape gives it up.
pub fn show_text_field(
    ui: &mut Ui,
    rect: Rect,
    name: &str,
    value: &str,
    look: FieldLook,
    edit: &mut Option<FieldEdit>,
) -> Option<String> {
    let id = ui.make_persistent_id(name);
    let edited_text = edit.take_if(|edit| edit.id == id).map(|edit| edit.text);
    let is_edited = edited_text.is_some();
    let mut text = edited_text.unwrap_or_else(|| value.to_owned());

    let mut field_ui = child_ui(ui, rect.min, rect.size(), Layout::default());
    if !look.is_enabled {
        field_ui.disable();
    }
    let align = if look.is_number {
        Align2::RIGHT_CENTER
    } else {
        Align2::LEFT_CENTER
    };
    let field = TextEdit::singleline(&mut text)
        .id(id)
        .margin(Margin::symmetric(8, 2))
        .align(align)
        .min_size(rect.size());
    let response = field_ui.place(rect, field);
    if response.has_focus() {
        *edit = Some(FieldEdit { id, text });
        return None;
    }
    let is_given_up = ui.input(|input| input.key_pressed(Key::Escape));
    (is_edited && response.lost_focus() && !is_given_up && text != value).then_some(text)
}

/// Accepts the separators that the interface writes.
pub fn parse_number(text: &str) -> Option<f64> {
    let number: f64 = text.replace([',', ' '], "").parse().ok()?;
    number.is_finite().then_some(number)
}

/// A number field that can also be dragged sideways, as in Unity. A click types in it.
pub fn show_number_field(
    ui: &mut Ui,
    rect: Rect,
    name: &str,
    value: &str,
    unit: &str,
    is_enabled: bool,
    edit: &mut Option<FieldEdit>,
) -> Option<f64> {
    let look = FieldLook {
        is_number: true,
        is_enabled,
    };
    let typed =
        show_text_field(ui, rect, name, value, look, edit).and_then(|text| parse_number(&text));
    let id = ui.make_persistent_id(name);
    let Some(current) = parse_number(value) else {
        return typed;
    };
    if !is_enabled || ui.memory(|memory| memory.has_focus(id)) {
        return typed;
    }

    // Over the field, so that it gets the pointer. Not focusable: Tab goes to the field itself.
    let response = ui
        .interact(rect, id.with("drag"), Sense::CLICK | Sense::DRAG)
        .on_hover_and_drag_cursor(CursorIcon::ResizeHorizontal);
    if response.clicked() {
        let mut state = TextEditState::load(ui.ctx(), id).unwrap_or_default();
        let everything = CCursorRange::select_all_str(value);
        state.cursor.set_char_range(Some(everything));
        state.store(ui.ctx(), id);
        ui.memory_mut(|memory| memory.request_focus(id));
    }
    if !response.dragged_by(PointerButton::Primary) {
        // What is typed elsewhere is accepted before the drag, and the keys work again after it.
        if response.is_pointer_button_down_on() {
            ui.memory_mut(|memory| {
                if let Some(focused) = memory.focused() {
                    memory.surrender_focus(focused);
                }
            });
        }
        return typed;
    }

    ui.data_mut(|data| data.insert_temp(dragged_number_mark(), true));
    let is_started = response.drag_started_by(PointerButton::Primary);
    let mut drag = ui
        .data(|data| data.get_temp::<NumberDrag>(response.id))
        .filter(|_| !is_started)
        .unwrap_or_else(|| NumberDrag::new(current, value, unit));
    let movement = response.drag_delta().x;
    let modifiers = ui.input(|input| input.modifiers);
    drag.add(f64::from(movement), modifiers.shift, modifiers.alt);
    let number = drag.number(modifiers.alt);
    // Not `current`, which the field can round.
    let is_changed = movement != 0.0 && number != drag.last;
    if is_changed {
        drag.last = number;
    }
    ui.data_mut(|data| data.insert_temp(response.id, drag));
    typed.or_else(|| is_changed.then_some(number))
}

fn dragged_number_mark() -> Id {
    Id::unique("dragged number")
}

/// Whether a number was dragged since the last call.
pub fn take_dragged_number(ui: &Ui) -> bool {
    ui.data_mut(|data| data.remove_temp::<bool>(dragged_number_mark()))
        .is_some()
}

#[derive(Clone, Copy)]
struct NumberDrag {
    start: f64,
    /// What the last change gave.
    last: f64,
    offset: f64,
    /// For one point of movement.
    step: f64,
    decimals: i32,
    is_metres: bool,
}

impl NumberDrag {
    fn new(start: f64, value: &str, unit: &str) -> Self {
        let decimals = value
            .split_once('.')
            .map_or(0, |(_, decimals)| decimals.len() as i32);
        // Also "m, left" and "m, right".
        let is_metres = unit.split(',').next() == Some("m");
        let step = if decimals >= 2 {
            10f64.powi(-decimals)
        } else if is_metres {
            0.1
        } else {
            start.abs().sqrt().max(1.0) * 0.03
        };
        Self {
            start,
            last: start,
            offset: 0.0,
            step,
            decimals,
            is_metres,
        }
    }

    fn add(&mut self, movement: f64, is_fast: bool, is_slow: bool) {
        let fast = if is_fast { 10.0 } else { 1.0 };
        let slow = if is_slow { 0.1 } else { 1.0 };
        self.offset += movement * self.step * fast * slow;
    }

    fn number(&self, is_slow: bool) -> f64 {
        let decimals = if self.decimals == 0 && self.is_metres {
            1
        } else {
            self.decimals
        };
        let scale = 10f64.powi(decimals + i32::from(is_slow && self.is_metres));
        ((self.start + self.offset) * scale).round() / scale
    }
}

/// One line of the comparison with the sources.
pub struct SourceRow {
    pub source: String,
    pub value: String,
    pub deviation: String,
    pub is_too_far: bool,
}

/// Rows with a name on the left and a value on the right, from top to bottom.
pub struct Fields<'a> {
    pub ui: &'a mut Ui,
    pub edit: &'a mut Option<FieldEdit>,
}

impl Fields<'_> {
    /// Returns the place of the value.
    fn show_row(&mut self, name: &str, height: f32) -> Rect {
        let row = allocate_row(self.ui, height + ROW_SPACING);
        let row = row.with_max_y(row.bottom() - ROW_SPACING);
        let label = row.with_max_x(row.left() + LABEL_WIDTH);
        show_text(
            self.ui,
            label.left_center(),
            Align2::LEFT_CENTER,
            name,
            DARK.muted,
        );
        row.with_min_x(row.left() + VALUE_LEFT)
    }

    pub fn show_value(&mut self, name: &str, value: &str) {
        self.show_coloured_value(name, value, DARK.text);
    }

    pub fn show_coloured_value(&mut self, name: &str, value: &str, colour: Color32) {
        let width = self.ui.available_width() - VALUE_LEFT;
        let galley = self
            .ui
            .painter()
            .layout(value.to_owned(), text_font(), colour, width);
        let rect = self.show_row(name, galley.size().y.max(TEXT_HEIGHT));
        let top = rect.center().y - galley.size().y / 2.0;
        self.ui
            .painter()
            .galley(pos2(rect.left(), top), galley, colour);
    }

    /// Two numbers on one row: both ends, or the left and the right.
    pub fn change_pair(&mut self, name: &str, values: [&mut f64; 2], unit: &str, decimals: usize) {
        let row = self.show_row(name, FIELD_HEIGHT);
        let half = row.width() / 2.0;
        for (index, value) in values.into_iter().enumerate() {
            let cell = row.with_min_x(row.left() + half * index as f32);
            let field = Rect::from_min_size(cell.min, vec2(PAIR_WIDTH, FIELD_HEIGHT));
            let position = field.right_center() + vec2(KEY_SPACING, 0.0);
            show_text(self.ui, position, Align2::LEFT_CENTER, unit, DARK.text);
            let id = format!("{name} {index}");
            let text = format!("{value:.decimals$}");
            if let Some(number) =
                show_number_field(self.ui, field, &id, &text, unit, true, self.edit)
            {
                *value = number;
            }
        }
    }

    /// `unit` follows the field. Returns the new number.
    pub fn show_number(
        &mut self,
        name: &str,
        value: &str,
        unit: &str,
        is_enabled: bool,
    ) -> Option<f64> {
        let field = self.show_number_row(name, unit);
        show_number_field(self.ui, field, name, value, unit, is_enabled, self.edit)
    }

    /// For a change that cannot follow a drag.
    pub fn show_typed_number(&mut self, name: &str, value: &str) -> Option<f64> {
        let field = self.show_number_row(name, "");
        let look = FieldLook {
            is_number: true,
            is_enabled: true,
        };
        show_text_field(self.ui, field, name, value, look, self.edit)
            .and_then(|text| parse_number(&text))
    }

    /// Returns the place of the field.
    fn show_number_row(&mut self, name: &str, unit: &str) -> Rect {
        let rect = self.show_row(name, FIELD_HEIGHT);
        let field = Rect::from_min_size(rect.min, vec2(NUMBER_WIDTH, FIELD_HEIGHT));
        let position = field.right_center() + vec2(KEY_SPACING, 0.0);
        show_text(self.ui, position, Align2::LEFT_CENTER, unit, DARK.text);
        field
    }

    pub fn show_name(&mut self, name: &str, value: &str, is_enabled: bool) -> Option<String> {
        let rect = self.show_row(name, FIELD_HEIGHT);
        let look = FieldLook {
            is_number: false,
            is_enabled,
        };
        show_text_field(self.ui, rect, name, value, look, self.edit)
    }

    pub fn show_choice(
        &mut self,
        name: &str,
        selected: &str,
        options: &[&str],
        is_enabled: bool,
    ) -> Option<usize> {
        let rect = self.show_row(name, FIELD_HEIGHT);
        show_choice(self.ui, rect, name, selected, options, |_| is_enabled)
    }

    /// A slider from 0 to 100. Returns the new value once it is released, so that a drag is a single
    /// change.
    pub fn show_percent(&mut self, name: &str, value: u8) -> Option<u8> {
        let rect = self.show_row(name, FIELD_HEIGHT);
        let id = self.ui.make_persistent_id(name);
        let dragged = self.ui.data(|data| data.get_temp::<u8>(id));
        let mut percent = dragged.unwrap_or(value);
        let width = rect.width() - PERCENT_WIDTH - KEY_SPACING;
        let slider_rect = Rect::from_min_size(rect.min + vec2(0.0, 4.0), vec2(width, TEXT_HEIGHT));
        let slider = Slider::new(&mut percent, 0..=100);
        let is_changed = show_slider(self.ui, slider_rect, slider, true, &DARK);
        let text = format!("{percent} %");
        show_text(
            self.ui,
            rect.right_center(),
            Align2::RIGHT_CENTER,
            &text,
            DARK.text,
        );
        if self.ui.input(|input| input.pointer.primary_down()) {
            if is_changed {
                self.ui.data_mut(|data| data.insert_temp(id, percent));
            }
            return None;
        }
        self.ui.data_mut(|data| data.remove::<u8>(id));
        (percent != value).then_some(percent)
    }

    /// A checkbox on a whole row, with a count on the right. Returns the new state.
    pub fn show_check(&mut self, title: &str, is_checked: bool, count: &str) -> Option<bool> {
        let row = allocate_row(self.ui, CHECK_HEIGHT);
        let layout = Layout::left_to_right(Align::Center);
        let mut box_ui = child_ui(self.ui, row.min, row.size(), layout);
        let mut new_checked = is_checked;
        let is_changed = box_ui
            .push_id(title, |ui| {
                show_checkbox(ui, &mut new_checked, title, &DARK).changed()
            })
            .inner;
        show_text(
            self.ui,
            row.right_center(),
            Align2::RIGHT_CENTER,
            count,
            DARK.muted,
        );
        is_changed.then_some(new_checked)
    }

    /// A choice with the colour of what is chosen before it.
    pub fn show_colour_choice(
        &mut self,
        name: &str,
        colour: Color32,
        selected: &str,
        options: &[&str],
    ) -> Option<usize> {
        let rect = self.show_row(name, FIELD_HEIGHT);
        let swatch = Rect::from_min_size(rect.min + vec2(0.0, 5.0), Vec2::splat(SWATCH_SIZE));
        self.ui
            .painter()
            .rect_filled(swatch, CornerRadius::ZERO, colour);
        let rest = rect.with_min_x(swatch.right() + KEY_SPACING);
        show_choice(self.ui, rest, name, selected, options, |_| true)
    }

    pub fn show_note(&mut self, text: &str, colour: Color32) {
        self.show_text_below(text, colour, 6.0);
    }

    pub fn show_line(&mut self, text: &str, colour: Color32) {
        self.show_text_below(text, colour, 0.0);
    }

    fn show_text_below(&mut self, text: &str, colour: Color32, margin: f32) {
        let top_left = self.ui.cursor().min + vec2(0.0, margin);
        let width = self.ui.available_width();
        let bottom = show_paragraph(self.ui, top_left, width, text, colour);
        allocate_row(self.ui, bottom - top_left.y + margin);
    }

    pub fn show_heading(&mut self, text: &str) {
        let row = allocate_row(self.ui, TEXT_HEIGHT + ROW_SPACING);
        show_text_in(
            self.ui,
            row.left_top(),
            Align2::LEFT_TOP,
            text,
            heading_font(),
            DARK.text,
        );
    }

    /// A place and an element, which can be clicked.
    pub fn show_link(&mut self, place: &str, text: &str) -> bool {
        let size = vec2(self.ui.available_width(), TEXT_HEIGHT + 8.0);
        let (row, response) = self.ui.allocate_exact_size(size, Sense::click());
        if response.hovered() {
            self.ui
                .painter()
                .rect_filled(row, CornerRadius::ZERO, DARK.hover);
        }
        show_text_within(self.ui, row, place, DARK.text);
        let text_rect = row.with_min_x(row.left() + LINK_LEFT);
        show_text_within(self.ui, text_rect, text, DARK.text);
        response.clicked()
    }

    /// What a colour stands for, with a note and a value on the right. Can be clicked.
    pub fn show_coloured_row(
        &mut self,
        colour: Color32,
        text: &str,
        note: &str,
        value: &str,
    ) -> bool {
        let size = vec2(self.ui.available_width(), TEXT_HEIGHT + 4.0);
        let (row, response) = self.ui.allocate_exact_size(size, Sense::click());
        if response.hovered() {
            self.ui
                .painter()
                .rect_filled(row, CornerRadius::ZERO, DARK.hover);
        }
        let middle = row.left_center() + vec2(SMALL_SWATCH_SIZE / 2.0, 0.0);
        let swatch = Rect::from_center_size(middle, Vec2::splat(SMALL_SWATCH_SIZE));
        self.ui
            .painter()
            .rect_filled(swatch, CornerRadius::ZERO, colour);
        let value_rect = show_text(
            self.ui,
            row.right_center(),
            Align2::RIGHT_CENTER,
            value,
            DARK.text,
        );
        let note_left = row.right() - NOTE_RIGHT - text_width(self.ui, note);
        show_text(
            self.ui,
            pos2(note_left.min(value_rect.left()), row.center().y),
            Align2::LEFT_CENTER,
            note,
            DARK.muted,
        );
        let text_rect = row
            .with_min_x(swatch.right() + SMALL_SWATCH_SIZE)
            .with_max_x(note_left - KEY_SPACING);
        show_text_within(self.ui, text_rect, text, DARK.text);
        response.clicked()
    }

    /// Between two sections.
    pub fn show_rule(&mut self) {
        let row = allocate_row(self.ui, 15.0);
        self.ui.painter().hline(
            row.x_range(),
            row.top() + 6.5,
            Stroke::new(1.0, DARK.border),
        );
    }

    /// Side by side, on several lines when needed. Returns the one just clicked.
    pub fn show_buttons(&mut self, buttons: &[(&str, ButtonKind)]) -> Option<usize> {
        let width = self.ui.available_width();
        let mut places = Vec::with_capacity(buttons.len());
        let (mut left, mut top) = (0.0, 6.0);
        for (text, kind) in buttons {
            let least_width = if *kind == ButtonKind::Primary {
                PRIMARY_BUTTON_WIDTH
            } else {
                0.0
            };
            let button_width =
                (text_width(self.ui, text) + 2.0 * BUTTON_PADDING + 4.0).max(least_width);
            if left > 0.0 && left + button_width > width {
                (left, top) = (0.0, top + FIELD_HEIGHT + 6.0);
            }
            places.push((vec2(left, top), button_width));
            left += button_width + 6.0;
        }
        let area = allocate_row(self.ui, top + FIELD_HEIGHT);
        let mut clicked = None;
        for (index, ((text, kind), (offset, button_width))) in
            buttons.iter().zip(places).enumerate()
        {
            let rect = Rect::from_min_size(area.min + offset, vec2(button_width, FIELD_HEIGHT));
            if show_button(self.ui, rect, text, text, *kind, &DARK) {
                clicked = Some(index);
            }
        }
        clicked
    }

    pub fn show_sources(&mut self, rows: &[SourceRow]) {
        self.show_heading("Deviation from the sources");
        let header = allocate_row(self.ui, TEXT_HEIGHT + 6.0);
        self.show_source_values(header, "Value", "Deviation", [DARK.muted; 2]);
        show_text(
            self.ui,
            header.left_center(),
            Align2::LEFT_CENTER,
            "Source",
            DARK.muted,
        );
        for row in rows {
            let value_width = text_width(self.ui, &row.value);
            let width =
                self.ui.available_width() - TABLE_VALUE_RIGHT - value_width - BUTTON_PADDING;
            let galley =
                self.ui
                    .painter()
                    .layout(row.source.clone(), text_font(), DARK.text, width);
            let rect = allocate_row(self.ui, galley.size().y.max(TEXT_HEIGHT) + 6.0);
            let top = rect.center().y - galley.size().y / 2.0;
            self.ui
                .painter()
                .galley(pos2(rect.left(), top), galley, DARK.text);
            let deviation_colour = if row.is_too_far {
                DARK.warning
            } else {
                DARK.text
            };
            self.show_source_values(
                rect,
                &row.value,
                &row.deviation,
                [DARK.text, deviation_colour],
            );
        }
    }

    fn show_source_values(&self, row: Rect, value: &str, deviation: &str, colours: [Color32; 2]) {
        let right = row.right_center();
        for (position, text, colour) in [
            (right - vec2(TABLE_VALUE_RIGHT, 0.0), value, colours[0]),
            (right, deviation, colours[1]),
        ] {
            show_text(self.ui, position, Align2::RIGHT_CENTER, text, colour);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::NumberDrag;

    #[test]
    fn a_dragged_number_follows_the_pointer() {
        let mut drag = NumberDrag::new(2.0, "2", "m");
        drag.add(3.0, false, false);
        assert_eq!(drag.number(false), 2.3);
        drag.add(-1.0, true, false);
        assert_eq!(drag.number(false), 1.3);
        drag.add(1.0, false, true);
        assert_eq!(drag.number(true), 1.31);

        let mut drag = NumberDrag::new(123.456, "123.456", "");
        drag.add(-6.0, false, false);
        assert_eq!(drag.number(false), 123.45);

        let mut drag = NumberDrag::new(100.0, "100", "km/h");
        drag.add(10.0, false, false);
        assert_eq!(drag.number(false), 103.0);
    }
}
