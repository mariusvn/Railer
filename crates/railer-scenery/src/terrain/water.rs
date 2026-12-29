//! Water of the map, burned into the ground when it is imported: where it is, and how high.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use glam::{DVec2, IVec2};

use super::files::HEIGHT_STEPS;

/// Labels of the points of a grid. A body has the label `FIRST_BODY` plus its number.
const DRY: u32 = 0;
const SEA: u32 = 1;
const FIRST_BODY: u32 = 2;

/// The shore is a little above the water, and some of it is much higher: the level is the height that
/// one tenth of the shore does not reach.
const SHORE_BELOW_LEVEL: f64 = 0.1;
/// Metres between the low part and the middle of a body, beyond which it is a river that goes down.
const LARGEST_FLAT_RISE: f32 = 2.0;
/// Squares crossed by the shortest river, about 4 km. On distant ground, the banks of a pond are mixed
/// with its surface, and would make a river of it.
const LEAST_RIVER_REACHES: usize = 20;
/// Metres along each side of the squares in which a river has a single level.
// shortcut: a river goes down by small steps, visible where it is steep. Follow its axis when a
// route runs along a mountain river.
const REACH_SIZE: f64 = 200.0;
/// Two bodies that touch have the same level below this difference, in metres.
const LARGEST_STEP: f32 = 0.5;
/// Metres around 0, for the sea.
const LARGEST_SEA_LEVEL: f32 = 0.5;

/// All positions are east and north, in route coordinates.
#[derive(Default)]
pub struct WaterShapes {
    bodies: Vec<Body>,
    /// Edges of the coastlines. The sea is on their right.
    coast: Vec<[DVec2; 2]>,
}

struct Body {
    /// Outlines and islands: a point is in the water when it is inside an odd number of rings.
    edges: Vec<[DVec2; 2]>,
    minimum: DVec2,
    maximum: DVec2,
    /// On average, in metres.
    width: f64,
}

/// Points at regular places, rows from north to south.
#[derive(Clone, Copy)]
pub struct Grid {
    /// Position of the first point.
    pub west: f64,
    pub north: f64,
    pub spacing: f64,
    pub columns: usize,
    pub rows: usize,
}

/// Where a row meets an edge.
struct Crossing {
    east: f64,
    /// The edge goes towards the north.
    is_northward: bool,
}

impl Grid {
    pub fn position(&self, index: usize) -> DVec2 {
        DVec2::new(
            self.west + (index % self.columns) as f64 * self.spacing,
            self.north - (index / self.columns) as f64 * self.spacing,
        )
    }

    /// The first row strictly south of this place.
    fn row_after(&self, north: f64) -> usize {
        let row = ((self.north - north) / self.spacing).floor() + 1.0;
        row.clamp(0.0, self.rows as f64) as usize
    }

    fn column_from(&self, east: f64) -> usize {
        let column = ((east - self.west) / self.spacing).ceil();
        column.clamp(0.0, self.columns as f64) as usize
    }

    /// Of each row, sorted. An end shared by two edges is counted once when the line goes on.
    fn crossings(&self, edges: &[[DVec2; 2]]) -> Vec<Vec<Crossing>> {
        let mut rows: Vec<Vec<Crossing>> = (0..self.rows).map(|_| Vec::new()).collect();
        for &[start, end] in edges {
            let first_row = self.row_after(start.y.max(end.y));
            let end_row = self.row_after(start.y.min(end.y));
            for (row, crossings) in rows.iter_mut().enumerate().take(end_row).skip(first_row) {
                let north = self.north - row as f64 * self.spacing;
                let progress = (north - start.y) / (end.y - start.y);
                crossings.push(Crossing {
                    east: start.x + (end.x - start.x) * progress,
                    is_northward: end.y > start.y,
                });
            }
        }
        for crossings in &mut rows {
            crossings.sort_by(|first, second| first.east.total_cmp(&second.east));
        }
        rows
    }
}

impl Body {
    fn new(rings: &[Vec<DVec2>]) -> Self {
        let edges: Vec<[DVec2; 2]> = rings
            .iter()
            .flat_map(|ring| {
                let next = ring.iter().cycle().skip(1);
                ring.iter().zip(next).map(|(&start, &end)| [start, end])
            })
            .collect();
        let corners = || rings.iter().flatten().copied();
        // Of the outline only: the islands of a lagoon do not make it narrow.
        let outline = &edges[..rings.first().map_or(0, Vec::len)];
        let area: f64 = outline
            .iter()
            .map(|[start, end]| start.perp_dot(*end))
            .sum::<f64>()
            .abs()
            / 2.0;
        let perimeter: f64 = outline
            .iter()
            .map(|[start, end]| start.distance(*end))
            .sum();
        Self {
            minimum: corners().fold(DVec2::INFINITY, DVec2::min),
            maximum: corners().fold(DVec2::NEG_INFINITY, DVec2::max),
            width: 2.0 * area / perimeter,
            edges,
        }
    }
}

impl WaterShapes {
    /// The first ring of a body is its outline, the others are its islands. Rings do not repeat their
    /// first point.
    pub fn add_body(&mut self, rings: &[Vec<DVec2>]) {
        self.bodies.push(Body::new(rings));
    }

    /// The sea is on its right.
    pub fn add_coastline(&mut self, line: &[DVec2]) {
        self.coast
            .extend(line.windows(2).map(|pair| [pair[0], pair[1]]));
    }

    /// Only depends on the position of each point, except for the bodies narrower than the grid can
    /// show, which are left out.
    pub fn labels(&self, grid: &Grid) -> Vec<u32> {
        let mut labels = vec![DRY; grid.columns * grid.rows];
        self.burn_sea(grid, &mut labels);
        let low = DVec2::new(
            grid.west,
            grid.north - (grid.rows - 1) as f64 * grid.spacing,
        );
        let high = DVec2::new(
            grid.west + (grid.columns - 1) as f64 * grid.spacing,
            grid.north,
        );
        for (label, body) in (FIRST_BODY..).zip(&self.bodies) {
            if body.width < grid.spacing
                || body.minimum.cmpgt(high).any()
                || body.maximum.cmplt(low).any()
            {
                continue;
            }
            for (row, crossings) in grid.crossings(&body.edges).iter().enumerate() {
                for pair in crossings.as_chunks::<2>().0 {
                    let columns = grid.column_from(pair[0].east)..grid.column_from(pair[1].east);
                    labels[row * grid.columns..][columns].fill(label);
                }
            }
        }
        labels
    }

    /// Coastlines are not closed: which side is the sea comes from their direction.
    fn burn_sea(&self, grid: &Grid, labels: &mut [u32]) {
        if self.coast.is_empty() {
            return;
        }
        for (row, crossings) in grid.crossings(&self.coast).iter().enumerate() {
            let labels = &mut labels[row * grid.columns..][..grid.columns];
            let is_sea_in_west = match crossings.first() {
                Some(crossing) => !crossing.is_northward,
                // Nothing separates the points of this row: they are all on the same side.
                None => self.is_in_sea(grid.position(row * grid.columns)),
            };
            if is_sea_in_west {
                let end = crossings
                    .first()
                    .map_or(grid.columns, |crossing| grid.column_from(crossing.east));
                labels[..end].fill(SEA);
            }
            for (index, crossing) in crossings.iter().enumerate() {
                if crossing.is_northward {
                    let end = crossings
                        .get(index + 1)
                        .map_or(grid.columns, |next| grid.column_from(next.east));
                    labels[grid.column_from(crossing.east)..end].fill(SEA);
                }
            }
        }
    }

    /// On the right of the nearest edge. When it is the end of two of them, the one that is the most
    /// across the way there decides.
    fn is_in_sea(&self, position: DVec2) -> bool {
        const SAME_DISTANCE: f64 = 1e-6;
        let mut nearest = (f64::INFINITY, 0.0_f64);
        for [start, end] in &self.coast {
            let edge = *end - *start;
            let length = edge.length();
            if length == 0.0 {
                continue;
            }
            let from_start = position - *start;
            let along = (from_start.dot(edge) / length).clamp(0.0, length);
            let distance = from_start.distance(edge * (along / length));
            let leftwards = edge.perp_dot(from_start) / length;
            let is_nearer = distance < nearest.0 - SAME_DISTANCE
                || (distance < nearest.0 + SAME_DISTANCE && leftwards.abs() > nearest.1.abs());
            if is_nearer {
                nearest = (distance, leftwards);
            }
        }
        nearest.1 < 0.0
    }
}

/// How many points have each height, in steps of the files.
#[derive(Default)]
struct HeightCounts(BTreeMap<i32, u32>);

impl HeightCounts {
    fn add(&mut self, height: f32) {
        let step = (f64::from(height) * HEIGHT_STEPS).round() as i32;
        *self.0.entry(step).or_default() += 1;
    }

    fn include(&mut self, other: &Self) {
        for (step, count) in &other.0 {
            *self.0.entry(*step).or_default() += count;
        }
    }

    /// The height that this share of the points does not reach.
    fn at_share(&self, share: f64) -> Option<f32> {
        let total: u32 = self.0.values().sum();
        let mut left = (f64::from(total) * share) as u32;
        for (step, count) in &self.0 {
            if left < *count {
                return Some((f64::from(*step) / HEIGHT_STEPS) as f32);
            }
            left -= count;
        }
        None
    }
}

#[derive(Default)]
struct BodyHeights {
    everywhere: HeightCounts,
    shore: HeightCounts,
}

impl BodyHeights {
    fn include(&mut self, other: &Self) {
        self.everywhere.include(&other.everywhere);
        self.shore.include(&other.shore);
    }

    fn level(&self) -> Option<f32> {
        self.shore
            .at_share(SHORE_BELOW_LEVEL)
            .or_else(|| self.everywhere.at_share(SHORE_BELOW_LEVEL))
    }

    fn is_flat(&self) -> bool {
        let rise = self
            .everywhere
            .at_share(0.5)
            .zip(self.everywhere.at_share(SHORE_BELOW_LEVEL))
            .map(|(middle, low)| middle - low);
        rise.is_none_or(|rise| rise < LARGEST_FLAT_RISE)
    }
}

/// What the ground says of each body, tile after tile.
#[derive(Default)]
pub struct WaterSurvey {
    /// By label and by square, as nobody knows yet which ones are rivers.
    heights: HashMap<(u32, IVec2), BodyHeights>,
    /// Labels that touch, the smaller one first.
    contacts: BTreeSet<(u32, u32)>,
}

impl WaterSurvey {
    /// `ground` has the heights of the same points, NaN where nothing is known.
    pub fn add(&mut self, grid: &Grid, labels: &[u32], ground: &[f32]) {
        let mut previous_key = None;
        let mut group: Vec<(f32, bool)> = Vec::new();
        for (index, (&label, &height)) in labels.iter().zip(ground).enumerate() {
            let (row, column) = (index / grid.columns, index % grid.columns);
            let east = (column + 1 < grid.columns).then(|| labels[index + 1]);
            let south = (row + 1 < grid.rows).then(|| labels[index + grid.columns]);
            for other in [east, south].into_iter().flatten() {
                if other != label && other != DRY && label != DRY {
                    self.contacts.insert((label.min(other), label.max(other)));
                }
            }
            if label == DRY || height.is_nan() {
                continue;
            }
            let west = (column > 0).then(|| labels[index - 1]);
            let north = (row > 0).then(|| labels[index - grid.columns]);
            let is_shore = [east, south, west, north].contains(&Some(DRY));
            // Neighbours are nearly always in the same square: they are counted together.
            let key = Some((label, reach(grid.position(index))));
            if key != previous_key {
                self.count(previous_key, &mut group);
                previous_key = key;
            }
            group.push((height, is_shore));
        }
        self.count(previous_key, &mut group);
    }

    fn count(&mut self, key: Option<(u32, IVec2)>, group: &mut Vec<(f32, bool)>) {
        let Some(key) = key else { return };
        let heights = self.heights.entry(key).or_default();
        for (height, is_shore) in group.drain(..) {
            heights.everywhere.add(height);
            if is_shore {
                heights.shore.add(height);
            }
        }
    }

    /// One level for each group of flat bodies that touch, and one for each reach of a river.
    pub fn levels(&self) -> WaterLevels {
        let mut bodies: BTreeMap<u32, BodyHeights> = BTreeMap::new();
        let mut reach_counts: BTreeMap<u32, usize> = BTreeMap::new();
        for ((label, _), heights) in &self.heights {
            bodies.entry(*label).or_default().include(heights);
            *reach_counts.entry(*label).or_default() += 1;
        }
        let mut levels = WaterLevels::default();
        let mut own_levels: BTreeMap<u32, f32> = BTreeMap::new();
        for (label, heights) in &bodies {
            let is_river =
                *label != SEA && reach_counts[label] >= LEAST_RIVER_REACHES && !heights.is_flat();
            if !is_river && let Some(level) = heights.level() {
                own_levels.insert(*label, level);
            }
        }
        own_levels.entry(SEA).or_insert(0.0);
        for ((label, reach), heights) in &self.heights {
            if !own_levels.contains_key(label)
                && let Some(level) = heights.level()
            {
                levels.of_reaches.insert((*label, *reach), level);
            }
        }

        // Each label points to another one of its group, down to the smallest, which is itself.
        let mut parents: BTreeMap<u32, u32> =
            own_levels.keys().map(|label| (*label, *label)).collect();
        for (first, second) in &self.contacts {
            let (Some(first_level), Some(second_level)) =
                (own_levels.get(first), own_levels.get(second))
            else {
                continue;
            };
            if (first_level - second_level).abs() < LARGEST_STEP {
                let first = root(&parents, *first);
                let second = root(&parents, *second);
                parents.insert(first.max(second), first.min(second));
            }
        }
        let mut groups: BTreeMap<u32, BodyHeights> = BTreeMap::new();
        for (label, heights) in &bodies {
            if parents.contains_key(label) {
                groups
                    .entry(root(&parents, *label))
                    .or_default()
                    .include(heights);
            }
        }
        for label in own_levels.keys() {
            let group = root(&parents, *label);
            let mut level = groups
                .get(&group)
                .and_then(BodyHeights::level)
                .unwrap_or(0.0);
            // The smallest label: the sea is always at the root of its group.
            if group == SEA {
                level = level.clamp(-LARGEST_SEA_LEVEL, LARGEST_SEA_LEVEL);
            }
            levels.of_bodies.insert(*label, level);
        }
        levels
    }
}

fn root(parents: &BTreeMap<u32, u32>, mut label: u32) -> u32 {
    while parents[&label] != label {
        label = parents[&label];
    }
    label
}

fn reach(position: DVec2) -> IVec2 {
    (position / REACH_SIZE).floor().as_ivec2()
}

#[derive(Default)]
pub struct WaterLevels {
    of_bodies: HashMap<u32, f32>,
    of_reaches: HashMap<(u32, IVec2), f32>,
}

impl WaterLevels {
    /// Nothing on dry ground, and where a body has no known height.
    pub fn at(&self, label: u32, position: DVec2) -> Option<f32> {
        if label == DRY {
            return None;
        }
        let of_body = self.of_bodies.get(&label);
        of_body
            .or_else(|| self.of_reaches.get(&(label, reach(position))))
            .copied()
    }
}
