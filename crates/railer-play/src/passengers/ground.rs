//! Where passengers can stand and walk on a platform. Made once for each platform, on any thread, from the
//! same obstacles as its furniture.
//!
//! A place is given by two metres: along the segment of the track, and across, from the edge to the back.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use glam::{DVec2, DVec3, dvec2, dvec3};
use railer_scenery::platform_mesh::{LINE_END, TrackChords, extent_with_ramps, section_at};
use railer_scenery::processor_cores::map_in_parallel;
use railer_sim::format::scenery::SceneryFile;
use railer_sim::format::track::{Platform, PlatformId};
use railer_sim::track::Track;

use crate::dice::{between, roll, share};
use crate::platform_furniture::{
    BuildingAreas, PlacedPiece, Triangle, enters_box, list_obstacles, signal_box,
};
use crate::scenery_objects::ObjectShapes;

const CELL: f64 = 0.4;
/// Metres between two cross-sections of a platform.
const SECTION_STEP: f64 = 2.0;
/// Around a person.
const BODY_RADIUS: f64 = 0.28;
/// Of someone, above the platform. Lower than `LOWEST`, a thing is a step or a kerb.
const BODY_HEIGHT: f64 = 1.9;
const LOWEST_OBSTACLE: f64 = 0.15;
/// Metres across where nobody waits, from the edge and from the back.
const WAITING_FRONT: f64 = LINE_END + 0.3;
const WAITING_BACK: f64 = 0.35;
/// The same where the platform is narrow, as half of an old island.
const NARROW_WAITING_BACK: f64 = 0.15;
const NARROW_WIDTH: f64 = 2.2;
/// Metres between those who wait.
const LEAST_GAP: f64 = 0.75;
/// Metres across where people walk, from the edge.
const WALKING_FRONT: f64 = LINE_END + 0.15;
/// Metres between two changes of mind of someone who walks.
const CASUAL_STEP: f64 = 5.0;
const MOST_PLACES: usize = 70;
/// How much longer a way seems when it goes over the line, and beside something.
const EDGE_COST: u32 = 5;
const TIGHT_COST: u32 = 2;
const STRAIGHT_STEP: u32 = 10;
const DIAGONAL_STEP: u32 = 14;

#[derive(Clone, Copy)]
struct GroundSection {
    edge: DVec3,
    outward: DVec3,
    width: f64,
}

/// Where someone waits, standing or on a bench.
#[derive(Clone, Copy, Debug)]
pub struct WaitingPlace {
    /// On the platform, in front of the seat if there is one.
    pub stand: DVec2,
    pub seat: Option<Seat>,
}

/// In the world.
#[derive(Clone, Copy, Debug)]
pub struct Seat {
    pub position: DVec3,
    /// Radians around Y.
    pub heading: f64,
}

pub struct PlatformGround {
    pub platform: PlatformId,
    pub station: String,
    /// Between the ramps.
    pub start: f64,
    pub end: f64,
    /// Every `SECTION_STEP` metres from the foot of the first ramp to that of the last one.
    sections: Vec<GroundSection>,
    first: f64,
    last: f64,
    /// By columns along the platform, then from the edge to the back.
    is_blocked: Vec<bool>,
    /// Of a step into each cell, from 1.
    costs: Vec<u32>,
    rows: usize,
    /// Those where someone can wait.
    pub places: Vec<WaitingPlace>,
    /// Platforms of its station.
    pub station_platform_count: usize,
}

/// One for each platform of the track. `pieces` are those of `place_all_pieces`.
pub fn survey_platforms(
    track: &Track,
    chords: &TrackChords,
    scenery: &SceneryFile,
    shapes: &ObjectShapes,
    signal_feet: &[DVec3],
    pieces: &[Vec<PlacedPiece>],
) -> Vec<PlatformGround> {
    let areas = BuildingAreas::new(scenery);
    let platforms: Vec<(&Platform, &[PlacedPiece])> = track
        .platforms()
        .iter()
        .enumerate()
        .map(|(index, platform)| (platform, pieces.get(index).map_or(&[][..], Vec::as_slice)))
        .collect();
    map_in_parallel(&platforms, |(platform, pieces)| {
        let mut obstacles = list_obstacles(track, chords, platform, scenery, &areas, shapes);
        obstacles.extend(signal_feet.iter().flat_map(|foot| signal_box(*foot)));
        PlatformGround::new(track, chords, platform, &obstacles, pieces)
    })
    .into_iter()
    .flatten()
    .collect()
}

impl PlatformGround {
    /// Nothing for a platform whose segment does not exist.
    pub fn new(
        track: &Track,
        chords: &TrackChords,
        platform: &Platform,
        obstacles: &[Triangle],
        pieces: &[PlacedPiece],
    ) -> Option<Self> {
        let segment = track.segment(platform.segment)?;
        let [first, last] = extent_with_ramps(platform, segment);
        let section_count = ((last - first) / SECTION_STEP).ceil().max(1.0) as usize + 1;
        let sections: Vec<GroundSection> = (0..section_count)
            .map(|index| {
                let distance = first + (last - first) * index as f64 / (section_count - 1) as f64;
                let section = section_at(track, chords, platform, segment, distance);
                GroundSection {
                    edge: section.edge,
                    outward: section.outward,
                    width: section.width,
                }
            })
            .collect();
        let widest = sections
            .iter()
            .map(|section| section.width)
            .fold(0.0, f64::max);
        let rows = (widest / CELL).ceil().max(1.0) as usize;
        let columns = ((last - first) / CELL).ceil().max(1.0) as usize;
        let mut ground = Self {
            platform: platform.id,
            station: platform.station.clone(),
            start: platform.start_distance,
            end: platform.end_distance,
            sections,
            first,
            last,
            is_blocked: vec![false; rows * columns],
            costs: Vec::new(),
            rows,
            places: Vec::new(),
            station_platform_count: track
                .platforms()
                .iter()
                .filter(|other| other.station == platform.station)
                .count(),
        };
        for column in 0..columns {
            let width = ground.section(ground.middle([column, 0]).x).width;
            for row in 0..rows {
                if (row as f64 + 0.5) * CELL + BODY_RADIUS * 0.5 > width {
                    ground.is_blocked[column * rows + row] = true;
                }
            }
        }
        for triangle in obstacles {
            ground.block_triangle(triangle);
        }
        for piece in pieces {
            let (middle, half_sizes) = piece.footprint();
            ground.block_rectangle(ground.locate(middle), DVec2::from(half_sizes) + BODY_RADIUS);
        }
        ground.costs = (0..rows * columns)
            .map(|cell| ground.find_cost([cell / rows, cell % rows]))
            .collect();
        ground.add_seats(pieces);
        ground.choose_places();
        Some(ground)
    }

    fn section(&self, along: f64) -> GroundSection {
        let count = self.sections.len() - 1;
        let step = ((along - self.first) / (self.last - self.first)).clamp(0.0, 1.0) * count as f64;
        let index = (step as usize).min(count - 1);
        let share = step - index as f64;
        let (from, to) = (&self.sections[index], &self.sections[index + 1]);
        GroundSection {
            edge: from.edge.lerp(to.edge, share),
            outward: from
                .outward
                .lerp(to.outward, share)
                .normalize_or(from.outward),
            width: from.width + (to.width - from.width) * share,
        }
    }

    /// On the surface, in the world.
    pub fn position(&self, place: DVec2) -> DVec3 {
        let section = self.section(place.x);
        section.edge + section.outward * place.y
    }

    /// Level unit vector from the back of the platform to the track.
    pub fn towards_track(&self, along: f64) -> DVec3 {
        -self.section(along).outward
    }

    pub fn width(&self, along: f64) -> f64 {
        self.section(along).width
    }

    pub fn middle_position(&self) -> DVec3 {
        self.position(dvec2(f64::midpoint(self.start, self.end), 0.0))
    }

    pub fn length(&self) -> f64 {
        self.end - self.start
    }

    /// The opposite of `position`, for a place anywhere near the platform.
    pub fn locate(&self, position: DVec3) -> DVec2 {
        let step = (self.last - self.first) / (self.sections.len() - 1) as f64;
        let plan = |vector: DVec3| dvec2(vector.x, vector.z);
        let (_, place) = self
            .sections
            .windows(2)
            .enumerate()
            .map(|(index, pair)| {
                let chord = plan(pair[1].edge - pair[0].edge);
                let offset = plan(position - pair[0].edge);
                let share = (offset.dot(chord) / chord.length_squared()).clamp(0.0, 1.0);
                let across = offset - chord * share;
                let along = self.first + (index as f64 + share) * step;
                let signed = across.dot(plan(pair[0].outward));
                (across.length_squared(), dvec2(along, signed))
            })
            .min_by(|(first, _), (second, _)| first.total_cmp(second))
            .unwrap_or((0.0, DVec2::ZERO));
        place
    }

    /// The feet of the ramps, where the platform can be left on foot.
    pub fn exits(&self) -> [DVec2; 2] {
        [self.first + 0.3, self.last - 0.3]
            .map(|along| dvec2(along, self.section(along).width * 0.5))
    }

    fn columns(&self) -> usize {
        self.is_blocked.len() / self.rows
    }

    fn cell(&self, place: DVec2) -> [usize; 2] {
        let index =
            |metres: f64, count: usize| ((metres / CELL).floor().max(0.0) as usize).min(count - 1);
        [
            index(place.x - self.first, self.columns()),
            index(place.y, self.rows),
        ]
    }

    fn middle(&self, [column, row]: [usize; 2]) -> DVec2 {
        dvec2(
            self.first + (column as f64 + 0.5) * CELL,
            (row as f64 + 0.5) * CELL,
        )
    }

    fn is_cell_blocked(&self, [column, row]: [usize; 2]) -> bool {
        self.is_blocked[column * self.rows + row]
    }

    fn block_rectangle(&mut self, middle: DVec2, half_sizes: DVec2) {
        let (low, high) = (middle - half_sizes, middle + half_sizes);
        if high.x < self.first || low.x > self.last || high.y < 0.0 {
            return;
        }
        let ([first_column, first_row], [last_column, last_row]) =
            (self.cell(low), self.cell(high));
        for column in first_column..=last_column {
            for row in first_row..=last_row {
                let place = self.middle([column, row]);
                if place.cmpge(low).all() && place.cmple(high).all() {
                    self.is_blocked[column * self.rows + row] = true;
                }
            }
        }
    }

    fn block_triangle(&mut self, triangle: &Triangle) {
        let middle = (triangle[0] + triangle[1] + triangle[2]) / 3.0;
        let along = self.locate(middle).x;
        let section = self.section(along);
        let direction = DVec3::Y.cross(section.outward);
        // The segment may run the other way.
        let forward = (self.position(dvec2(self.last, 0.0))
            - self.position(dvec2(self.first, 0.0)))
        .dot(direction)
        .signum();
        let corners = triangle.map(|corner| {
            let offset = corner - section.edge;
            dvec3(
                along + offset.dot(direction) * forward,
                offset.y,
                offset.dot(section.outward),
            )
        });
        let low = corners[0].min(corners[1]).min(corners[2]);
        let high = corners[0].max(corners[1]).max(corners[2]);
        let is_away = high.y < LOWEST_OBSTACLE
            || low.y > BODY_HEIGHT
            || high.x < self.first
            || low.x > self.last
            || high.z < 0.0
            || low.z > self.rows as f64 * CELL + BODY_RADIUS;
        if is_away {
            return;
        }
        let [first_column, first_row] = self.cell(dvec2(low.x, low.z) - BODY_RADIUS);
        let [last_column, last_row] = self.cell(dvec2(high.x, high.z) + BODY_RADIUS);
        for column in first_column..=last_column {
            for row in first_row..=last_row {
                let place = self.middle([column, row]);
                let box_low = dvec3(
                    place.x - BODY_RADIUS,
                    LOWEST_OBSTACLE,
                    place.y - BODY_RADIUS,
                );
                let box_high = dvec3(place.x + BODY_RADIUS, BODY_HEIGHT, place.y + BODY_RADIUS);
                let cell = column * self.rows + row;
                if !self.is_blocked[cell] && enters_box(corners, box_low, box_high) {
                    self.is_blocked[cell] = true;
                }
            }
        }
    }

    /// Those of the benches that can be reached.
    fn add_seats(&mut self, pieces: &[PlacedPiece]) {
        for seat in pieces.iter().flat_map(PlacedPiece::seats) {
            let front = DVec3::new(seat.heading.sin(), 0.0, seat.heading.cos());
            let stand = self.locate(seat.position + front * seat.reach);
            if self.is_free(stand) {
                self.places.push(WaitingPlace {
                    stand,
                    seat: Some(Seat {
                        position: seat.position,
                        heading: seat.heading,
                    }),
                });
            }
        }
    }

    /// Scattered, more of them around the middle of the platform.
    fn choose_places(&mut self) {
        let seed = u64::from(self.platform.0);
        let reachable = self.reachable_cells();
        let mut candidates: Vec<(f64, DVec2)> = (0..self.is_blocked.len())
            .filter(|cell| reachable[*cell])
            .filter_map(|cell| {
                let jitter = |axis: u64| (share(&[seed, cell as u64, axis]) - 0.5) * CELL;
                let place =
                    self.middle([cell / self.rows, cell % self.rows]) + dvec2(jitter(1), jitter(2));
                let width = self.width(place.x);
                let back = if width < NARROW_WIDTH {
                    NARROW_WAITING_BACK
                } else {
                    WAITING_BACK
                };
                let is_inside = place.x > self.start + 1.0
                    && place.x < self.end - 1.0
                    && place.y > WAITING_FRONT
                    && place.y < width - back;
                let from_middle = (2.0 * (place.x - self.start) / self.length() - 1.0).abs();
                let rank = share(&[seed, cell as u64, 3]) * (1.0 + from_middle);
                is_inside.then_some((rank, place))
            })
            .collect();
        candidates.sort_by(|(first, _), (second, _)| first.total_cmp(second));
        for (_, stand) in candidates {
            if self.places.len() == MOST_PLACES {
                break;
            }
            let is_apart = |other: &WaitingPlace| other.stand.distance(stand) > LEAST_GAP;
            if self.places.iter().all(is_apart) {
                self.places.push(WaitingPlace { stand, seat: None });
            }
        }
    }

    /// From one of the two exits.
    fn reachable_cells(&self) -> Vec<bool> {
        let mut is_reached = vec![false; self.is_blocked.len()];
        let mut waiting: Vec<[usize; 2]> = self
            .exits()
            .into_iter()
            .filter_map(|exit| self.nearest_free(exit))
            .collect();
        while let Some(cell) = waiting.pop() {
            let index = cell[0] * self.rows + cell[1];
            if !std::mem::replace(&mut is_reached[index], true) {
                waiting.extend(self.neighbours(cell).map(|(neighbour, _)| neighbour));
            }
        }
        is_reached
    }

    fn nearest_free(&self, place: DVec2) -> Option<[usize; 2]> {
        let [column, row] = self.cell(place);
        let columns = self.columns();
        (0..columns.min(12))
            .flat_map(|reach| {
                let low = column.saturating_sub(reach);
                let high = (column + reach).min(columns - 1);
                let sides = if reach == 0 {
                    vec![low]
                } else {
                    vec![low, high]
                };
                sides
                    .into_iter()
                    .flat_map(move |column| (0..self.rows).map(move |row| [column, row]))
            })
            .filter(|cell| !self.is_cell_blocked(*cell))
            .min_by_key(|cell| (cell[0].abs_diff(column), cell[1].abs_diff(row)))
    }

    /// Free, with the length of the step to each one.
    fn neighbours(&self, [column, row]: [usize; 2]) -> impl Iterator<Item = ([usize; 2], u32)> {
        let (columns, rows) = (self.columns() as isize, self.rows as isize);
        let at = move |across: isize, along: isize| {
            let (column, row) = (column as isize + along, row as isize + across);
            let is_inside = (0..columns).contains(&column) && (0..rows).contains(&row);
            is_inside.then_some([column as usize, row as usize])
        };
        let is_free =
            move |across, along| at(across, along).filter(|cell| !self.is_cell_blocked(*cell));
        (-1..=1).flat_map(move |along: isize| {
            (-1..=1).filter_map(move |across: isize| {
                if along == 0 && across == 0 {
                    return None;
                }
                let cell = is_free(across, along)?;
                if along != 0 && across != 0 {
                    // No corner is cut.
                    is_free(across, 0)?;
                    is_free(0, along)?;
                    return Some((cell, DIAGONAL_STEP));
                }
                Some((cell, STRAIGHT_STEP))
            })
        })
    }

    fn cost_of(&self, [column, row]: [usize; 2]) -> u32 {
        self.costs[column * self.rows + row]
    }

    fn find_cost(&self, cell: [usize; 2]) -> u32 {
        let place = self.middle(cell);
        let is_tight = self.neighbours(cell).count() < 8;
        if place.y < LINE_END {
            EDGE_COST
        } else if is_tight {
            TIGHT_COST
        } else {
            1
        }
    }

    /// The places to walk through, the last one included and the first one left out. Goes straight to
    /// the end when there is no way.
    pub fn find_way(&self, from: DVec2, to: DVec2) -> Vec<DVec2> {
        let (Some(start), Some(goal)) = (self.nearest_free(from), self.nearest_free(to)) else {
            return vec![to];
        };
        let index = |[column, row]: [usize; 2]| column * self.rows + row;
        let estimate = |cell: [usize; 2]| {
            let (along, across) = (cell[0].abs_diff(goal[0]), cell[1].abs_diff(goal[1]));
            let diagonal = along.min(across) as u32;
            (along.max(across) as u32 - diagonal) * STRAIGHT_STEP + diagonal * DIAGONAL_STEP
        };
        let mut costs = vec![u32::MAX; self.is_blocked.len()];
        let mut previous = vec![usize::MAX; self.is_blocked.len()];
        let mut waiting = BinaryHeap::new();
        costs[index(start)] = 0;
        waiting.push(Reverse((estimate(start), start)));
        while let Some(Reverse((_, cell))) = waiting.pop() {
            if cell == goal {
                break;
            }
            for (neighbour, step) in self.neighbours(cell) {
                let cost = costs[index(cell)] + step * self.cost_of(neighbour);
                if cost < costs[index(neighbour)] {
                    costs[index(neighbour)] = cost;
                    previous[index(neighbour)] = index(cell);
                    waiting.push(Reverse((cost + estimate(neighbour), neighbour)));
                }
            }
        }
        if costs[index(goal)] == u32::MAX {
            return vec![to];
        }
        let mut cells = vec![goal];
        while let Some(&cell) = cells.last()
            && cell != start
        {
            let before = previous[index(cell)];
            cells.push([before / self.rows, before % self.rows]);
        }
        cells.reverse();
        self.straightened(from, &cells, to)
    }

    /// The same, as a person would: on a line of their own rather than on the shortest one, like nobody
    /// else. `chance` is that of the person.
    pub fn find_casual_way(&self, from: DVec2, to: DVec2, chance: u64) -> Vec<DVec2> {
        let mut way = Vec::new();
        let mut here = from;
        let liked = share(&[chance, 1]);
        for (corner, target) in self.find_way(from, to).into_iter().enumerate() {
            let length = here.distance(target);
            let count = (length / CASUAL_STEP).floor() as usize;
            let start = here;
            for index in 1..=count {
                let question = [chance, corner as u64, index as u64];
                let along = (index as f64 - 0.5 + 0.4 * share(&question)) / count as f64;
                let straight = start.lerp(target, along.min(0.97));
                let room = (self.width(straight.x) - WAITING_BACK - WALKING_FRONT).max(0.0);
                let wander = between(&[question[0], question[1], question[2], 1], -0.3, 0.3);
                // Both ways beside each other, each one on their right, more or less.
                let side = if (target.x > start.x) == self.is_right_at_back() {
                    0.45
                } else {
                    0.0
                };
                let across =
                    WALKING_FRONT + ((side + 0.55 * liked) * room + wander).clamp(0.0, room);
                let place = dvec2(straight.x, across);
                let is_open = self.is_free(place)
                    && self.line_cost(here, place).is_some()
                    && self.line_cost(place, target).is_some();
                if is_open {
                    way.push(place);
                    here = place;
                }
            }
            way.push(target);
            here = target;
        }
        way
    }

    /// For someone who walks towards the end: where their right is.
    fn is_right_at_back(&self) -> bool {
        let ahead = self.position(dvec2(self.last, 0.0)) - self.position(dvec2(self.first, 0.0));
        let right = ahead.cross(DVec3::Y);
        right.dot(self.section(f64::midpoint(self.first, self.last)).outward) > 0.0
    }

    /// Skips the cells that a straight line can replace without costing more.
    fn straightened(&self, from: DVec2, cells: &[[usize; 2]], to: DVec2) -> Vec<DVec2> {
        let mut way = Vec::new();
        let mut here = from;
        let mut next = 0;
        while next < cells.len() {
            let mut farthest = next;
            let mut cost = 0.0;
            let mut before = here;
            for (index, cell) in cells.iter().enumerate().skip(next) {
                let place = self.middle(*cell);
                cost += before.distance(place) * f64::from(self.cost_of(*cell));
                before = place;
                if self
                    .line_cost(here, place)
                    .is_some_and(|line_cost| line_cost <= cost * 1.05 + 0.2)
                {
                    farthest = index;
                }
            }
            here = self.middle(cells[farthest]);
            way.push(here);
            next = farthest + 1;
        }
        // The last one is the middle of the cell of the end.
        way.pop();
        way.push(to);
        way
    }

    /// Whether someone can go straight from one place to the other.
    pub fn is_open(&self, from: DVec2, to: DVec2) -> bool {
        self.line_cost(from, to).is_some()
    }

    /// Nothing when something is in the way.
    fn line_cost(&self, from: DVec2, to: DVec2) -> Option<f64> {
        let length = from.distance(to);
        let steps = (length / (CELL * 0.5)).ceil().max(1.0) as usize;
        let mut cost = 0.0;
        for step in 0..=steps {
            let cell = self.cell(from.lerp(to, step as f64 / steps as f64));
            if self.is_cell_blocked(cell) {
                return None;
            }
            cost += f64::from(self.cost_of(cell));
        }
        Some(cost * length / (steps + 1) as f64)
    }

    /// Whether someone fits there.
    pub fn is_free(&self, place: DVec2) -> bool {
        place.y > 0.0
            && (self.first..=self.last).contains(&place.x)
            && !self.is_cell_blocked(self.cell(place))
    }

    /// Of the whole platform, for the choices made there.
    pub fn seed(&self) -> u64 {
        roll(&[0x706c_6174, u64::from(self.platform.0)])
    }
}
