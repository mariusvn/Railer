//! Lines and simple shapes put together in a single mesh, so that thousands of them cost one shape.

use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Vec2};
use glam::DVec3;

use railer_editor::view::ViewFrame;

const SHORTEST_LINE: f32 = 0.01;
/// Shorter pieces of a path are joined, in points: from afar, a track has thousands of them.
const SHORTEST_PIECE: f32 = 1.0;

#[derive(Clone, Copy)]
pub struct Dashes {
    pub length: f32,
    pub gap: f32,
}

pub struct LineMesh {
    mesh: Mesh,
    view: Rect,
    /// Width of the soft edge of the lines: one pixel.
    feather: f32,
}

impl LineMesh {
    pub fn new(view: Rect, pixels_per_point: f32) -> Self {
        Self {
            mesh: Mesh::default(),
            view,
            feather: 1.0 / pixels_per_point,
        }
    }

    pub fn line(&mut self, [start, end]: [Pos2; 2], width: f32, colour: Color32) {
        let along = end - start;
        let Some((first, last)) = visible_share(self.view.expand(width), start, along) else {
            return;
        };
        if along.length() < SHORTEST_LINE {
            return;
        }
        let across = along.normalized().rot90();
        // A line thinner than a pixel fades instead.
        let colour = colour.gamma_multiply((width / self.feather).min(1.0));
        let inner = across * ((width - self.feather) / 2.0).max(0.0);
        let outer = across * (width.max(self.feather) + self.feather) / 2.0;
        let base = self.mesh.vertices.len() as u32;
        for share in [first, last] {
            let middle = start + along * share;
            for (offset, colour) in [
                (-outer, Color32::TRANSPARENT),
                (-inner, colour),
                (inner, colour),
                (outer, Color32::TRANSPARENT),
            ] {
                self.mesh.colored_vertex(middle + offset, colour);
            }
        }
        for strip in base..base + 3 {
            self.mesh.add_triangle(strip, strip + 1, strip + 4);
            self.mesh.add_triangle(strip + 1, strip + 5, strip + 4);
        }
    }

    pub fn path(
        &mut self,
        frame: &ViewFrame,
        places: impl IntoIterator<Item = DVec3>,
        width: f32,
        colour: Color32,
    ) {
        let mut joined: Option<[Pos2; 2]> = None;
        for [start, end] in frame.project_line(places) {
            let line = match joined.take() {
                Some([first, last]) if last == start => [first, end],
                Some(other) => {
                    self.line(other, width, colour);
                    [start, end]
                }
                None => [start, end],
            };
            if line[0].distance(line[1]) < SHORTEST_PIECE {
                joined = Some(line);
            } else {
                self.line(line, width, colour);
            }
        }
        if let Some(line) = joined {
            self.line(line, width, colour);
        }
    }

    /// A line with a dark edge.
    pub fn outlined_path(
        &mut self,
        frame: &ViewFrame,
        places: impl IntoIterator<Item = DVec3> + Clone,
        (width, edge): (f32, f32),
        (colour, edge_colour): (Color32, Color32),
    ) {
        self.path(frame, places.clone(), edge, edge_colour);
        self.path(frame, places, width, colour);
    }

    pub fn dashed_path(
        &mut self,
        frame: &ViewFrame,
        places: impl IntoIterator<Item = DVec3>,
        width: f32,
        colour: Color32,
        dashes: Dashes,
    ) {
        let period = dashes.length + dashes.gap;
        // Along the whole path, so that dashes do not jump from one piece to the next.
        let mut travelled = 0.0;
        for [start, end] in frame.project_line(places) {
            let along = end - start;
            let length = along.length();
            if let Some((first, last)) = visible_share(self.view, start, along)
                && length > SHORTEST_LINE
            {
                let direction = along / length;
                let mut dash = ((travelled + first * length) / period).floor() * period - travelled;
                while dash < last * length {
                    let from = dash.max(0.0);
                    let to = (dash + dashes.length).min(length);
                    if to > from {
                        let ends = [start + direction * from, start + direction * to];
                        self.line(ends, width, colour);
                    }
                    dash += period;
                }
            }
            travelled = (travelled + length) % period;
        }
    }

    /// Without a soft edge: draw a line around it.
    pub fn quad(&mut self, corners: [Pos2; 4], colour: Color32) {
        let base = self.mesh.vertices.len() as u32;
        for corner in corners {
            self.mesh.colored_vertex(corner, colour);
        }
        self.mesh.add_triangle(base, base + 1, base + 2);
        self.mesh.add_triangle(base, base + 2, base + 3);
    }

    pub fn square(&mut self, centre: Pos2, side: f32, colour: Color32, edge_colour: Color32) {
        if !self.view.contains(centre) {
            return;
        }
        for (side, colour) in [(side + 1.0, edge_colour), (side - 1.0, colour)] {
            let rect = Rect::from_center_size(centre, Vec2::splat(side));
            self.mesh.add_colored_rect(rect, colour);
        }
    }

    /// To be kept, and shown several times.
    pub fn finish(self) -> Mesh {
        self.mesh
    }

    pub fn show(self, painter: &Painter) {
        if !self.mesh.is_empty() {
            painter.add(Shape::mesh(self.mesh));
        }
    }
}

/// The part of a line inside a rectangle, from 0 at its start to 1 at its end.
pub fn visible_share(view: Rect, start: Pos2, along: Vec2) -> Option<(f32, f32)> {
    let (mut first, mut last) = (0.0_f32, 1.0_f32);
    for (position, movement, low, high) in [
        (start.x, along.x, view.left(), view.right()),
        (start.y, along.y, view.top(), view.bottom()),
    ] {
        if movement == 0.0 {
            if !(low..=high).contains(&position) {
                return None;
            }
            continue;
        }
        let (enter, leave) = ((low - position) / movement, (high - position) / movement);
        first = first.max(enter.min(leave));
        last = last.min(enter.max(leave));
    }
    (first < last).then_some((first, last))
}
