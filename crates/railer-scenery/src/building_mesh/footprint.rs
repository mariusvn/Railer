//! Shapes seen from above: cleaning, triangles, offsets and cutting. Points are east and north, in
//! metres, and the inside of a shape is on the left of its edges.

use glam::DVec2;

const SHORTEST_EDGE: f64 = 0.05;
/// A corner closer than this to the line between its neighbours is removed.
const FLATTEST_CORNER: f64 = 0.03;
/// Square metres.
const SMALLEST_AREA: f64 = 1.0;
const ROUNDING: f64 = 1e-9;

/// Share of its smallest box that a building must fill to have a single roof.
const FILL_OF_ONE_WING: f64 = 0.92;
const MOST_WINGS: usize = 4;
const NARROWEST_WING: f64 = 1.2;
/// Square metres.
const SMALLEST_WING: f64 = 3.0;
/// Share of the whole area that a cut must gain in filled boxes.
const LEAST_GAIN_OF_CUT: f64 = 0.03;

/// The outline turns counter-clockwise and the holes clockwise. Nothing crosses.
#[derive(Clone)]
pub struct Footprint {
    pub outline: Vec<DVec2>,
    pub holes: Vec<Vec<DVec2>>,
}

impl Footprint {
    /// Accepts rings turning either way. An outline that crosses itself becomes its convex hull, and
    /// faulty holes are filled. Nothing when the building is too small to be seen.
    pub fn clean(outline: &[DVec2], holes: &[Vec<DVec2>]) -> Option<Self> {
        let mut outline = simplified(outline);
        if crosses_itself(&outline) {
            outline = simplified(&convex_hull(&outline));
        }
        if signed_area(&outline).abs() < SMALLEST_AREA {
            return None;
        }
        if signed_area(&outline) < 0.0 {
            outline.reverse();
        }
        let mut kept_holes: Vec<Vec<DVec2>> = Vec::new();
        for hole in holes {
            let mut hole = simplified(hole);
            let is_usable = signed_area(&hole).abs() >= SMALLEST_AREA
                && !crosses_itself(&hole)
                && contains(&outline, hole[0])
                && !rings_cross(&hole, &outline)
                && kept_holes
                    .iter()
                    .all(|kept| !rings_cross(&hole, kept) && !contains(kept, hole[0]));
            if !is_usable {
                continue;
            }
            if signed_area(&hole) > 0.0 {
                hole.reverse();
            }
            kept_holes.push(hole);
        }
        Some(Self {
            outline,
            holes: kept_holes,
        })
    }

    pub fn rings(&self) -> impl Iterator<Item = &Vec<DVec2>> {
        std::iter::once(&self.outline).chain(&self.holes)
    }

    pub fn area(&self) -> f64 {
        self.rings().map(|ring| signed_area(ring)).sum()
    }

    /// Every wall moved inwards. Nothing when the shape is too narrow.
    pub fn inset(&self, distance: f64) -> Option<Self> {
        let mut rings: Vec<Vec<DVec2>> = self
            .rings()
            .map(|ring| offset_ring(ring, &vec![-distance; ring.len()]))
            .collect();
        let is_sound = rings.iter().enumerate().all(|(index, ring)| {
            (signed_area(ring) > 0.0) == (index == 0)
                && !crosses_itself(ring)
                && rings[..index].iter().all(|other| !rings_cross(ring, other))
        });
        let outline = rings.remove(0);
        (is_sound && signed_area(&outline) < signed_area(&self.outline)).then_some(Self {
            outline,
            holes: rings,
        })
    }

    /// Counter-clockwise triangles that cover the shape without its holes.
    pub fn triangles(&self) -> Vec<[DVec2; 3]> {
        let points: Vec<DVec2> = self.rings().flatten().copied().collect();
        let mut chain = self.joined_rings(&points);
        let mut triangles = Vec::new();
        while chain.len() >= 3 {
            let count = chain.len();
            let corners = |index: usize| {
                [
                    points[chain[(index + count - 1) % count]],
                    points[chain[index]],
                    points[chain[(index + 1) % count]],
                ]
            };
            let is_ear = |&index: &usize| {
                let triangle = corners(index);
                turn(triangle) > ROUNDING
                    && chain.iter().all(|&other| {
                        let point = points[other];
                        triangle.contains(&point) || !is_in_triangle(triangle, point)
                    })
            };
            let removed = if let Some(ear) = (0..count).find(is_ear) {
                triangles.push(corners(ear));
                ear
            } else if let Some(flat) =
                (0..count).find(|&index| turn(corners(index)).abs() <= ROUNDING)
            {
                flat
            } else {
                break;
            };
            chain.remove(removed);
        }
        triangles
    }

    /// Indices of one ring that goes around everything, along bridges between the outline and the
    /// holes.
    fn joined_rings(&self, points: &[DVec2]) -> Vec<usize> {
        let mut first = 0;
        let mut rings: Vec<Vec<usize>> = Vec::new();
        for ring in self.rings() {
            rings.push((first..first + ring.len()).collect());
            first += ring.len();
        }
        let mut edges: Vec<(usize, usize)> = rings.iter().flat_map(|ring| edges_of(ring)).collect();
        let mut chain = rings.remove(0);
        let mut bridged: Vec<usize> = Vec::new();
        while !rings.is_empty() {
            let mut bridges: Vec<(f64, usize, usize)> = chain
                .iter()
                .filter(|corner| !bridged.contains(corner))
                .flat_map(|&from| {
                    rings
                        .iter()
                        .flatten()
                        .map(move |&to| (points[from].distance_squared(points[to]), from, to))
                })
                .collect();
            bridges.sort_by(|first, second| first.0.total_cmp(&second.0));
            let clear_bridge = bridges.into_iter().find(|&(_, from, to)| {
                edges.iter().all(|&(start, end)| {
                    [start, end]
                        .iter()
                        .any(|corner| [from, to].contains(corner))
                        || !segments_touch(points[from], points[to], points[start], points[end])
                })
            });
            let Some((_, from, to)) = clear_bridge else {
                break;
            };
            let Some(ring_index) = rings.iter().position(|ring| ring.contains(&to)) else {
                break;
            };
            let mut ring = rings.remove(ring_index);
            let landing = ring.iter().position(|&corner| corner == to).unwrap_or(0);
            ring.rotate_left(landing);
            ring.push(to);
            ring.push(from);
            let departure = chain.iter().position(|&corner| corner == from).unwrap_or(0);
            let end_of_chain = chain.split_off(departure + 1);
            chain.extend(ring);
            chain.extend(end_of_chain);
            bridged.extend([from, to]);
            edges.push((from, to));
        }
        chain
    }
}

/// From each point to the next one, back to the first at the end.
pub fn edges_of<T: Copy>(ring: &[T]) -> impl Iterator<Item = (T, T)> {
    ring.iter()
        .copied()
        .zip(ring.iter().copied().cycle().skip(1))
}

/// Positive when the ring turns counter-clockwise.
pub fn signed_area(ring: &[DVec2]) -> f64 {
    // Relative to a corner: route coordinates are too large to be multiplied together.
    let Some(&origin) = ring.first() else {
        return 0.0;
    };
    edges_of(ring)
        .map(|(start, end)| (start - origin).perp_dot(end - origin))
        .sum::<f64>()
        * 0.5
}

pub fn contains(ring: &[DVec2], point: DVec2) -> bool {
    let crossed_count = edges_of(ring)
        .filter(|(start, end)| {
            (start.y > point.y) != (end.y > point.y)
                && point.x < start.x + (point.y - start.y) / (end.y - start.y) * (end.x - start.x)
        })
        .count();
    crossed_count % 2 == 1
}

pub fn is_convex(ring: &[DVec2]) -> bool {
    (0..ring.len()).all(|index| {
        turn([
            ring[index],
            ring[(index + 1) % ring.len()],
            ring[(index + 2) % ring.len()],
        ]) >= -ROUNDING
    })
}

/// Keeps the side of a convex shape where `direction · point` is at most `limit`.
pub fn clipped(ring: &[DVec2], direction: DVec2, limit: f64) -> Vec<DVec2> {
    let mut kept = Vec::new();
    for (start, end) in edges_of(ring) {
        let start_excess = direction.dot(start) - limit;
        let end_excess = direction.dot(end) - limit;
        if start_excess <= 0.0 {
            kept.push(start);
        }
        if (start_excess <= 0.0) != (end_excess <= 0.0) {
            kept.push(start + (end - start) * (start_excess / (start_excess - end_excess)));
        }
    }
    kept
}

/// Moves each edge outwards by its own distance. Keeps the number of corners.
pub fn offset_ring(ring: &[DVec2], distances: &[f64]) -> Vec<DVec2> {
    let count = ring.len();
    (0..count)
        .map(|index| {
            let previous = (index + count - 1) % count;
            let corner = ring[index];
            let first_normal = outward(ring[previous], corner);
            let second_normal = outward(corner, ring[(index + 1) % count]);
            let (first_distance, second_distance) = (distances[previous], distances[index]);
            let sine = first_normal.perp_dot(second_normal);
            if sine.abs() < 0.2 {
                let direction = (first_normal + second_normal).normalize_or(first_normal);
                return corner + direction * (first_distance + second_distance) * 0.5;
            }
            let to_corner = DVec2::new(
                first_distance * second_normal.y - second_distance * first_normal.y,
                second_distance * first_normal.x - first_distance * second_normal.x,
            ) / sine;
            let longest = 3.0 * first_distance.abs().max(second_distance.abs());
            corner + to_corner.clamp_length_max(longest)
        })
        .collect()
}

/// Of an edge, to its right.
pub fn outward(start: DVec2, end: DVec2) -> DVec2 {
    -(end - start).normalize_or(DVec2::X).perp()
}

/// The box around a shape with the smallest area.
#[derive(Clone, Copy)]
pub struct SurroundingBox {
    /// Along its longest sides.
    pub axis: DVec2,
    pub length: f64,
    pub width: f64,
}

impl SurroundingBox {
    pub fn around(ring: &[DVec2]) -> Self {
        edges_of(ring)
            .map(|(start, end)| {
                let axis = (end - start).normalize_or(DVec2::X);
                let (along, across) = (extent(ring, axis), extent(ring, axis.perp()));
                let (length, width) = (along.1 - along.0, across.1 - across.0);
                if length >= width {
                    Self {
                        axis,
                        length,
                        width,
                    }
                } else {
                    Self {
                        axis: axis.perp(),
                        length: width,
                        width: length,
                    }
                }
            })
            .min_by(|first, second| first.area().total_cmp(&second.area()))
            .unwrap_or(Self {
                axis: DVec2::X,
                length: 0.0,
                width: 0.0,
            })
    }

    pub fn area(&self) -> f64 {
        self.length * self.width
    }
}

/// Smallest and largest position of the points along a direction.
pub fn extent(points: &[DVec2], direction: DVec2) -> (f64, f64) {
    points
        .iter()
        .map(|point| direction.dot(*point))
        .fold((f64::INFINITY, f64::NEG_INFINITY), |known, position| {
            (known.0.min(position), known.1.max(position))
        })
}

/// A part of a building with its own roof.
#[derive(Clone)]
pub struct Wing {
    pub outline: Vec<DVec2>,
    /// For each edge, whether it only exists because the building was cut there.
    pub is_cut: Vec<bool>,
}

impl Wing {
    /// Leaves out the edges that are too short.
    fn new(corners: &[(DVec2, bool)]) -> Self {
        let (outline, is_cut) = edges_of(corners)
            .filter(|(corner, next)| corner.0.distance(next.0) >= SHORTEST_EDGE)
            .map(|(corner, _)| corner)
            .unzip();
        Self { outline, is_cut }
    }

    /// Area, as a share of the surrounding box, times area.
    fn filling(&self) -> f64 {
        let area = signed_area(&self.outline);
        area * area / SurroundingBox::around(&self.outline).area()
    }
}

/// Cuts an L, a T or a U into nearly rectangular wings, along the extension of its walls. The first one
/// is the main body. The others are attached by the whole length of their last edge.
pub fn split_into_wings(outline: &[DVec2]) -> Vec<Wing> {
    let mut main = Wing {
        outline: outline.to_vec(),
        is_cut: vec![false; outline.len()],
    };
    let mut wings = Vec::new();
    while wings.len() + 1 < MOST_WINGS {
        let area = signed_area(&main.outline);
        let filling = main.filling();
        if filling > FILL_OF_ONE_WING * area {
            break;
        }
        let best_cut = possible_cuts(&main)
            .into_iter()
            .map(|cut| (cut.wing.filling() + cut.rest.filling(), cut))
            .filter(|(filling_after, _)| *filling_after > filling + LEAST_GAIN_OF_CUT * area)
            // The shortest of two cuts that are as good.
            .max_by(|first, second| {
                let score = |(filling, cut): &(f64, Cut)| filling - 0.05 * cut.length;
                score(first).total_cmp(&score(second))
            });
        let Some((_, cut)) = best_cut else {
            break;
        };
        wings.push(cut.wing);
        main = cut.rest;
    }
    wings.insert(0, main);
    wings
}

struct Cut {
    length: f64,
    wing: Wing,
    rest: Wing,
}

fn possible_cuts(shape: &Wing) -> Vec<Cut> {
    let ring = &shape.outline;
    let count = ring.len();
    let mut cuts = Vec::new();
    for corner in 0..count {
        let arriving = (ring[corner] - ring[(corner + count - 1) % count]).normalize_or(DVec2::X);
        let leaving = (ring[(corner + 1) % count] - ring[corner]).normalize_or(DVec2::X);
        if arriving.perp_dot(leaving) > -0.2 {
            continue;
        }
        for (direction, is_wing_after_corner) in [(arriving, true), (-leaving, false)] {
            let Some((length, hit_edge)) = first_hit(ring, corner, direction) else {
                continue;
            };
            if length < NARROWEST_WING {
                continue;
            }
            let hit = ring[corner] + direction * length;
            let corners = |from: usize, to: usize| {
                let step_count = (to + count - from) % count;
                (0..=step_count).map(move |step| {
                    let index = (from + step) % count;
                    (ring[index], shape.is_cut[index])
                })
            };
            let after_corner: Vec<(DVec2, bool)> =
                corners(corner, hit_edge).chain([(hit, true)]).collect();
            let before_corner: Vec<(DVec2, bool)> = [(hit, shape.is_cut[hit_edge])]
                .into_iter()
                .chain(corners(
                    (hit_edge + 1) % count,
                    (corner + count - 1) % count,
                ))
                .chain([(ring[corner], true)])
                .collect();
            let (wing, rest) = if is_wing_after_corner {
                (after_corner, before_corner)
            } else {
                (before_corner, after_corner)
            };
            let cut = Cut {
                length,
                wing: Wing::new(&wing),
                rest: Wing::new(&rest),
            };
            let wing_area = signed_area(&cut.wing.outline);
            if wing_area >= SMALLEST_WING && wing_area <= signed_area(&cut.rest.outline) {
                cuts.push(cut);
            }
        }
    }
    cuts
}

/// Distance to the first edge met from a corner, and its number.
fn first_hit(ring: &[DVec2], corner: usize, direction: DVec2) -> Option<(f64, usize)> {
    let origin = ring[corner];
    edges_of(ring)
        .enumerate()
        .filter(|(edge, _)| *edge != corner && (edge + 1) % ring.len() != corner)
        .filter_map(|(edge, (start, end))| {
            let distance = distance_to_segment(origin, direction, start, end)?;
            (distance > SHORTEST_EDGE).then_some((distance, edge))
        })
        .min_by(|first, second| first.0.total_cmp(&second.0))
}

/// From `origin`, going along a unit `direction`. Negative behind it.
pub fn distance_to_segment(
    origin: DVec2,
    direction: DVec2,
    start: DVec2,
    end: DVec2,
) -> Option<f64> {
    let along = end - start;
    let sine = direction.perp_dot(along);
    if sine.abs() < ROUNDING {
        return None;
    }
    let to_start = start - origin;
    let progress = to_start.perp_dot(direction) / sine;
    (-ROUNDING..=1.0 + ROUNDING)
        .contains(&progress)
        .then(|| to_start.perp_dot(along) / sine)
}

/// Without repeated points, spikes and corners in the middle of a straight side.
fn simplified(ring: &[DVec2]) -> Vec<DVec2> {
    let mut ring = ring.to_vec();
    while ring.len() >= 3 {
        let count = ring.len();
        let useless_corner = (0..count).find(|&index| {
            let previous = ring[(index + count - 1) % count];
            let to_corner = ring[index] - previous;
            let chord = ring[(index + 1) % count] - previous;
            to_corner.length() < SHORTEST_EDGE
                || chord.length() < SHORTEST_EDGE
                || chord.perp_dot(to_corner).abs() < FLATTEST_CORNER * chord.length()
        });
        let Some(index) = useless_corner else {
            return ring;
        };
        ring.remove(index);
    }
    Vec::new()
}

/// Counter-clockwise.
fn convex_hull(points: &[DVec2]) -> Vec<DVec2> {
    let mut sorted = points.to_vec();
    sorted.sort_by(|first, second| {
        first
            .x
            .total_cmp(&second.x)
            .then(first.y.total_cmp(&second.y))
    });
    let mut hull: Vec<DVec2> = Vec::new();
    for _ in 0..2 {
        let side_start = hull.len();
        for &point in &sorted {
            while hull.len() >= side_start + 2
                && turn([hull[hull.len() - 2], hull[hull.len() - 1], point]) <= 0.0
            {
                hull.pop();
            }
            hull.push(point);
        }
        // The last point starts the other side.
        hull.pop();
        sorted.reverse();
    }
    hull
}

/// Positive for a turn to the left.
fn turn([first, second, third]: [DVec2; 3]) -> f64 {
    (second - first).perp_dot(third - second)
}

fn is_in_triangle(triangle: [DVec2; 3], point: DVec2) -> bool {
    edges_of(&triangle).all(|(start, end)| (end - start).perp_dot(point - start) >= -ROUNDING)
}

fn crosses_itself(ring: &[DVec2]) -> bool {
    let count = ring.len();
    let corner = |index: usize| ring[index % count];
    (0..count).any(|first| {
        (first + 2..count).any(|second| {
            let are_neighbours = first == 0 && second == count - 1;
            !are_neighbours
                && segments_touch(
                    corner(first),
                    corner(first + 1),
                    corner(second),
                    corner(second + 1),
                )
        })
    })
}

fn rings_cross(first: &[DVec2], second: &[DVec2]) -> bool {
    edges_of(first).any(|(start, end)| {
        edges_of(second)
            .any(|(other_start, other_end)| segments_touch(start, end, other_start, other_end))
    })
}

fn segments_touch(start: DVec2, end: DVec2, other_start: DVec2, other_end: DVec2) -> bool {
    let are_boxes_apart = start.max(end).cmplt(other_start.min(other_end)).any()
        || other_start.max(other_end).cmplt(start.min(end)).any();
    let along = end - start;
    let other_along = other_end - other_start;
    !are_boxes_apart
        && along.perp_dot(other_start - start) * along.perp_dot(other_end - start) <= 0.0
        && other_along.perp_dot(start - other_start) * other_along.perp_dot(end - other_start)
            <= 0.0
}
