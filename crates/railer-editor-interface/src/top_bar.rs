//! Name of the route, functions of the editor, test drive, undo and save.

use egui::{
    Align2, Color32, CornerRadius, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2,
};

use super::fields::{KeyButtonLook, key_button_width, show_key_button};
use super::test_drive::TestChoice;
use super::{BAR_PADDING, BUTTON_SPACING, EditorRun, GROUP_SPACING, show_bar};
use railer_editor::view::{EditorAction, EditorWindow, Mode};
use railer_widgets::style::{DARK, heading_font};
use railer_widgets::widgets::{FIELD_HEIGHT, show_text, show_text_in, text_width};

pub const MODES: [(Mode, &str, &str); 5] = [
    (Mode::Track, "Track", "F5"),
    (Mode::Profile, "Profile", "F6"),
    (Mode::Terrain, "Terrain", "F7"),
    (Mode::Scenery, "Scenery", "F8"),
    (Mode::Yards, "Yards", "F10"),
];
const CHEVRON_WIDTH: f32 = 10.0;

/// Lays buttons from the right edge towards the left.
struct Buttons<'a> {
    ui: &'a Ui,
    top: f32,
    right: f32,
}

impl Buttons<'_> {
    fn show(&mut self, text: &str, key: &str, look: KeyButtonLook) -> Response {
        let left = self.right - key_button_width(self.ui, text, key);
        self.right = left - BUTTON_SPACING;
        show_key_button(self.ui, pos2(left, self.top), text, key, look)
    }

    fn end_group(&mut self) {
        self.right -= GROUP_SPACING - BUTTON_SPACING;
    }
}

/// Returns the right edge of the test drive buttons, below which its choices open.
pub fn show_top_bar(ui: &Ui, bar: Rect, run: &mut EditorRun<'_>, test: &mut TestChoice) -> f32 {
    show_bar(ui, bar, DARK.caption);
    let is_blank = run.editor.is_blank();
    let mut buttons = Buttons {
        ui,
        top: bar.top() + 4.0,
        right: bar.right() - BAR_PADDING,
    };

    let can_save = !run.editor.is_saved();
    if buttons
        .show("Save", "Ctrl+S", KeyButtonLook::enabled_if(can_save))
        .clicked()
    {
        run.save();
    }
    for (text, key, step, action) in [
        ("Redo", "Ctrl+Y", run.editor.redo_name(), EditorAction::Redo),
        ("Undo", "Ctrl+Z", run.editor.undo_name(), EditorAction::Undo),
    ] {
        let look = KeyButtonLook::enabled_if(step.is_some());
        let response = buttons.show(text, key, look);
        let is_clicked = response.clicked();
        if let Some(name) = step {
            response.on_hover_text(name);
        }
        if is_clicked {
            run.actions.push(action);
        }
    }
    buttons.end_group();

    let test_right = buttons.right;
    show_test_buttons(ui, &mut buttons, run, test, is_blank);
    buttons.end_group();

    for (mode, text, key) in MODES.into_iter().rev() {
        let look = if mode == run.view.mode {
            KeyButtonLook::Active
        } else {
            KeyButtonLook::enabled_if(!is_blank)
        };
        if buttons.show(text, key, look).clicked() {
            run.view.choose_mode(mode);
        }
    }
    buttons.end_group();
    if buttons
        .show("Import", "Ctrl+I", KeyButtonLook::Normal)
        .clicked()
    {
        run.open_import();
    }

    let name_rect = Rect::from_min_max(
        bar.min + vec2(BAR_PADDING, 0.0),
        pos2(buttons.right - GROUP_SPACING, bar.bottom()),
    );
    show_route_name(ui, name_rect, run);
    test_right
}

/// Two buttons that touch: the test itself, and its choices.
fn show_test_buttons(
    ui: &Ui,
    buttons: &mut Buttons<'_>,
    run: &mut EditorRun<'_>,
    test: &mut TestChoice,
    is_blank: bool,
) {
    let has_platform = !run.editor.content().track.platforms.is_empty();
    let look = KeyButtonLook::enabled_if(!is_blank && has_platform);
    let start = test.start_name(run.editor);
    let width = key_button_width(ui, &start, "") + 7.0 + CHEVRON_WIDTH;
    let left = buttons.right - width;
    let rect = Rect::from_min_size(pos2(left, buttons.top), vec2(width, FIELD_HEIGHT));
    let sense = if look == KeyButtonLook::Disabled {
        Sense::hover()
    } else {
        Sense::click()
    };
    let response = ui.interact(rect, ui.make_persistent_id("choose the test drive"), sense);
    let (fill, colour) = match (look, response.hovered()) {
        (KeyButtonLook::Disabled, _) => (Color32::TRANSPARENT, DARK.muted),
        (_, true) => (DARK.hover, DARK.text),
        (_, false) => (DARK.field, DARK.text),
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(2),
        fill,
        Stroke::new(1.0, DARK.border),
        StrokeKind::Inside,
    );
    let position = rect.left_center() + vec2(10.0, 0.0);
    show_text(ui, position, Align2::LEFT_CENTER, &start, colour);
    let chevron = pos2(rect.right() - 10.0 - CHEVRON_WIDTH, rect.center().y - 2.0);
    let points = [(1.0, 0.0), (5.0, 4.0), (9.0, 0.0)].map(|(x, y)| chevron + vec2(x, y));
    ui.painter()
        .add(Shape::line(points.to_vec(), Stroke::new(1.5, colour)));
    if response.clicked() {
        run.toggle_window(EditorWindow::TestDrive);
    }
    buttons.right = left + 1.0;
    if buttons.show("Test drive", "F9", look).clicked() {
        test.start(run);
    }
}

fn show_route_name(ui: &Ui, rect: Rect, run: &EditorRun<'_>) {
    let name = run.editor.content().route.name.clone();
    let galley = ui.painter().layout_no_wrap(name, heading_font(), DARK.text);
    let state = if run.view.has_save_failed {
        ("Not saved", DARK.danger)
    } else if run.editor.is_blank() {
        ("", DARK.muted)
    } else if run.editor.is_saved() {
        ("Saved", DARK.muted)
    } else {
        ("Unsaved changes", DARK.warning)
    };
    // The state always stays readable: the name is cut instead.
    let name_width = galley
        .size()
        .x
        .min(rect.width() - text_width(ui, state.0) - 10.0)
        .max(0.0);
    let name_rect = rect.with_max_x(rect.left() + name_width);
    ui.painter_at(name_rect).galley(
        pos2(rect.left(), rect.center().y - galley.size().y / 2.0),
        galley,
        DARK.text,
    );
    let position = pos2(name_rect.right() + 10.0, rect.center().y);
    show_text(ui, position, Align2::LEFT_CENTER, state.0, state.1);
}

/// For the texts of the bars that need the heading font.
pub fn show_bar_title(ui: &Ui, bar: Rect, title: &str) -> f32 {
    let position = bar.left_center() + vec2(BAR_PADDING, 0.0);
    show_text_in(
        ui,
        position,
        Align2::LEFT_CENTER,
        title,
        heading_font(),
        DARK.text,
    )
    .right()
}
