//! What has to be answered before going on: the menu, unsaved changes, work of an earlier session,
//! and files that another program changed.

use egui::{
    Area, Color32, Context, CornerRadius, Id, Layout, Order, Rect, ScrollArea, Sense, Stroke,
    StrokeKind, Ui, Vec2, pos2, vec2,
};

use super::EditorRun;
use crate::editor::view::{Destination, EditorAction, EditorWindow};
use crate::interface::style::{DARK, text_font};
use crate::interface::widgets::{
    ButtonKind, FIELD_HEIGHT, PRIMARY_BUTTON_WIDTH, child_ui, show_button, show_caption, text_width,
};

const CAPTION_HEIGHT: f32 = 31.0;
const PADDING: f32 = 12.0;
const MENU_WIDTH: f32 = 280.0;
const QUESTION_WIDTH: f32 = 420.0;
const CHOICE_STEP: f32 = 34.0;
const BUTTON_SPACING: f32 = 6.0;
const MOST_ROUTES_SHOWN: usize = 12;

/// Shows the one that is open, if any. Returns whether the rest has to wait.
pub fn show_dialog(context: &Context, run: &mut EditorRun<'_>) -> bool {
    // This answer comes before any change of the route.
    if run.editor.has_work_to_recover() {
        ask_about_recovery(context, run);
        return true;
    }
    if run.asks_to_overwrite {
        ask_about_changed_files(context, run);
        return true;
    }
    match run.view.window.clone() {
        Some(EditorWindow::Menu) => show_menu(context, run),
        Some(EditorWindow::OpenRoute) => show_routes(context, run),
        Some(EditorWindow::Leave(destination)) => ask_about_changes(context, run, destination),
        Some(EditorWindow::Import { .. }) => {}
        Some(EditorWindow::TestDrive) | None => return false,
    }
    true
}

/// In the middle of the darkened screen. `add_contents` receives what is below the title.
fn show_box(context: &Context, title: &str, size: Vec2, add_contents: impl FnOnce(&mut Ui, Rect)) {
    let screen = context.content_rect();
    Area::new(Id::unique("editor dialog"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .default_size(screen.size())
        .fade_in(false)
        .show(context, |ui| {
            // Takes the clicks meant for what lies behind.
            ui.allocate_rect(screen, Sense::click());
            let shade = Color32::from_rgba_unmultiplied(12, 16, 17, 128);
            ui.painter().rect_filled(screen, CornerRadius::ZERO, shade);
            let size = size + vec2(2.0, CAPTION_HEIGHT + 2.0);
            let dialog = Rect::from_min_size((screen.center() - size / 2.0).round(), size);
            ui.painter().rect(
                dialog,
                CornerRadius::ZERO,
                DARK.window,
                Stroke::new(1.0, DARK.border),
                StrokeKind::Inside,
            );
            let inside = dialog.shrink(1.0);
            let caption = inside.with_max_y(inside.top() + CAPTION_HEIGHT);
            show_caption(ui, caption, title, &DARK);
            add_contents(ui, inside.with_min_y(caption.bottom()));
        });
}

/// Buttons under each other. Returns the one just clicked.
fn show_choices(ui: &Ui, content: Rect, choices: &[(&str, ButtonKind)]) -> Option<usize> {
    let mut clicked = None;
    for (index, (text, kind)) in choices.iter().enumerate() {
        let top = content.top() + PADDING + CHOICE_STEP * index as f32;
        let button = Rect::from_min_max(
            pos2(content.left() + PADDING, top),
            pos2(content.right() - PADDING, top + FIELD_HEIGHT),
        );
        if show_button(ui, button, &format!("choice {index}"), text, *kind, &DARK) {
            clicked = Some(index);
        }
    }
    clicked
}

fn choices_height(count: usize) -> f32 {
    2.0 * PADDING + CHOICE_STEP * count as f32 - (CHOICE_STEP - FIELD_HEIGHT)
}

fn show_menu(context: &Context, run: &mut EditorRun<'_>) {
    let choices = [
        ("Back to the route", ButtonKind::Primary),
        ("New route", ButtonKind::Normal),
        ("Open route", ButtonKind::Normal),
        ("Leave the editor", ButtonKind::Normal),
    ];
    let size = vec2(MENU_WIDTH, choices_height(choices.len()));
    show_box(
        context,
        "Route editor",
        size,
        |ui, content| match show_choices(ui, content, &choices) {
            Some(0) => run.view.window = None,
            Some(1) => run.leave(Destination::NewRoute),
            Some(2) => run.view.window = Some(EditorWindow::OpenRoute),
            Some(_) => run.leave(Destination::Launcher),
            None => {}
        },
    );
}

fn show_routes(context: &Context, run: &mut EditorRun<'_>) {
    let routes = &run.catalogue.routes;
    let row_count = routes.len().min(MOST_ROUTES_SHOWN) + 1;
    let size = vec2(MENU_WIDTH, choices_height(row_count));
    show_box(context, "Open route", size, |ui, content| {
        let choices: Vec<(&str, ButtonKind)> = routes
            .iter()
            .map(|route| (route.name.as_str(), ButtonKind::Normal))
            .collect();
        let bottom = content.bottom() - PADDING - FIELD_HEIGHT;
        let list = content.with_max_y(bottom);
        let mut list_ui = child_ui(ui, list.min, list.size(), Layout::default());
        ScrollArea::vertical()
            .id_salt("routes")
            .auto_shrink(false)
            .show(&mut list_ui, |ui| {
                let height = CHOICE_STEP * choices.len() as f32 + PADDING;
                let size = vec2(ui.available_width(), height);
                let (rows, _) = ui.allocate_exact_size(size, Sense::hover());
                if let Some(index) = show_choices(ui, rows, &choices) {
                    run.leave(Destination::Route(routes[index].folder.clone()));
                }
            });
        let cancel = Rect::from_min_max(
            pos2(content.left() + PADDING, bottom),
            pos2(content.right() - PADDING, bottom + FIELD_HEIGHT),
        );
        if show_button(ui, cancel, "cancel", "Cancel", ButtonKind::Primary, &DARK) {
            run.view.window = None;
        }
    });
}

/// A text, then buttons side by side on the right. Returns the one just clicked.
fn ask(
    context: &Context,
    title: &str,
    text: &str,
    choices: &[(&str, ButtonKind)],
) -> Option<usize> {
    let galley = context.fonts_mut(|fonts| {
        let width = QUESTION_WIDTH - 2.0 * PADDING;
        fonts.layout(text.to_owned(), text_font(), DARK.text, width)
    });
    let height = galley.size().y + 3.0 * PADDING + FIELD_HEIGHT;
    let mut clicked = None;
    show_box(
        context,
        title,
        vec2(QUESTION_WIDTH, height),
        |ui, content| {
            let position = content.min + Vec2::splat(PADDING);
            ui.painter().galley(position, galley, DARK.text);
            let mut right = content.right() - PADDING;
            let top = content.bottom() - PADDING - FIELD_HEIGHT;
            for (index, (text, kind)) in choices.iter().enumerate().rev() {
                let mut width = text_width(ui, text) + 30.0;
                if *kind == ButtonKind::Primary {
                    width = width.max(PRIMARY_BUTTON_WIDTH);
                }
                let button =
                    Rect::from_min_size(pos2(right - width, top), vec2(width, FIELD_HEIGHT));
                if show_button(ui, button, text, text, *kind, &DARK) {
                    clicked = Some(index);
                }
                right = button.left() - BUTTON_SPACING;
            }
        },
    );
    clicked
}

fn ask_about_changes(context: &Context, run: &mut EditorRun<'_>, destination: Destination) {
    let name = &run.editor.content().route.name;
    let mut text = format!("{name} has changes since the last save.");
    if let Some(failure) = run
        .view
        .failure
        .as_ref()
        .filter(|_| run.view.has_save_failed)
    {
        text = format!("{text} Saving failed: {failure}");
    }
    let choices = [
        ("Discard changes", ButtonKind::Normal),
        ("Cancel", ButtonKind::Normal),
        ("Save and leave", ButtonKind::Primary),
    ];
    match ask(context, "Unsaved changes", &text, &choices) {
        Some(0) => run.actions.push(EditorAction::Leave {
            destination,
            is_discarded: true,
        }),
        Some(1) => run.view.window = None,
        Some(_) => {
            run.actions.push(EditorAction::Save { overwrite: false });
            run.actions.push(EditorAction::Leave {
                destination,
                is_discarded: false,
            });
        }
        None => {}
    }
}

fn ask_about_recovery(context: &Context, run: &mut EditorRun<'_>) {
    let text = "Work of an earlier session was not saved. Recovering it can be undone. Dropping it deletes it.";
    let choices = [
        ("Drop it", ButtonKind::Normal),
        ("Recover it", ButtonKind::Primary),
    ];
    if let Some(index) = ask(context, "Unsaved work found", text, &choices) {
        run.actions.push(EditorAction::Recover {
            is_accepted: index == 1,
        });
    }
}

fn ask_about_changed_files(context: &Context, run: &mut EditorRun<'_>) {
    let text = "Another program changed the files of this route since they were opened. Saving replaces its changes by yours.";
    let choices = [
        ("Replace them", ButtonKind::Normal),
        ("Cancel", ButtonKind::Primary),
    ];
    match ask(context, "Files changed", text, &choices) {
        Some(0) => {
            run.asks_to_overwrite = false;
            run.actions.push(EditorAction::Save { overwrite: true });
        }
        Some(_) => run.asks_to_overwrite = false,
        None => {}
    }
}
