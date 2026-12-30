//! Railings, and the screens above electrified tracks.

use glam::{DVec2, DVec3};
use railer_sim::format::structure::Railing;

use super::Level;
use super::materials::{GALVANISED, SCREEN};
use super::shape::{Shape, StructureMaterial};
use super::way::{Way, rectangle};

const HEIGHT: f64 = 1.05;
const POST_SPACING: f64 = 1.8;
const POST_HALF_SIDE: f64 = 0.025;
const BALUSTER_SPACING: f64 = 0.14;
/// A long railing has them farther apart, or it alone would cost more than its bridge.
const MOST_BALUSTERS: f64 = 130.0;
const PARAPET_HEIGHT: f64 = 0.9;
const PARAPET_THICKNESS: f64 = 0.25;
const SCREEN_HEIGHT: f64 = 1.85;

/// A line of railing along a way.
pub struct RailingLine<'a> {
    pub way: &'a Way,
    pub offset: f64,
    /// Of its foot, above the way.
    pub height: f64,
    pub start: f64,
    pub end: f64,
}

impl RailingLine<'_> {
    /// `walls` is the material of a parapet, and `trim` the one of its coping.
    pub fn build(
        &self,
        shape: &mut Shape,
        railing: Railing,
        paint: &'static StructureMaterial,
        [walls, trim]: [&'static StructureMaterial; 2],
        level: Level,
    ) {
        match railing {
            Railing::None => {}
            Railing::Parapet => self.build_parapet(shape, walls, trim, level),
            Railing::Rails | Railing::Balusters => {
                self.build_rails(shape, railing, paint, level);
            }
        }
    }

    fn build_parapet(
        &self,
        shape: &mut Shape,
        walls: &'static StructureMaterial,
        trim: &'static StructureMaterial,
        level: Level,
    ) {
        let half = PARAPET_THICKNESS / 2.0;
        let overhang = if level == Level::Distant { 0.0 } else { 0.04 };
        let top = self.height + PARAPET_HEIGHT;
        let below_coping = top - 0.14;
        let place = |offset: f64, height: f64| DVec2::new(self.offset + offset, height);
        // Its foot is on the deck.
        let section = vec![
            (place(half, self.height), walls),
            (place(half, below_coping), trim),
            (place(half + overhang, below_coping), trim),
            (place(half + overhang, top), trim),
            (place(-half - overhang, top), trim),
            (place(-half - overhang, below_coping), trim),
            (place(-half, below_coping), walls),
            (place(-half, self.height), walls),
        ];
        let stations = self.way.stations(self.start..self.end);
        self.way.sweep(shape, &section, &stations);
        for (distance, is_last) in [(self.start, false), (self.end, true)] {
            let wall = rectangle(
                walls,
                [self.offset - half, self.offset + half],
                [self.height, below_coping],
            );
            let coping = rectangle(
                trim,
                [self.offset - half - overhang, self.offset + half + overhang],
                [below_coping, top],
            );
            self.way.cap(shape, &wall, distance, is_last);
            self.way.cap(shape, &coping, distance, is_last);
        }
    }

    fn build_rails(
        &self,
        shape: &mut Shape,
        railing: Railing,
        paint: &'static StructureMaterial,
        level: Level,
    ) {
        let stations = self.way.stations(self.start..self.end);
        let length = self.end - self.start;
        let foot = self.height;
        let top = foot + HEIGHT;
        let around = |half: f64| [self.offset - half, self.offset + half];
        let handrail = [top - 0.05, top];
        self.way
            .bar(shape, paint, around(0.035), handrail, &stations);
        let has_balusters = railing == Railing::Balusters;
        // Far away, what is left of the balusters is a line half as high.
        let lower_rails: &[f64] = match (has_balusters, level) {
            (_, Level::Distant) => &[0.45],
            (true, _) => &[0.1],
            (false, _) => &[0.3, 0.62],
        };
        for height in lower_rails {
            let heights = [foot + height, foot + height + 0.04];
            self.way
                .bar(shape, paint, around(0.015), heights, &stations);
        }
        if level == Level::Distant {
            return;
        }
        let post_spacing = if level == Level::Full { 1.0 } else { 2.0 } * POST_SPACING;
        for distance in spread(self.start + 0.1, self.end - 0.1, post_spacing) {
            // Its top is inside the handrail.
            let heights = [foot, top - 0.05];
            self.post(shape, paint, distance, POST_HALF_SIDE, heights, false);
        }
        if has_balusters && level == Level::Full {
            let spacing = BALUSTER_SPACING.max(length / MOST_BALUSTERS);
            for distance in spread(self.start + 0.1, self.end - 0.1, spacing) {
                let ends = [foot + 0.14, top - 0.05]
                    .map(|height| self.way.place(distance, self.offset, height));
                self.baluster(shape, paint, ends, distance);
            }
        }
    }

    /// Three sides are enough for a bar as thin as a finger.
    fn baluster(
        &self,
        shape: &mut Shape,
        paint: &'static StructureMaterial,
        [from, to]: [DVec3; 2],
        distance: f64,
    ) {
        const RADIUS: f64 = 0.011;
        let (forward, leftward) = (self.way.forward(distance), self.way.leftward(distance));
        let corners = [(1.0, 0.0), (-0.5, 0.87), (-0.5, -0.87)]
            .map(|(along, across)| from + (forward * along + leftward * across) * RADIUS);
        shape.prism(paint, &corners, to - from, [false; 2]);
    }

    fn post(
        &self,
        shape: &mut Shape,
        material: &'static StructureMaterial,
        distance: f64,
        half_side: f64,
        [low, high]: [f64; 2],
        has_visible_top: bool,
    ) {
        let (forward, leftward) = (self.way.forward(distance), self.way.leftward(distance));
        let foot = self.way.place(distance, self.offset, low);
        let corners = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
            .map(|(along, across)| foot + (forward * along + leftward * across) * half_side);
        shape.prism(
            material,
            &corners,
            DVec3::Y * (high - low),
            [false, has_visible_top],
        );
    }

    /// Panels that keep what falls, and hands, away from the wires.
    pub fn build_screen(&self, shape: &mut Shape, level: Level) {
        let stations = self.way.stations(self.start..self.end);
        let around = |half: f64| [self.offset - half, self.offset + half];
        let top = self.height + SCREEN_HEIGHT;
        let panel = [self.height + 0.05, top];
        self.way
            .bar(shape, &SCREEN, around(0.012), panel, &stations);
        if level == Level::Distant {
            return;
        }
        for distance in spread(self.start, self.end, 2.0) {
            let heights = [self.height, top + 0.03];
            self.post(shape, &GALVANISED, distance, 0.04, heights, true);
        }
    }
}

/// Evenly from the first to the last one, at most this far apart.
pub fn spread(first: f64, last: f64, spacing: f64) -> impl Iterator<Item = f64> {
    let count = ((last - first).max(0.0) / spacing).ceil().max(1.0) as usize;
    (0..=count).map(move |index| first + (last - first) * index as f64 / count as f64)
}
