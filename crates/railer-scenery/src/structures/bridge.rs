//! Bridges that carry the line, a road or a footpath. The deck follows its path, and everything below
//! follows the lines of its two ends.

use std::f64::consts::FRAC_1_SQRT_2;

use glam::{DVec2, DVec3};
use railer_sim::format::structure::{
    Bridge, BridgeStyle, Carried, Pier, PierKind, Railing, WingWalls,
};

use super::Level;
use super::materials::{CONCRETE, DARK_CONCRETE, MARKING, PAVEMENT, ROAD, painted, trim, walls};
use super::railing::{RailingLine, spread};
use super::shape::{Shape, StructureMaterial};
use super::way::{OPEN, Profile, Way, chamfered, closed, pier_limits, pier_way, rectangle};

/// Of the slab under the ballast, from the top of the rails. The ballast made by the engine stops
/// just above it.
const BALLAST_FLOOR: f64 = -0.79;
/// Of the walls that hold the ballast.
const BALLAST_WALL_TOP: f64 = 0.1;
const BALLAST_WALL_THICKNESS: f64 = 0.35;
/// Of a footway above its road.
const KERB: f64 = 0.16;
/// Beside the footways and the road, where the railing stands.
const EDGE_WIDTH: f64 = 0.35;
const FASCIA_HEIGHT: f64 = 0.5;
/// Under the ballast, between beams.
const SLAB_THICKNESS: f64 = 0.25;
/// Between the edge of a road and the wall under it.
const OVERHANG: f64 = 0.15;
/// How far the deck goes on its abutments.
const BEARING: f64 = 0.8;
const CHAMFER: f64 = 0.02;
const WING_THICKNESS: f64 = 0.35;
/// Metres back for one metre down, as the banks.
const WING_SLOPE: f64 = 1.5;
const ARCH_RING: f64 = 0.45;
const RING_RELIEF: f64 = 0.03;

/// A bridge while it is built.
struct Builder<'a> {
    bridge: &'a Bridge,
    way: Way,
    level: Level,
    /// Heights above the path.
    layout: Layout,
    wall: &'static StructureMaterial,
    trim: &'static StructureMaterial,
}

struct Layout {
    /// Foot of the railings.
    edge_top: f64,
    /// Under the road or the ballast.
    floor: f64,
    /// Bottom of the slab, between the beams that hold it.
    slab: f64,
    underside: f64,
    /// Offsets of the outer faces of the abutments.
    wall_offsets: [f64; 2],
}

/// The structure, then its railings.
pub fn build(bridge: &Bridge, level: Level) -> [Shape; 2] {
    let (edge_top, floor) = match bridge.carries {
        Carried::Track => (BALLAST_WALL_TOP, BALLAST_FLOOR),
        Carried::Road { .. } => (KERB, 0.0),
        Carried::Footpath => (KERB, 0.0),
    };
    let is_thin = matches!(bridge.carries, Carried::Track)
        || matches!(
            bridge.style,
            BridgeStyle::Arches { .. } | BridgeStyle::SteelTruss { .. } | BridgeStyle::SteelTrough
        );
    let inset = if is_thin { 0.0 } else { OVERHANG };
    let slab = match (bridge.carries, bridge.style) {
        (
            _,
            BridgeStyle::SteelTrough | BridgeStyle::SteelTruss { .. } | BridgeStyle::Arches { .. },
        )
        | (Carried::Track, BridgeStyle::ConcreteSlab) => floor,
        (Carried::Track, _) => floor - SLAB_THICKNESS,
        _ => edge_top - FASCIA_HEIGHT,
    };
    // Not thinner than its own edge.
    let underside = (floor - bridge.depth).min(slab);
    let builder = Builder {
        way: Way::new(&bridge.path, bridge.skew_degrees, level),
        level,
        layout: Layout {
            edge_top,
            floor,
            slab,
            underside,
            wall_offsets: [bridge.left - inset, -bridge.right + inset],
        },
        wall: walls(bridge.supports),
        trim: trim(bridge.supports),
        bridge,
    };
    let mut structure = Shape::default();
    let mut railings = Shape::default();
    let layout = &builder.layout;
    let wall_height = layout.edge_top - builder.foot(0.0);
    builder
        .way
        .weather(&mut structure, layout.edge_top, wall_height);
    builder.build_deck(&mut structure);
    if let BridgeStyle::Arches { rise } = bridge.style {
        builder.build_arches(&mut structure, rise);
    } else {
        structure.weather_from(builder.way.top(builder.layout.underside));
        for is_last in [false, true] {
            builder.build_abutment(&mut structure, is_last);
        }
        for pier in &bridge.piers {
            builder.build_pier(&mut structure, pier);
        }
    }
    builder.build_wings(&mut structure);
    structure.weather_from(builder.way.top(builder.layout.edge_top + 0.9));
    builder.build_railings(&mut structure, &mut railings);
    [structure, railings]
}

/// The structural spans, between the faces of the supports.
fn spans(bridge: &Bridge, length: f64) -> Vec<[f64; 2]> {
    let mut start = BEARING.min(length / 4.0);
    let end = length - start;
    let mut spans = Vec::with_capacity(bridge.piers.len() + 1);
    for pier in &bridge.piers {
        spans.push([start, pier.distance - pier.thickness / 2.0]);
        start = pier.distance + pier.thickness / 2.0;
    }
    spans.push([start, end]);
    spans
}

impl Builder<'_> {
    fn build_deck(&self, shape: &mut Shape) {
        let stations = self.way.stations(0.0..self.way.length());
        let mut profile = self.deck_top();
        match self.bridge.style {
            BridgeStyle::Arches { .. } => {}
            BridgeStyle::SteelTrough | BridgeStyle::SteelTruss { .. } => {
                return self.build_hung_deck(shape, &stations);
            }
            BridgeStyle::ConcreteSlab => self.add_slab_underside(&mut profile),
            BridgeStyle::ConcreteBeams | BridgeStyle::SteelGirders => {
                self.add_ribbed_underside(&mut profile);
            }
        }
        if !matches!(self.bridge.style, BridgeStyle::Arches { .. }) {
            profile = closed(profile);
            if self.level == Level::Full && self.bridge.style != BridgeStyle::SteelGirders {
                profile = chamfered(&profile, CHAMFER);
            }
        }
        self.way.sweep(shape, &profile, &stations);
        self.build_markings(shape, &stations);
        self.build_edge_ends(shape);
    }

    /// Both ends of the bridge, for the places where the bank behind it is too low.
    fn build_edge_ends(&self, shape: &mut Shape) {
        let Bridge { left, right, .. } = *self.bridge;
        let is_arched = matches!(self.bridge.style, BridgeStyle::Arches { .. });
        let (width, low) = match self.bridge.carries {
            Carried::Track => (BALLAST_WALL_THICKNESS, self.track_edge()),
            Carried::Road { .. } => (EDGE_WIDTH, self.layout.slab),
            Carried::Footpath => (0.15, self.layout.slab),
        };
        let (low, material) = if is_arched {
            (self.course().min(self.layout.floor), self.wall)
        } else {
            (low, &CONCRETE)
        };
        for offsets in [[left - width, left], [-right, -right + width]] {
            let side = rectangle(material, offsets, [low, self.layout.edge_top]);
            self.way.cap(shape, &side, 0.0, false);
            self.way.cap(shape, &side, self.way.length(), true);
        }
        if let Carried::Road { footways } = self.bridge.carries {
            let road = self.road_edges(footways);
            for offsets in [[road[0], left - width], [-right + width, road[1]]] {
                let end = rectangle(
                    &CONCRETE,
                    offsets,
                    [self.layout.floor, self.layout.edge_top],
                );
                self.way.cap(shape, &end, 0.0, false);
                self.way.cap(shape, &end, self.way.length(), true);
            }
        }
        self.build_backs(shape, low, [-right + width, left - width]);
    }

    /// Up to `low` over the whole width, then up to the floor between both sides of the deck.
    fn build_backs(&self, shape: &mut Shape, low: f64, inner: [f64; 2]) {
        let [left, right] = self.layout.wall_offsets;
        for (distance, is_last) in [(0.0, false), (self.way.length(), true)] {
            let foot = self.foot(distance);
            let mut add = |[from, to]: [f64; 2], heights: [f64; 2]| {
                let count = self.pieces_across(to - from);
                for index in 0..count {
                    let ends = [index, index + 1]
                        .map(|index| from + (to - from) * index as f64 / count as f64);
                    let piece = rectangle(self.wall, ends, heights);
                    self.way.cap(shape, &piece, distance, is_last);
                }
            };
            add([right, left], [foot, low]);
            if self.layout.floor > low {
                add(inner, [low, self.layout.floor]);
            }
        }
    }

    /// From the lowest corner on the left, over the top, to the lowest one on the right.
    fn deck_top(&self) -> Profile {
        let Bridge { left, right, .. } = *self.bridge;
        let Layout {
            edge_top, floor, ..
        } = self.layout;
        let is_arched = matches!(self.bridge.style, BridgeStyle::Arches { .. });
        let edge = if is_arched { self.wall } else { &CONCRETE };
        let mut corners: Vec<(f64, f64, &'static StructureMaterial)> = Vec::new();
        if is_arched {
            // A string course over the spandrels.
            let course = self.course();
            corners.extend([
                (left, course, self.trim),
                (left + 0.08, course, self.trim),
                (left + 0.08, course + 0.2, self.trim),
                (left, course + 0.2, edge),
            ]);
        } else if matches!(self.bridge.carries, Carried::Track) {
            corners.push((left, self.track_edge(), edge));
        } else {
            corners.push((left, edge_top - FASCIA_HEIGHT, edge));
        }
        corners.push((left, edge_top, edge));
        match self.bridge.carries {
            Carried::Track => corners.extend([
                (left - BALLAST_WALL_THICKNESS, edge_top, edge),
                (left - BALLAST_WALL_THICKNESS, floor, &DARK_CONCRETE),
                (-right + BALLAST_WALL_THICKNESS, floor, edge),
                (-right + BALLAST_WALL_THICKNESS, edge_top, edge),
            ]),
            Carried::Footpath => corners.extend([
                (left - 0.15, edge_top, edge),
                (left - 0.15, 0.0, &PAVEMENT),
                (-right + 0.15, 0.0, edge),
                (-right + 0.15, edge_top, edge),
            ]),
            Carried::Road { footways } => {
                let road = self.road_edges(footways);
                corners.extend([
                    (left - EDGE_WIDTH, edge_top, &PAVEMENT),
                    (road[0], edge_top, &CONCRETE),
                    (road[0], 0.0, &ROAD),
                ]);
                if self.has_markings() {
                    // They share their edges with the road: nothing lies on it.
                    let mut line = |outer: f64, inner: f64, material| {
                        corners.push((outer, 0.0, material));
                        corners.push((inner, 0.0, &ROAD));
                    };
                    line(road[0] - 0.25, road[0] - 0.4, &MARKING);
                    if self.has_middle_line() {
                        let middle = road[0].midpoint(road[1]);
                        // See `build_markings`.
                        line(middle + 0.06, middle - 0.06, &OPEN);
                    }
                    line(road[1] + 0.4, road[1] + 0.25, &MARKING);
                }
                corners.extend([
                    (road[1], 0.0, &CONCRETE),
                    (road[1], edge_top, &PAVEMENT),
                    (-right + EDGE_WIDTH, edge_top, edge),
                ]);
            }
        }
        corners.push((-right, edge_top, edge));
        if is_arched {
            let course = self.course();
            corners.extend([
                (-right, course + 0.2, self.trim),
                (-right - 0.08, course + 0.2, self.trim),
                (-right - 0.08, course, self.trim),
                (-right, course, self.trim),
            ]);
        } else if matches!(self.bridge.carries, Carried::Track) {
            corners.push((-right, self.track_edge(), &DARK_CONCRETE));
        } else {
            corners.push((-right, edge_top - FASCIA_HEIGHT, &DARK_CONCRETE));
        }
        corners
            .into_iter()
            .map(|(offset, height, material)| (DVec2::new(offset, height), material))
            .collect()
    }

    /// Bottom of the sides of a deck that carries the line.
    fn track_edge(&self) -> f64 {
        if self.bridge.style == BridgeStyle::ConcreteSlab {
            self.layout.underside
        } else {
            self.layout.slab
        }
    }

    /// Bottom of the string course of an arched bridge.
    fn course(&self) -> f64 {
        self.layout.edge_top - 0.35
    }

    /// Of the road between its footways, on the left then on the right.
    fn road_edges(&self, footways: [f64; 2]) -> [f64; 2] {
        [
            self.bridge.left - EDGE_WIDTH - footways[0],
            -self.bridge.right + EDGE_WIDTH + footways[1],
        ]
    }

    fn road_width(&self) -> f64 {
        match self.bridge.carries {
            Carried::Road { footways } => {
                let [left, right] = self.road_edges(footways);
                left - right
            }
            Carried::Track | Carried::Footpath => 0.0,
        }
    }

    fn has_markings(&self) -> bool {
        self.level != Level::Distant && self.road_width() > 4.5
    }

    fn has_middle_line(&self) -> bool {
        self.level == Level::Full && self.road_width() > 5.0
    }

    /// The dashes of the middle line and the road between them, where the sweep left a gap.
    fn build_markings(&self, shape: &mut Shape, stations: &[f64]) {
        const DASH: f64 = 3.0;
        const PERIOD: f64 = 13.0;
        let Carried::Road { footways } = self.bridge.carries else {
            return;
        };
        if !self.has_markings() || !self.has_middle_line() {
            return;
        }
        let [left, right] = self.road_edges(footways);
        let middle = left.midpoint(right);
        let length = self.way.length();
        let mut start = 0.0;
        while start < length {
            for (from, to, material) in [
                (start, start + DASH, &MARKING),
                (start + DASH, start + PERIOD, &ROAD),
            ] {
                let (from, to) = (from.min(length), to.min(length));
                if to - from < 0.01 {
                    continue;
                }
                let mut places = vec![from];
                places.extend(
                    stations
                        .iter()
                        .filter(|station| from < **station && **station < to),
                );
                places.push(to);
                // On the straight pieces of the road, not on the path that they follow.
                let on_road = |distance: f64, offset: f64| {
                    let next = stations.iter().position(|station| *station >= distance);
                    let next = next.unwrap_or(stations.len() - 1).max(1);
                    let [before, after] = [stations[next - 1], stations[next]];
                    let share = (distance - before) / (after - before);
                    let ends = [before, after].map(|station| self.way.place(station, offset, 0.0));
                    ends[0].lerp(ends[1], share)
                };
                for pair in places.windows(2) {
                    let quad = [
                        on_road(pair[0], middle + 0.06),
                        on_road(pair[1], middle + 0.06),
                        on_road(pair[1], middle - 0.06),
                        on_road(pair[0], middle - 0.06),
                    ];
                    shape.face(material, &quad, DVec3::Y);
                }
            }
            start += PERIOD;
        }
    }

    /// Both undersides go from the right to the left.
    fn add_slab_underside(&self, profile: &mut Profile) {
        if matches!(self.bridge.carries, Carried::Track) {
            return;
        }
        let Bridge { left, right, .. } = *self.bridge;
        let underside = self.layout.underside;
        if underside > self.layout.edge_top - FASCIA_HEIGHT - 0.05 {
            // The slab is no thicker than its edge.
            return;
        }
        let reach = (0.18 * (left + right)).min(1.2);
        profile.extend([
            (DVec2::new(-right + reach, underside), &DARK_CONCRETE),
            (DVec2::new(left - reach, underside), &DARK_CONCRETE),
        ]);
    }

    fn add_ribbed_underside(&self, profile: &mut Profile) {
        let Bridge {
            left, right, style, ..
        } = *self.bridge;
        let is_steel = style == BridgeStyle::SteelGirders;
        let is_track = matches!(self.bridge.carries, Carried::Track);
        let Layout {
            underside, slab, ..
        } = self.layout;
        if underside > slab - 0.15 {
            return;
        }
        let (half_width, spacing) = if is_steel { (0.2, 2.8) } else { (0.25, 1.7) };
        let margin = if is_track { 0.35 } else { 0.7 };
        let material: &'static StructureMaterial = if is_steel {
            painted(self.bridge.paint)
        } else {
            &CONCRETE
        };
        if self.level == Level::Distant {
            let [first, last] = [-right + margin, left - margin];
            profile.extend(
                [
                    (first, slab),
                    (first, underside),
                    (last, underside),
                    (last, slab),
                ]
                .map(|(offset, height)| (DVec2::new(offset, height), material)),
            );
            return;
        }
        let first = -right + margin + half_width;
        let last = left - margin - half_width;
        for center in spread(first, last, spacing) {
            let mut corners = vec![(-half_width, slab), (-half_width, underside)];
            if is_steel && self.level == Level::Full {
                // Seen from below: its lower flange, and the web behind.
                corners = vec![
                    (-0.012, slab),
                    (-0.012, underside + 0.035),
                    (-half_width, underside + 0.035),
                    (-half_width, underside),
                ];
            } else if is_steel {
                corners = vec![(-0.1, slab), (-0.1, underside)];
            }
            let mirrored: Vec<_> = corners
                .iter()
                .rev()
                .map(|(offset, height)| (-offset, *height))
                .collect();
            corners.extend(mirrored);
            let last_corner = corners.len() - 1;
            profile.extend(
                corners
                    .into_iter()
                    .enumerate()
                    .map(|(index, (offset, height))| {
                        let material = if index == last_corner {
                            &DARK_CONCRETE
                        } else {
                            material
                        };
                        (DVec2::new(center + offset, height), material)
                    }),
            );
        }
    }

    /// A thin floor between two girders or two trusses.
    fn build_hung_deck(&self, shape: &mut Shape, stations: &[f64]) {
        const GIRDER_WIDTH: f64 = 0.4;
        let Bridge { left, right, .. } = *self.bridge;
        let paint = painted(self.bridge.paint);
        let Layout {
            underside, floor, ..
        } = self.layout;
        let is_track = matches!(self.bridge.carries, Carried::Track);
        let floor_material: &'static StructureMaterial = match self.bridge.carries {
            Carried::Track => &DARK_CONCRETE,
            Carried::Road { .. } => &ROAD,
            Carried::Footpath => &PAVEMENT,
        };
        let slab_bottom = (floor - 0.2).max(underside + 0.05);
        let inner = [-right + GIRDER_WIDTH / 2.0, left - GIRDER_WIDTH / 2.0];
        let mut slab = rectangle(paint, inner, [slab_bottom, floor]);
        slab[0].1 = floor_material;
        self.way.sweep(shape, &slab, stations);
        let length = self.way.length();
        let half = match self.bridge.style {
            BridgeStyle::SteelTruss { height } => chord_half_width(height),
            _ => GIRDER_WIDTH / 2.0,
        };
        self.build_backs(shape, underside, [inner[0] + half, inner[1] - half]);
        if self.level != Level::Distant && slab_bottom - underside > 0.1 {
            for distance in spread(BEARING, length - BEARING, 2.5) {
                let corners = [(-0.1, 0), (0.1, 0), (0.1, 1), (-0.1, 1)].map(|(along, side)| {
                    self.way
                        .place(distance + along, inner[side], underside + 0.04)
                });
                let height = DVec3::Y * (slab_bottom - underside - 0.04);
                shape.prism(paint, &corners, height, [true, false]);
            }
        }
        for center in inner {
            if let BridgeStyle::SteelTruss { height } = self.bridge.style {
                self.build_truss(shape, center, height, stations);
            } else {
                let rise = if is_track { 0.75 } else { 1.0 };
                self.build_side_girder(shape, center, [underside, rise], stations);
            }
        }
    }

    /// An I section with its stiffeners.
    fn build_side_girder(
        &self,
        shape: &mut Shape,
        center: f64,
        [low, high]: [f64; 2],
        stations: &[f64],
    ) {
        let paint = painted(self.bridge.paint);
        let (half, web, flange) = (0.2, 0.015, 0.04);
        let profile = if self.level == Level::Distant {
            rectangle(paint, [center - half, center + half], [low, high])
        } else {
            closed(
                [
                    (half, high),
                    (-half, high),
                    (-half, high - flange),
                    (-web, high - flange),
                    (-web, low + flange),
                    (-half, low + flange),
                    (-half, low),
                    (half, low),
                    (half, low + flange),
                    (web, low + flange),
                    (web, high - flange),
                    (half, high - flange),
                ]
                .map(|(offset, height)| (DVec2::new(center + offset, height), paint))
                .to_vec(),
            )
        };
        self.way.sweep(shape, &profile, stations);
        let length = self.way.length();
        let around = [center - half, center + half];
        let is_distant = self.level == Level::Distant;
        for (distance, is_last) in [(0.0, false), (length, true)] {
            let flanges = [[low, low + flange], [high - flange, high]];
            let whole = [[low, high]];
            let ends: &[[f64; 2]] = if is_distant { &whole } else { &flanges };
            for heights in ends {
                let end = rectangle(paint, around, *heights);
                self.way.cap(shape, &end, distance, is_last);
            }
            if !is_distant {
                // A plate closes the web.
                let inside = if is_last { -0.03 } else { 0.03 };
                let mut stations = [distance, distance + inside];
                stations.sort_by(f64::total_cmp);
                let offsets = [around[0] + 0.01, around[1] - 0.01];
                let heights = [low + flange, high - flange];
                self.way.bar(shape, paint, offsets, heights, &stations);
            }
        }
        if is_distant {
            return;
        }
        let spacing = if self.level == Level::Full { 1.5 } else { 3.0 };
        let side = center.signum();
        for distance in spread(0.75, length - 0.75, spacing) {
            // On its outer face, between the flanges.
            let corners = [
                (-0.012, web),
                (0.012, web),
                (0.012, half - 0.02),
                (-0.012, half - 0.02),
            ]
            .map(|(along, out)| {
                self.way
                    .place(distance + along, center + side * out, low + flange)
            });
            let height = DVec3::Y * (high - low - 2.0 * flange);
            shape.prism(paint, &corners, height, [false; 2]);
        }
    }

    /// Two chords, with posts and diagonals between them.
    fn build_truss(&self, shape: &mut Shape, center: f64, height: f64, stations: &[f64]) {
        let paint = painted(self.bridge.paint);
        let half = chord_half_width(height);
        let low = self.layout.underside;
        let high = low + height;
        let offsets = [center - half, center + half];
        for heights in [[low, low + 2.0 * half], [high - 2.0 * half, high]] {
            self.way.bar(shape, paint, offsets, heights, stations);
        }
        let length = self.way.length();
        let count = (length / (height * 1.1)).round().max(2.0) as usize;
        let thin = half * 0.6;
        // Inside the chords at both ends.
        let [foot, head] = [low + half, high - half];
        let mut member = |from: (f64, f64), to: (f64, f64), width: f64| {
            let [start, end] =
                [from, to].map(|(distance, height)| self.way.place(distance, center, height));
            let along = (end - start).normalize();
            let across = self.way.leftward(from.0);
            let other = along.cross(across).normalize();
            let corners = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
                .map(|(side, up)| start + (across * side * width + other * up) * thin);
            shape.prism(paint, &corners, end - start, [true; 2]);
        };
        let place = |index: usize| half + (length - 2.0 * half) * index as f64 / count as f64;
        for index in 0..=count {
            if self.level != Level::Distant || index % count == 0 {
                member((place(index), foot), (place(index), head), 1.0);
            }
            if index < count {
                // They all lean towards the middle.
                let is_rising = index >= count / 2;
                let ends = if is_rising {
                    [foot, head]
                } else {
                    [head, foot]
                };
                // Thinner than the posts and than the next one: they would share their sides.
                let width = if index % 2 == 0 { 0.8 } else { 0.65 };
                member((place(index), ends[0]), (place(index + 1), ends[1]), width);
            }
        }
    }

    /// Ground height relative to the path at an end.
    fn foot(&self, distance: f64) -> f64 {
        self.bridge.foot - self.way.place(distance, 0.0, 0.0).y
    }

    /// Between the end of the deck and the face that the opening shows.
    fn build_abutment(&self, shape: &mut Shape, is_last: bool) {
        let length = self.way.length();
        let [first_span, .., last_span] = [
            spans(self.bridge, length)[0],
            spans(self.bridge, length)[self.bridge.piers.len()],
        ];
        let (back, front) = if is_last {
            (length, last_span[1])
        } else {
            (0.0, first_span[0])
        };
        let inward = self.way.forward(front) * if is_last { -1.0 } else { 1.0 };
        let [left, right] = self.layout.wall_offsets;
        let foot = self.foot(front);
        let is_slab_cut = self.level == Level::Full && !self.shows_bearings();
        // Up into the cut edges of the slab.
        let top = self.layout.underside + if is_slab_cut { CHAMFER } else { 0.0 };
        let at = |distance: f64, offset: f64, height: f64| self.way.place(distance, offset, height);
        let face = [
            at(front, left, foot),
            at(front, right, foot),
            at(front, right, top),
            at(front, left, top),
        ];
        shape.face(self.wall, &face, inward);
        for (offset, outward) in [(left, 1.0), (right, -1.0)] {
            let side = [
                at(back, offset, foot),
                at(front, offset, foot),
                at(front, offset, top),
                at(back, offset, top),
            ];
            shape.face(self.wall, &side, self.way.leftward(front) * outward);
        }
        if self.shows_bearings() {
            // The shelf between the girders, and the wall behind them.
            let shelf = [
                at(back, left, top),
                at(front, left, top),
                at(front, right, top),
                at(back, right, top),
            ];
            shape.face(self.wall, &shelf, DVec3::Y);
            let slab = self.bearing_wall_top();
            let count = self.pieces_across(left - right);
            for index in 0..count {
                let [from, to] = [index, index + 1]
                    .map(|index| right + (left - right) * index as f64 / count as f64);
                let wall = [
                    at(back, from, top),
                    at(back, to, top),
                    at(back, to, slab),
                    at(back, from, slab),
                ];
                shape.face(self.wall, &wall, inward);
            }
        }
    }

    fn bearing_wall_top(&self) -> f64 {
        let Layout {
            floor,
            slab,
            underside,
            ..
        } = self.layout;
        slab.min(floor - 0.1).max(underside)
    }

    /// Whether there is something to see between the deck and its supports.
    fn shows_bearings(&self) -> bool {
        self.bridge.style != BridgeStyle::ConcreteSlab
            || !matches!(self.bridge.carries, Carried::Track)
    }

    fn build_pier(&self, shape: &mut Shape, pier: &Pier) {
        const CAP_HEIGHT: f64 = 0.7;
        const COLUMN_SPACING: f64 = 3.2;
        let [left, right] = self.layout.wall_offsets;
        let (left, right) = (left - 0.35, right + 0.35);
        let foot = self.foot(pier.distance);
        let top = self.layout.underside;
        let half = pier.thickness / 2.0;
        let (way, skew) = pier_way(self.bridge, pier, &self.way);
        // With its own angle, a pier keeps its thickness and its columns whatever this angle is.
        let cosine = match pier.skew_degrees {
            Some(_) => skew.to_radians().cos(),
            None => 1.0,
        };
        let limits = pier_limits(
            self.bridge,
            pier,
            &self.way,
            BEARING + (half + 0.1) / cosine,
        );
        let (left, right) = (left.min(limits[0]), right.max(limits[1]));
        let has_visible_top = self.shows_bearings();
        match pier.kind {
            PierKind::Wall => {
                let visible = [false, has_visible_top];
                self.build_crossbeam(
                    shape,
                    &way,
                    pier.distance,
                    [half / cosine, left, right],
                    [foot, top],
                    visible,
                );
            }
            PierKind::Columns => {
                let heights = [top - CAP_HEIGHT, top];
                let visible = [true, has_visible_top];
                self.build_crossbeam(
                    shape,
                    &way,
                    pier.distance,
                    [(half + 0.1) / cosine, left, right],
                    heights,
                    visible,
                );
                let side_count = match self.level {
                    Level::Full => 14,
                    Level::Reduced => 8,
                    Level::Distant => 5,
                };
                for offset in spread(
                    right + half + 0.3,
                    left - half - 0.3,
                    COLUMN_SPACING * cosine,
                ) {
                    let ends = [foot, top - CAP_HEIGHT]
                        .map(|height| way.place(pier.distance, offset, height));
                    shape.cylinder(self.wall, ends, half, side_count, [false; 2]);
                }
            }
        }
    }

    /// In how many pieces a wall goes across a deck. Several where the path bends, to follow it.
    fn pieces_across(&self, width: f64) -> usize {
        const PIECE: f64 = 1.5;
        if self.bridge.path.len() > 2 {
            (width / PIECE).ceil().max(1.0) as usize
        } else {
            1
        }
    }

    /// A wall across the deck, that follows its underside where the path bends. `is_visible` is for its
    /// bottom and its top.
    fn build_crossbeam(
        &self,
        shape: &mut Shape,
        way: &Way,
        distance: f64,
        [half, left, right]: [f64; 3],
        heights: [f64; 2],
        is_visible: [bool; 2],
    ) {
        // The ends of a wall come to a blunt point, as if cut from one block.
        let cut = if self.level == Level::Distant {
            0.0
        } else {
            half.min(0.25)
        };
        let piece_count = self.pieces_across(left - right);
        let mut sections = vec![(right, half - cut)];
        sections.extend((0..=piece_count).map(|index| {
            let share = index as f64 / piece_count as f64;
            let offset = right + cut + (left - right - 2.0 * cut) * share;
            (offset, half)
        }));
        sections.push((left, half - cut));
        let corner = |(offset, half): (f64, f64), side: f64, height: f64| {
            way.place(distance + side * half, offset, height)
        };
        let forward = way.forward(distance);
        for pair in sections.windows(2) {
            for side in [1.0, -1.0] {
                let wall = [
                    corner(pair[0], side, heights[0]),
                    corner(pair[1], side, heights[0]),
                    corner(pair[1], side, heights[1]),
                    corner(pair[0], side, heights[1]),
                ];
                shape.face(self.wall, &wall, forward * side);
            }
            for ((height, outward), is_visible) in heights
                .into_iter()
                .zip([DVec3::NEG_Y, DVec3::Y])
                .zip(is_visible)
            {
                if is_visible {
                    let slab = [
                        corner(pair[0], 1.0, height),
                        corner(pair[1], 1.0, height),
                        corner(pair[1], -1.0, height),
                        corner(pair[0], -1.0, height),
                    ];
                    shape.face(self.wall, &slab, outward);
                }
            }
        }
        for (section, side) in [(sections[0], -1.0), (sections[sections.len() - 1], 1.0)] {
            let end = [
                corner(section, 1.0, heights[0]),
                corner(section, -1.0, heights[0]),
                corner(section, -1.0, heights[1]),
                corner(section, 1.0, heights[1]),
            ];
            shape.face(self.wall, &end, way.leftward(distance) * side);
        }
    }

    /// The walls that hold the banks beside each abutment.
    fn build_wings(&self, shape: &mut Shape) {
        if self.bridge.wing_walls == WingWalls::None {
            return;
        }
        let length = self.way.length();
        let [left, right] = self.layout.wall_offsets;
        for (distance, direction) in [(0.0, -1.0), (length, 1.0)] {
            for (offset, side) in [(left, 1.0), (right, -1.0)] {
                let outward = self.way.leftward(distance) * side;
                let back = self.way.forward(distance) * direction;
                let (along, face) = match self.bridge.wing_walls {
                    WingWalls::Splayed => (
                        (back + outward) * FRAC_1_SQRT_2,
                        (outward - back) * FRAC_1_SQRT_2,
                    ),
                    WingWalls::Along | WingWalls::None => (back, outward),
                };
                // Turned walls do not touch the deck with their whole end.
                let corner = self.way.place(distance, offset, 0.0);
                // Those in line with the deck start where its turned end does.
                let slant = match self.bridge.wing_walls {
                    WingWalls::Splayed => 0.0,
                    WingWalls::Along | WingWalls::None => {
                        let inner = offset - side * WING_THICKNESS;
                        (self.way.place(distance, inner, 0.0) - corner).dot(along)
                    }
                };
                self.build_wing(shape, corner, [along, face], slant);
            }
        }
    }

    /// `slant` is how much farther along its inner side starts.
    fn build_wing(&self, shape: &mut Shape, corner: DVec3, [along, face]: [DVec3; 2], slant: f64) {
        /// What is left of the wall where it ends.
        const LAST_HEIGHT: f64 = 1.4;
        let top = if matches!(self.bridge.carries, Carried::Track) {
            self.layout.edge_top
        } else {
            self.layout.edge_top - 0.05
        };
        let foot = self.bridge.foot - corner.y;
        let drop = top - foot - LAST_HEIGHT;
        let run = (drop * WING_SLOPE).clamp(1.0, 14.0);
        let end_top = (top - run / WING_SLOPE).max(foot + 0.3);
        // Level for a moment, then down with the bank.
        let level_length = 0.6_f64.max(slant + 0.2);
        let line = [
            (0.0, top),
            (level_length, top),
            (level_length + run, end_top),
        ];
        let place = |(distance, height): (f64, f64), depth: f64| {
            let is_start = distance == 0.0 && depth > 0.0;
            let distance = distance + if is_start { slant } else { 0.0 };
            corner + along * distance - face * depth + DVec3::Y * height
        };
        shape.weather_from(move |place: DVec3| {
            let distance = (place - corner).dot(along) - level_length;
            corner.y + top - distance.max(0.0) / WING_SLOPE
        });
        for pair in line.windows(2) {
            let feet = pair.iter().map(|(distance, _)| (*distance, foot));
            let feet: Vec<(f64, f64)> = feet.collect();
            for (depth, outward) in [(0.0, face), (WING_THICKNESS, -face)] {
                let wall = [
                    place(feet[0], depth),
                    place(feet[1], depth),
                    place(pair[1], depth),
                    place(pair[0], depth),
                ];
                shape.face(self.wall, &wall, outward);
            }
            let coping = [
                place(pair[0], 0.0),
                place(pair[1], 0.0),
                place(pair[1], WING_THICKNESS),
                place(pair[0], WING_THICKNESS),
            ];
            shape.face(self.trim, &coping, DVec3::Y);
        }
        // In line with the deck, the wall behind the beams already closes the rest.
        let near_foot = match self.bridge.wing_walls {
            WingWalls::Splayed => foot,
            // Its inner side is farther along a path that climbs.
            WingWalls::Along | WingWalls::None => self.bearing_wall_top() + 0.2 * slant.abs(),
        };
        for ((distance, height), low, outward) in
            [(line[0], near_foot, -along), (line[2], foot, along)]
        {
            let end = [
                place((distance, low), 0.0),
                place((distance, low), WING_THICKNESS),
                place((distance, height), WING_THICKNESS),
                place((distance, height), 0.0),
            ];
            shape.face(self.wall, &end, outward);
        }
    }

    fn build_arches(&self, shape: &mut Shape, rise_share: f64) {
        let length = self.way.length();
        let spans = spans(self.bridge, length);
        let crown = self.layout.underside;
        let piece_count = match self.level {
            Level::Full => 16,
            Level::Reduced => 8,
            Level::Distant => 5,
        };
        let has_ring = self.level != Level::Distant;
        let Bridge { left, right, .. } = *self.bridge;
        // Bottom of the spandrels, from one end to the other.
        let mut lower_line: Vec<(f64, f64)> = Vec::new();
        let mut springings = Vec::new();
        let mut rings = Vec::new();
        for (index, [start, end]) in spans.iter().copied().enumerate() {
            let half_span = (end - start) / 2.0;
            let rise = rise_share * 2.0 * half_span;
            let springing = (crown - rise).max(self.foot(start) + 0.1);
            springings.push(springing);
            let ring = if has_ring {
                let gap = |other: Option<&[f64; 2]>, side: usize| {
                    other.map_or(f64::MAX, |other| (other[side] - [end, start][side]).abs())
                };
                let next = gap(spans.get(index + 1), 0);
                let previous = index
                    .checked_sub(1)
                    .map_or(f64::MAX, |index| gap(spans.get(index), 1));
                let room = (next.min(previous) / 2.0 - 0.02)
                    .min(start)
                    .min(length - end);
                ARCH_RING
                    .min(room)
                    .min((self.course() - crown) * 0.8)
                    .max(0.0)
            } else {
                0.0
            };
            let curve = |extra: f64| {
                arc(half_span + extra, crown - springing + extra, piece_count)
                    .into_iter()
                    .map(|(along, up)| (start + half_span + along, springing + up))
                    .collect::<Vec<_>>()
            };
            let [inner, outer] = [curve(0.0), curve(ring)];
            let relief = if ring > 0.0 { RING_RELIEF } else { 0.0 };
            for index in 0..piece_count {
                let toward_opening = {
                    let (along, up) = midpoint(inner[index], inner[index + 1]);
                    self.way.place(start + half_span, 0.0, springing)
                        - self.way.place(along, 0.0, up)
                };
                let vault = self.across(
                    [inner[index], inner[index + 1]],
                    [left + relief, -right - relief],
                );
                shape.face(self.wall, &vault, toward_opening);
                if ring <= 0.0 {
                    continue;
                }
                for (face, back, side) in
                    [(left + relief, left, 1.0), (-right - relief, -right, -1.0)]
                {
                    let outward = self.way.leftward(start) * side;
                    let front = [
                        (inner[index], face),
                        (inner[index + 1], face),
                        (outer[index + 1], face),
                        (outer[index], face),
                    ]
                    .map(|((along, up), offset)| self.way.place(along, offset, up));
                    shape.face(self.trim, &front, outward);
                    let rim = self.across([outer[index], outer[index + 1]], [face, back]);
                    shape.face(self.trim, &rim, -toward_opening);
                }
            }
            for face in [left, -right] {
                // Under the feet of the ring.
                for (from, to) in [
                    (outer[0], inner[0]),
                    (inner[piece_count], outer[piece_count]),
                ] {
                    let foot = self.across([from, to], [face + relief * face.signum(), face]);
                    shape.face(self.trim, &foot, DVec3::NEG_Y);
                }
            }
            lower_line.extend(&outer);
            rings.push(ring);
            // The faces of the supports, below the vault.
            for (along, inward) in [(start, 1.0), (end, -1.0)] {
                let wall = self.across(
                    [(along, self.foot(along)), (along, springing)],
                    [left, -right],
                );
                shape.face(self.wall, &wall, self.way.forward(along) * inward);
            }
        }
        let last_springing = springings[springings.len() - 1];
        lower_line.insert(0, (0.0, springings[0]));
        lower_line.push((length, last_springing));
        for (offset, side) in [(left, 1.0), (-right, -1.0)] {
            let outward = |along: f64| self.way.leftward(along) * side;
            for pair in lower_line.windows(2) {
                let [(from, low), (to, next_low)] = [pair[0], pair[1]];
                let corners = [
                    (from, low),
                    (to, next_low),
                    (to, self.course()),
                    (from, self.course()),
                ]
                .map(|(along, height)| self.way.place(along, offset, height));
                shape.face(self.wall, &corners, outward(from));
            }
            // The ends of the piers and the sides of the abutments, below the vaults.
            let mut support = vec![(0.0, springings[0])];
            for (([start, end], springing), ring) in spans.iter().zip(&springings).zip(&rings) {
                support.extend([(start - ring, *springing), (*start, *springing)]);
                self.build_support_side(shape, &support, offset, outward(*start));
                support = vec![(*end, *springing), (end + ring, *springing)];
            }
            support.push((length, last_springing));
            self.build_support_side(shape, &support, offset, outward(length));
        }
    }

    /// Down from its upper line.
    fn build_support_side(
        &self,
        shape: &mut Shape,
        upper_line: &[(f64, f64)],
        offset: f64,
        outward: DVec3,
    ) {
        for pair in upper_line.windows(2) {
            let feet = [pair[0], pair[1]].map(|(along, _)| (along, self.foot(along)));
            let corners = [feet[0], feet[1], pair[1], pair[0]]
                .map(|(along, height)| self.way.place(along, offset, height));
            shape.face(self.wall, &corners, outward);
        }
    }

    /// A strip between two places of the side view, from one offset to another.
    fn across(&self, ends: [(f64, f64); 2], offsets: [f64; 2]) -> [DVec3; 4] {
        let at = |(along, height): (f64, f64), offset| self.way.place(along, offset, height);
        [
            at(ends[0], offsets[0]),
            at(ends[1], offsets[0]),
            at(ends[1], offsets[1]),
            at(ends[0], offsets[1]),
        ]
    }

    fn build_railings(&self, structure: &mut Shape, railings: &mut Shape) {
        let Bridge { left, right, .. } = *self.bridge;
        let length = self.way.length();
        let has_own_sides = matches!(
            self.bridge.style,
            BridgeStyle::SteelTrough | BridgeStyle::SteelTruss { .. }
        );
        let paint = painted(self.bridge.paint);
        let inset = if self.bridge.railing == Railing::Parapet {
            0.17
        } else {
            0.12
        };
        for offset in [left - inset, -right + inset] {
            let line = |start: f64, end: f64, offset: f64| RailingLine {
                way: &self.way,
                offset,
                height: self.layout.edge_top,
                start,
                end,
            };
            if !has_own_sides {
                // A wall belongs to the bridge.
                let target = if self.bridge.railing == Railing::Parapet {
                    &mut *structure
                } else {
                    &mut *railings
                };
                line(0.02, length - 0.02, offset).build(
                    target,
                    self.bridge.railing,
                    paint,
                    [self.wall, self.trim],
                    self.level,
                );
            }
            if let Some([start, end]) = self.bridge.screens {
                // Behind the railing, for who looks from the train.
                let behind = offset - offset.signum() * 0.17;
                line(start, end, behind).build_screen(railings, self.level);
            }
        }
    }
}

fn chord_half_width(height: f64) -> f64 {
    (height * 0.04).clamp(0.05, 0.18)
}

fn midpoint(first: (f64, f64), second: (f64, f64)) -> (f64, f64) {
    (first.0.midpoint(second.0), first.1.midpoint(second.1))
}

/// Points of an arc from one springing to the other, around the middle of its span.
fn arc(half_span: f64, rise: f64, piece_count: usize) -> Vec<(f64, f64)> {
    let rise = rise.max(0.01);
    // Taller than a half circle: a circle stretched upwards.
    let stretch = (rise / half_span).max(1.0);
    let rise = rise / stretch;
    let radius = (half_span * half_span + rise * rise) / (2.0 * rise);
    let half_angle = (half_span / radius).min(1.0).asin();
    (0..=piece_count)
        .map(|index| {
            let angle = half_angle * (2.0 * index as f64 / piece_count as f64 - 1.0);
            let up = radius * angle.cos() - (radius - rise);
            (radius * angle.sin(), up.max(0.0) * stretch)
        })
        .collect()
}
