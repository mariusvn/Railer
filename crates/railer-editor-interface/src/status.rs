//! Position of the pointer, scale, views and panels, at the bottom of the screen.

use egui::{CornerRadius, Rect, Response, Stroke, Ui, pos2};
use glam::DVec2;
use railer_import::Converter;
use railer_sim::format::route::Projection;

use super::fields::{KeyButtonLook, key_button_width, show_key_button};
use super::{BAR_PADDING, BUTTON_SPACING, EditorRun, GROUP_SPACING};
use railer_editor::overlay::{height_of_ground, kilometre_text, thousands};
use railer_editor::survey::plan;
use railer_editor::view::{EditorWindow, Mode, ViewFrame};
use railer_widgets::style::DARK;
use railer_widgets::widgets::show_text_within;

/// Latitudes and longitudes.
const WGS84: u16 = 4326;
/// Of the points of a screen, as in CSS.
const POINTS_PER_METRE: f64 = 3780.0;
/// Further from the track, in metres, its height says nothing about the place.
const TRACK_RADIUS: f64 = 50.0;
/// Of the ground by the terrain layers, to be worth saying, in metres.
const SMALLEST_CHANGE: f64 = 0.05;

/// Made once for each projection.
#[derive(Default)]
pub struct Geography {
    converter: Option<(Projection, Converter)>,
}

impl Geography {
    /// Such as `43.44421 N, 3.75878 E`.
    fn position_text(&mut self, projection: Projection, position: DVec2) -> Option<String> {
        let is_known = self.converter.as_ref().is_some_and(|(known, _)| {
            known.central_latitude_degrees == projection.central_latitude_degrees
                && known.central_longitude_degrees == projection.central_longitude_degrees
        });
        if !is_known {
            let converter = Converter::new(WGS84, &projection).ok()?;
            self.converter = Some((projection, converter));
        }
        let (_, converter) = self.converter.as_ref()?;
        let place = converter.route_to_source(position).ok()?;
        let north = if place.y < 0.0 { "S" } else { "N" };
        let east = if place.x < 0.0 { "W" } else { "E" };
        let (latitude, longitude) = (place.y.abs(), place.x.abs());
        Some(format!("{latitude:.5} {north}, {longitude:.5} {east}"))
    }
}

pub fn show_status(
    ui: &Ui,
    bar: Rect,
    run: &mut EditorRun<'_>,
    frame: &ViewFrame,
    pointed: Option<DVec2>,
    geography: &mut Geography,
) {
    ui.painter()
        .rect_filled(bar, CornerRadius::ZERO, DARK.caption);
    ui.painter().hline(
        bar.x_range(),
        bar.top() + 0.5,
        Stroke::new(1.0, DARK.border),
    );
    let mut right = bar.right() - BAR_PADDING;
    let top = bar.top() + 5.0;
    let show = |text: &str, key: &str, look: KeyButtonLook, right: &mut f32| -> Response {
        let left = *right - key_button_width(ui, text, key);
        *right = left - BUTTON_SPACING;
        show_key_button(ui, pos2(left, top), text, key, look)
    };
    let group_gap = GROUP_SPACING - BUTTON_SPACING;

    if show("Menu", "Esc", KeyButtonLook::Normal, &mut right).clicked() {
        run.view.window = Some(EditorWindow::Menu);
    }
    right -= group_gap;
    let panels = &mut run.view.panels;
    for (text, key, is_open) in [
        ("Profile", "F4", &mut panels.profile),
        ("Problems", "F3", &mut panels.problems),
        ("Properties", "F2", &mut panels.properties),
        ("Layers", "F1", &mut panels.layers),
    ] {
        let look = KeyButtonLook::pressed_if(*is_open);
        if show(text, key, look, &mut right).clicked() {
            *is_open = !*is_open;
        }
    }
    right -= group_gap;
    let is_blank = run.editor.is_blank();
    if show(
        "Frame",
        "F",
        KeyButtonLook::enabled_if(!is_blank),
        &mut right,
    )
    .clicked()
    {
        run.view.must_frame = true;
    }
    for (text, key, is_tilted) in [("3D", "2", true), ("Top", "1", false)] {
        let look = KeyButtonLook::pressed_if(run.view.viewpoint.is_tilted == is_tilted);
        if show(text, key, look, &mut right).clicked() {
            run.tilt_view(is_tilted);
        }
    }

    let texts = place_texts(run, frame, pointed, geography);
    let mut left = bar.left() + BAR_PADDING;
    for text in texts {
        let rect = Rect::from_min_max(
            pos2(left, bar.top()),
            pos2((right - group_gap).max(left), bar.bottom()),
        );
        left = show_text_within(ui, rect, &text, DARK.text).right() + GROUP_SPACING;
    }
}

fn place_texts(
    run: &EditorRun<'_>,
    frame: &ViewFrame,
    pointed: Option<DVec2>,
    geography: &mut Geography,
) -> Vec<String> {
    if run.editor.is_blank() {
        return vec!["No position".to_owned()];
    }
    let position = pointed.unwrap_or(plan(frame.viewpoint.centre));
    let projection = run.editor.content().route.projection;
    let mut texts: Vec<String> = geography
        .position_text(projection, position)
        .into_iter()
        .collect();
    let nearest = run
        .overlay
        .nearest_line(position)
        .filter(|(.., offset)| offset.abs() < TRACK_RADIUS);
    let kilometre_place = run.editor.layers().kilometre_place(position);
    if let Some(place) = kilometre_place {
        let place = kilometre_text(place.kilometre_point);
        texts.push(format!("KP {place}"));
    }
    let imported = run
        .editor
        .layers()
        .imported_ground_height(position)
        .filter(|_| run.view.mode == Mode::Terrain)
        .map(|imported| (height_of_ground(run.editor, position), imported))
        .filter(|(ground, imported)| (ground - imported).abs() >= SMALLEST_CHANGE);
    texts.push(match (imported, nearest) {
        (Some((ground, imported)), _) => format!(
            "Ground {ground:.1} m, imported {imported:.1} m ({:+.1})",
            ground - imported
        ),
        (None, Some((line, distance, _))) => {
            format!("Rail {:.1} m", line.at(distance).position.y)
        }
        (None, None) => format!("Ground {:.1} m", height_of_ground(run.editor, position)),
    });
    let scale = frame.viewpoint.metres_per_point * POINTS_PER_METRE;
    let step = if scale < 200.0 { 5.0 } else { 100.0 };
    let scale = (scale / step).round() * step;
    let suffix = if frame.viewpoint.is_tilted {
        " at the centre"
    } else {
        ""
    };
    texts.push(format!("1:{}{suffix}", thousands(scale.max(step), 0)));
    texts
}
