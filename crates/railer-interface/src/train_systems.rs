//! The systems of one vehicle, built from what it declares, opened with F5. Mockup:
//! docs/ui-mockups/train-systems.html.

use egui::{
    Align2, Color32, Context, CornerRadius, Pos2, Rect, Response, Sense, Slider, Stroke,
    StrokeKind, Ui, pos2, vec2,
};
use railer_sim::train::Train;
use railer_train::names::controls as control_names;
use railer_train::{CabLamp, ControlDeclaration, ControlKind, Value, ValueDeclaration, ValueKind};

use super::VIEW_MARGIN;
use super::tool_panel::show_tool_panel;
use railer_game::cab::without_negative_zero;
use railer_game::game::{GameState, PlayerCommand};
use railer_play::simulation::{Simulation, is_common_cab_control};
use railer_widgets::style::{DARK, heading_font, text_font};
use railer_widgets::widgets::{
    allocate_row, show_choice, show_focus, show_slider, show_text, show_text_in, show_text_within,
};

const WIDTH: f32 = 980.0;
const ROW_HEIGHT: f32 = 26.0;
/// Above the heading of a group.
const HEADING_SPACE: f32 = 8.0;
const SUMMARY_HEIGHT: f32 = 31.0;
const COLUMN_PADDING: f32 = 10.0;
const COLUMN_BOTTOM: f32 = 8.0;
const FED_BY_WIDTH: f32 = 100.0;
const VALUE_WIDTH: f32 = 62.0;
const CONTROL_WIDTH: f32 = 92.0;
const CONTROL_HEIGHT: f32 = 22.0;
const SPACING: f32 = 8.0;
const LAMP_RADIUS: f32 = 5.5;
const VEHICLE_CHOICE_WIDTH: f32 = 220.0;

struct Row {
    title: String,
    /// Empty when nothing feeds it.
    fed_by: String,
    control: Option<usize>,
    value: Option<usize>,
}

struct Group {
    title: String,
    rows: Vec<Row>,
}

/// Built once for a vehicle of a train. The values are read at each frame.
struct PanelRows {
    train_number: u16,
    vehicle: usize,
    groups: Vec<Group>,
    left_group_count: usize,
}

#[derive(Default)]
pub struct TrainSystemsPanel {
    rows: Option<PanelRows>,
    vehicle: usize,
    train_number: u16,
    /// The button that the mouse holds down, as vehicle and control: now, and as the game knows it.
    pressed_button: Option<(usize, usize)>,
    held_button: Option<(usize, usize)>,
}

impl TrainSystemsPanel {
    /// Before each frame, also those that do not show the panel: its buttons are then let go.
    pub fn begin_frame(&mut self, simulation: &Simulation) {
        self.pressed_button = None;
        if self.train_number != simulation.placed_train_count() {
            self.train_number = simulation.placed_train_count();
            self.vehicle = 0;
            self.held_button = None;
        }
    }

    pub fn push_button_commands(&mut self, commands: &mut Vec<PlayerCommand>) {
        if self.pressed_button == self.held_button {
            return;
        }
        for (button, position) in [(self.held_button, 0.0), (self.pressed_button, 1.0)] {
            if let Some((vehicle, control)) = button {
                commands.push(PlayerCommand::MoveControl {
                    vehicle,
                    control,
                    position,
                });
            }
        }
        self.held_button = self.pressed_button;
    }

    /// Returns false when the player closed the panel.
    pub fn show(
        &mut self,
        context: &Context,
        top_right: Pos2,
        largest_height: f32,
        state: &GameState,
        commands: &mut Vec<PlayerCommand>,
    ) -> bool {
        let simulation = &state.simulation;
        let Some(train) = simulation.player_train() else {
            return true;
        };
        let has_controls = |index: usize| {
            train
                .vehicles
                .get(index)
                .is_some_and(|vehicle| !vehicle.systems.declaration().controls.is_empty())
        };
        let is_operable = &has_controls;
        let operable = move || (0..train.vehicles.len()).filter(move |index| is_operable(*index));
        if !has_controls(self.vehicle) {
            self.vehicle = operable().next().unwrap_or(0);
        }
        let vehicle = self.vehicle;
        let train_number = self.train_number;
        if !self
            .rows
            .as_ref()
            .is_some_and(|rows| rows.train_number == train_number && rows.vehicle == vehicle)
        {
            let declaration = train.vehicles[vehicle].systems.declaration();
            let groups = build_groups(&declaration.controls, &declaration.values);
            self.rows = Some(PanelRows {
                train_number,
                vehicle,
                left_group_count: left_group_count(&groups),
                groups,
            });
        }
        let Some(rows) = &self.rows else {
            return true;
        };

        let screen = context.content_rect();
        let width = WIDTH.min(screen.width() - 2.0 * VIEW_MARGIN);
        let right = top_right.x.max(screen.left() + VIEW_MARGIN + width);
        let name = simulation.vehicle_names().nth(vehicle).unwrap_or_default();
        let title = format!("Train systems, {name}");
        let chosen_vehicle = &mut self.vehicle;
        let pressed_button = &mut self.pressed_button;
        show_tool_panel(
            context,
            &title,
            width,
            pos2(right, top_right.y),
            largest_height,
            |ui, header| {
                if operable().nth(1).is_none() {
                    return;
                }
                let names: Vec<&str> = simulation.vehicle_names().collect();
                let indices: Vec<usize> = operable().collect();
                let titles: Vec<String> = indices
                    .iter()
                    .map(|&index| {
                        let name = names.get(index).copied().unwrap_or_default();
                        format!("{}, {name}", index + 1)
                    })
                    .collect();
                let options: Vec<&str> = titles.iter().map(String::as_str).collect();
                let selected = indices
                    .iter()
                    .position(|&index| index == vehicle)
                    .map_or("", |place| options[place]);
                let rect = Rect::from_min_max(
                    pos2(header.right() - VEHICLE_CHOICE_WIDTH, header.top() + 2.0),
                    pos2(header.right(), header.bottom() - 2.0),
                );
                let chosen = show_choice(ui, rect, "vehicle", selected, &options, |_| true);
                if let Some(place) = chosen {
                    *chosen_vehicle = indices[place];
                }
            },
            |ui| {
                show_summary(ui, rows, simulation, train);
                show_columns(ui, rows, simulation, train, pressed_button, commands);
            },
        )
    }
}

/// Groups in the order they first appear among controls then values. A control and a value with the
/// same group and title share a row. The driving controls of the cab only show beside a value.
fn build_groups(controls: &[ControlDeclaration], values: &[ValueDeclaration]) -> Vec<Group> {
    let mut groups = Vec::new();
    for (index, control) in controls.iter().enumerate() {
        let is_free = |row: &Row| row.control.is_none();
        let (group, title, fed_by) = (&control.group, &control.title, &control.fed_by);
        row_of(&mut groups, group, title, fed_by, is_free).control = Some(index);
    }
    for (index, value) in values.iter().enumerate() {
        let is_free = |row: &Row| row.value.is_none();
        let (group, title, fed_by) = (&value.group, &value.title, &value.fed_by);
        row_of(&mut groups, group, title, fed_by, is_free).value = Some(index);
    }
    for group in &mut groups {
        group.rows.retain(|row| {
            row.value.is_some()
                || row
                    .control
                    .is_none_or(|control| !is_common_cab_control(&controls[control].name))
        });
    }
    groups.retain(|group| !group.rows.is_empty());
    groups
}

fn row_of<'a>(
    groups: &'a mut Vec<Group>,
    group_title: &str,
    title: &str,
    fed_by: &str,
    is_free: impl Fn(&Row) -> bool,
) -> &'a mut Row {
    let group_index = groups
        .iter()
        .position(|group| group.title == group_title)
        .unwrap_or_else(|| {
            groups.push(Group {
                title: group_title.to_owned(),
                rows: Vec::new(),
            });
            groups.len() - 1
        });
    let rows = &mut groups[group_index].rows;
    let row_index = rows
        .iter()
        .position(|row| row.title == title && is_free(row))
        .unwrap_or_else(|| {
            rows.push(Row {
                title: title.to_owned(),
                fed_by: String::new(),
                control: None,
                value: None,
            });
            rows.len() - 1
        });
    let row = &mut rows[row_index];
    if row.fed_by.is_empty() {
        row.fed_by = fed_by.to_owned();
    }
    row
}

fn column_height(groups: &[Group]) -> f32 {
    let rows: usize = groups.iter().map(|group| group.rows.len() + 1).sum();
    rows as f32 * ROW_HEIGHT + groups.len() as f32 * HEADING_SPACE + COLUMN_BOTTOM
}

/// How many groups go to the left column, so that the taller of the two is as short as it can be.
fn left_group_count(groups: &[Group]) -> usize {
    let taller =
        |count: usize| column_height(&groups[..count]).max(column_height(&groups[count..]));
    (0..=groups.len())
        .min_by(|&first, &second| taller(first).total_cmp(&taller(second)))
        .unwrap_or(0)
}

fn show_summary(ui: &mut Ui, rows: &PanelRows, simulation: &Simulation, train: &Train) {
    let row = allocate_row(ui, SUMMARY_HEIGHT);
    ui.painter().hline(
        row.x_range(),
        row.top() + 0.5,
        Stroke::new(1.0, DARK.border),
    );
    let tripped: Vec<String> = rows
        .groups
        .iter()
        .flat_map(|group| group.rows.iter().map(move |row| (group, row)))
        .filter(|(_, row)| {
            row.control
                .is_some_and(|control| simulation.is_tripped(rows.vehicle, control))
        })
        .map(|(group, row)| format!("{} ({})", row.title, group.title))
        .collect();
    let failure = train
        .vehicles
        .get(rows.vehicle)
        .and_then(|vehicle| vehicle.systems.failure());
    let (text, color) = if !tripped.is_empty() {
        (format!("Tripped: {}.", tripped.join(", ")), DARK.danger)
    } else if let Some(failure) = failure {
        (format!("Simulation stopped: {failure}"), DARK.danger)
    } else {
        ("No breaker tripped.".to_owned(), DARK.text)
    };
    let text_rect = row.shrink2(vec2(COLUMN_PADDING, 0.0));
    show_text_within(ui, text_rect.translate(vec2(0.0, 0.5)), &text, color);
}

fn show_columns(
    ui: &mut Ui,
    rows: &PanelRows,
    simulation: &Simulation,
    train: &Train,
    pressed_button: &mut Option<(usize, usize)>,
    commands: &mut Vec<PlayerCommand>,
) {
    let (left, right) = rows.groups.split_at(rows.left_group_count);
    let height = column_height(left).max(column_height(right));
    let block = allocate_row(ui, height + 1.0);
    let border = Stroke::new(1.0, DARK.border);
    ui.painter()
        .hline(block.x_range(), block.top() + 0.5, border);
    let column_width = (block.width() - 1.0) / 2.0;
    ui.painter().vline(
        block.left() + column_width + 0.5,
        block.top()..=block.bottom(),
        border,
    );
    for (groups, column_left) in [
        (left, block.left()),
        (right, block.left() + column_width + 1.0),
    ] {
        let mut top = block.top() + 1.0;
        for group in groups {
            top += HEADING_SPACE;
            let heading = Rect::from_min_size(
                pos2(column_left + COLUMN_PADDING, top),
                vec2(column_width - 2.0 * COLUMN_PADDING, ROW_HEIGHT),
            );
            show_heading(ui, heading, &group.title);
            top += ROW_HEIGHT;
            for row in &group.rows {
                let rect = heading.translate(vec2(0.0, top - heading.top()));
                let is_tripped = row
                    .control
                    .is_some_and(|control| simulation.is_tripped(rows.vehicle, control));
                show_name(ui, rect, row, is_tripped);
                let Some(vehicle) = train.vehicles.get(rows.vehicle) else {
                    return;
                };
                let systems = &vehicle.systems;
                let declaration = systems.declaration();
                if let Some(value) = row.value {
                    let kind = &declaration.values[value].kind;
                    show_value(ui, rect, systems.read(value), kind);
                }
                if let Some(control) = row.control {
                    let control_rect = Rect::from_min_size(
                        pos2(
                            rect.right() - CONTROL_WIDTH,
                            rect.center().y - CONTROL_HEIGHT / 2.0,
                        ),
                        vec2(CONTROL_WIDTH, CONTROL_HEIGHT),
                    );
                    let new_position = show_control(
                        ui,
                        control_rect,
                        (rows.vehicle, control),
                        &declaration.controls[control],
                        systems.position(control),
                        is_tripped,
                        pressed_button,
                    );
                    if let Some(position) = new_position {
                        commands.push(PlayerCommand::MoveControl {
                            vehicle: rows.vehicle,
                            control,
                            position,
                        });
                    }
                }
                top += ROW_HEIGHT;
            }
        }
    }
}

fn value_right(row: Rect) -> f32 {
    row.right() - CONTROL_WIDTH - SPACING
}

fn fed_by_left(row: Rect) -> f32 {
    value_right(row) - VALUE_WIDTH - SPACING - FED_BY_WIDTH
}

fn show_heading(ui: &Ui, row: Rect, title: &str) {
    let left = row.left_center();
    show_text_in(
        ui,
        left,
        Align2::LEFT_CENTER,
        title,
        heading_font(),
        DARK.text,
    );
    let fed_by = pos2(fed_by_left(row), left.y);
    show_text(ui, fed_by, Align2::LEFT_CENTER, "Fed by", DARK.muted);
    let value = pos2(value_right(row), left.y);
    show_text(ui, value, Align2::RIGHT_CENTER, "Value", DARK.muted);
    ui.painter().hline(
        row.x_range(),
        row.bottom() - 0.5,
        Stroke::new(1.0, DARK.border),
    );
}

/// The name, and what feeds it.
fn show_name(ui: &Ui, row: Rect, declared: &Row, is_failed: bool) {
    let name = row.with_max_x(fed_by_left(row) - SPACING);
    let (font, color) = if is_failed {
        (heading_font(), DARK.danger)
    } else {
        (text_font(), DARK.text)
    };
    ui.painter_at(name).text(
        name.left_center(),
        Align2::LEFT_CENTER,
        &declared.title,
        font,
        color,
    );
    let fed_by = row
        .with_min_x(fed_by_left(row))
        .with_max_x(fed_by_left(row) + FED_BY_WIDTH);
    show_text_within(ui, fed_by, &declared.fed_by, DARK.muted);
}

fn show_value(ui: &Ui, row: Rect, value: Value, kind: &ValueKind) {
    let right = pos2(value_right(row), row.center().y);
    let show = |text: &str| {
        show_text(ui, right, Align2::RIGHT_CENTER, text, DARK.text);
    };
    let show_dot = |color: Option<Color32>| {
        let fill = color.unwrap_or(DARK.field);
        let border = Stroke::new(1.0, color.unwrap_or(DARK.border));
        let center = right - vec2(LAMP_RADIUS, 0.0);
        ui.painter().circle(center, LAMP_RADIUS, fill, border);
    };
    match value {
        Value::Missing => show("-"),
        Value::Number(number) => {
            let unit = match kind {
                ValueKind::Number { unit } => unit.as_str(),
                _ => "",
            };
            show(&number_text(number, unit));
        }
        Value::Flag(is_on) => show_dot(is_on.then_some(DARK.text)),
        Value::Lamp(CabLamp::Off) => show_dot(None),
        Value::Lamp(CabLamp::Steady) => show_dot(Some(DARK.text)),
        Value::Lamp(CabLamp::Flashing) => {
            // One second, half of it lit.
            let is_lit = ui.input(|input| input.time).fract() < 0.5;
            let faint = DARK.text.gamma_multiply(0.15);
            show_dot(Some(if is_lit { DARK.text } else { faint }));
        }
        Value::Text(text) => show(text.as_str()),
    }
}

fn number_text(number: f64, unit: &str) -> String {
    let decimals = match unit {
        "bar" => 1,
        _ if number.abs() >= 10.0 => 0,
        "" => 2,
        _ => 1,
    };
    let mut text = without_negative_zero(number, decimals);
    if decimals == 0 {
        let first_digit = usize::from(text.starts_with('-'));
        let mut place = text.len();
        while place > first_digit + 3 {
            place -= 3;
            text.insert(place, ',');
        }
    }
    if !unit.is_empty() {
        text.push(' ');
        text.push_str(unit);
    }
    text
}

/// Returns the position that the player asks for.
fn show_control(
    ui: &mut Ui,
    rect: Rect,
    place: (usize, usize),
    declared: &ControlDeclaration,
    position: f64,
    is_tripped: bool,
    pressed_button: &mut Option<(usize, usize)>,
) -> Option<f64> {
    match &declared.kind {
        ControlKind::Switch { positions } => {
            let index = position as usize;
            let name = positions.get(index).map_or("", String::as_str);
            let (text, look) = if is_tripped {
                ("Tripped".to_owned(), ButtonLook::Tripped)
            } else if matches!(name, "open" | "isolated") {
                (capitalised(name), ButtonLook::Set)
            } else {
                (capitalised(name), ButtonLook::Normal)
            };
            show_control_button(ui, rect, place, &text, look)
                .clicked()
                .then(|| ((index + 1) % positions.len().max(1)) as f64)
        }
        ControlKind::Button => {
            let look = if position == 1.0 {
                ButtonLook::Set
            } else {
                ButtonLook::Normal
            };
            if show_control_button(ui, rect, place, "Press", look).is_pointer_button_down_on() {
                *pressed_button = Some(place);
            }
            None
        }
        ControlKind::Lever { lowest, highest } => {
            if declared.name == control_names::POWER {
                return None;
            }
            let mut moved = position;
            let slider = Slider::new(&mut moved, *lowest..=*highest);
            show_slider(ui, rect, slider, true, &DARK).then_some(moved)
        }
    }
}

#[derive(Clone, Copy)]
enum ButtonLook {
    Normal,
    /// Open, isolated or held.
    Set,
    Tripped,
}

fn show_control_button(
    ui: &Ui,
    rect: Rect,
    place: (usize, usize),
    text: &str,
    look: ButtonLook,
) -> Response {
    let id = ui.make_persistent_id(("train system control", place));
    let response = ui.interact(rect, id, Sense::click());
    let (fill, border, color, font) = match look {
        ButtonLook::Normal => {
            let fill = if response.is_pointer_button_down_on() {
                DARK.border
            } else if response.hovered() {
                DARK.hover
            } else {
                DARK.field
            };
            (fill, DARK.border, DARK.text, text_font())
        }
        ButtonLook::Set => (DARK.border, DARK.border, DARK.text, text_font()),
        ButtonLook::Tripped => (DARK.danger, DARK.danger, DARK.field, heading_font()),
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(2),
        fill,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    show_focus(ui, rect, &response, DARK.accent);
    show_text_in(ui, rect.center(), Align2::CENTER_CENTER, text, font, color);
    response
}

fn capitalised(name: &str) -> String {
    let mut characters = name.chars();
    characters
        .next()
        .map(|first| first.to_uppercase().chain(characters).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_and_numbers_follow_the_declaration() {
        let control = |name: &str, title: &str| ControlDeclaration {
            name: name.to_owned(),
            title: title.to_owned(),
            group: "Air".to_owned(),
            fed_by: String::new(),
            kind: ControlKind::Button,
            start_position: 0.0,
            is_in_cab: true,
        };
        let value = |title: &str| ValueDeclaration {
            name: title.to_owned(),
            title: title.to_owned(),
            group: "Air".to_owned(),
            fed_by: "72 V".to_owned(),
            kind: ValueKind::Flag,
        };
        let controls = [
            control("breaker", "Compressor"),
            control(control_names::PANTOGRAPH, "Pantograph"),
            control(control_names::HORN, "Horn"),
        ];
        let groups = build_groups(&controls, &[value("Compressor"), value("Pantograph")]);
        let rows: Vec<_> = groups[0]
            .rows
            .iter()
            .map(|row| (row.title.as_str(), row.control, row.value))
            .collect();
        assert_eq!(
            rows,
            [
                ("Compressor", Some(0), Some(0)),
                ("Pantograph", Some(1), Some(1))
            ]
        );
        assert_eq!(number_text(1480.2, "V"), "1,480 V");
        assert_eq!(number_text(10.0, "bar"), "10.0 bar");
        assert_eq!(number_text(-0.001, ""), "0.00");
    }
}
