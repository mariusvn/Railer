//! The line that a structure follows, and shapes swept along it.

use std::ops::Range;

use glam::{DVec2, DVec3};
use railer_sim::format::structure::{Bridge, BridgeStyle, Pier};

use super::Level;
use super::shape::{Shape, StructureMaterial, WallPlace};

/// A path with two ends that need not be square to it. Offsets are positive to its left.
///
/// A point keeps its distance from the path, whatever the angles of the ends: these only slide it
/// forward or back. So the edges of a deck stay parallel to its road, even in a curve.
#[derive(Clone)]
pub struct Way {
    points: Vec<DVec3>,
    /// Along the path, at each point.
    distances: Vec<f64>,
    /// To the left, at each point.
    normals: Vec<DVec3>,
    /// How far a point slides forward for each metre to the left, at both ends.
    slides: [f64; 2],
    /// Metres. A sweep can be this far from the path, between two sections.
    tolerance: f64,
}

/// Corners of a cross-section, as offset and height above the path, each one with the material of the
/// side that goes to the next.
pub type Profile = Vec<(DVec2, &'static StructureMaterial)>;

/// Metres, about the half width of a deck.
const EDGE: f64 = 5.0;

/// The side of a profile that a sweep leaves open.
pub static OPEN: StructureMaterial = StructureMaterial {
    name: "",
    color: [0; 3],
    metallic: 0.0,
    roughness: 1.0,
    weathered: None,
    driven: None,
    tile: None,
};

impl Way {
    pub fn new(path: &[[f64; 3]], skew_degrees: [f64; 2], level: Level) -> Self {
        let points: Vec<DVec3> = path.iter().copied().map(DVec3::from_array).collect();
        let mut distances = vec![0.0];
        let mut directions = Vec::new();
        for pair in points.windows(2) {
            let step = (pair[1] - pair[0]).with_y(0.0);
            distances.push(distances[distances.len() - 1] + step.length());
            directions.push(step.normalize());
        }
        let normals = (0..points.len())
            .map(|index| {
                let before = directions[index.saturating_sub(1)];
                let after = directions[index.min(directions.len() - 1)];
                // Longer in a bend, so that both of its sides keep their distance.
                let forward = (before + after) / (1.0 + before.dot(after));
                DVec3::Y.cross(forward)
            })
            .collect();
        Self {
            points,
            distances,
            normals,
            slides: skew_degrees.map(|degrees| degrees.to_radians().tan()),
            tolerance: match level {
                Level::Full => 0.008,
                Level::Reduced => 0.03,
                Level::Distant => 0.05,
            },
        }
    }

    pub fn length(&self) -> f64 {
        self.distances[self.distances.len() - 1]
    }

    /// The piece of path that holds this distance, and where on it, from 0 to 1. Outside for a
    /// distance beyond the ends.
    fn piece(&self, distance: f64) -> (usize, f64) {
        let last = self.points.len() - 2;
        let index = self.distances[1..=last]
            .iter()
            .take_while(|end| **end <= distance)
            .count();
        let [start, end] = [self.distances[index], self.distances[index + 1]];
        (index, (distance - start) / (end - start))
    }

    /// Square to the path.
    pub fn square_place(&self, distance: f64, offset: f64, height: f64) -> DVec3 {
        let (index, share) = self.piece(distance);
        self.points[index].lerp(self.points[index + 1], share)
            + self.normals[index].lerp(self.normals[index + 1], share) * offset
            + DVec3::Y * height
    }

    fn slide(&self, distance: f64) -> f64 {
        let share = (distance / self.length()).clamp(0.0, 1.0);
        self.slides[0] + (self.slides[1] - self.slides[0]) * share
    }

    /// On the line through the path at this distance that turns from one end of the structure to the
    /// other.
    pub fn place(&self, distance: f64, offset: f64, height: f64) -> DVec3 {
        self.square_place(distance + offset * self.slide(distance), offset, height)
    }

    /// Distance along the path and offset of the nearest place on it, seen from above.
    pub fn locate(&self, place: DVec3) -> [f64; 2] {
        let last = self.points.len() - 2;
        let pieces = (0..=last).map(|index| {
            let (start, end) = (self.points[index], self.points[index + 1]);
            let along = (end - start).with_y(0.0).normalize();
            let from_start = (place - start).with_y(0.0);
            let length = self.distances[index + 1] - self.distances[index];
            let distance = from_start.dot(along);
            // Both ends go on straight.
            let low = if index == 0 { f64::MIN } else { 0.0 };
            let high = if index == last { f64::MAX } else { length };
            let beyond = distance - distance.clamp(low, high);
            let offset = from_start.dot(DVec3::Y.cross(along));
            let from_path = beyond.hypot(offset);
            (
                from_path,
                [self.distances[index] + distance - beyond, offset],
            )
        });
        let nearest = pieces.min_by(|first, second| first.0.total_cmp(&second.0));
        nearest.map_or([0.0; 2], |(_, place)| place)
    }

    /// Lets the rain run down the walls of a shape, from `height` above the path.
    pub fn weather(&self, shape: &mut Shape, height: f64, wall_height: f64) {
        let way = self.clone();
        shape.weather(
            move |place| {
                let along = way.locate(place);
                WallPlace {
                    along,
                    forward: way.forward(along[0]),
                }
            },
            self.top(height),
            wall_height,
        );
    }

    /// See `Shape::weather_from`.
    pub fn top(&self, height: f64) -> impl Fn(DVec3) -> f64 + Send + Sync + 'static {
        let way = self.clone();
        move |place| way.place_height(way.locate(place)[0]) + height
    }

    fn place_height(&self, distance: f64) -> f64 {
        self.square_place(distance, 0.0, 0.0).y
    }

    /// Along the path, level.
    pub fn forward(&self, distance: f64) -> DVec3 {
        let (index, _) = self.piece(distance);
        (self.points[index + 1] - self.points[index])
            .with_y(0.0)
            .normalize()
    }

    /// Level, to the left of the path.
    pub fn leftward(&self, distance: f64) -> DVec3 {
        DVec3::Y.cross(self.forward(distance))
    }

    /// Where a sweep needs a cross-section: at both ends and at the bends between them.
    pub fn stations(&self, range: Range<f64>) -> Vec<f64> {
        const CLOSEST: f64 = 0.05;
        let mut stations = vec![range.start];
        // Two turned ends make a twisted deck, which needs more than one piece.
        let twist = (self.slides[1] - self.slides[0]).abs();
        let extra = if twist > 0.02 { 8 } else { 0 };
        let mut skipped: Vec<f64> = Vec::new();
        // A turned section meets a bend at another distance on each of its sides.
        let around_bends = self.distances[1..self.distances.len() - 1]
            .iter()
            .flat_map(|bend| {
                let slide = EDGE * self.slide(*bend);
                [-1.0, -0.5, 0.0, 0.5, 1.0].map(|share| bend + share * slide)
            });
        let mut inner: Vec<f64> = (1..extra)
            .map(|step| self.length() * f64::from(step) / f64::from(extra))
            .chain(around_bends)
            .collect();
        inner.sort_by(f64::total_cmp);
        for distance in inner {
            if distance > stations[stations.len() - 1] + CLOSEST && distance < range.end - CLOSEST {
                self.keep_needed(&mut stations, &mut skipped, distance);
                skipped.push(distance);
            }
        }
        self.keep_needed(&mut stations, &mut skipped, range.end);
        stations.push(range.end);
        stations
    }

    /// Adds the last skipped place when a straight piece up to `next` would leave the edges.
    fn keep_needed(&self, stations: &mut Vec<f64>, skipped: &mut Vec<f64>, next: f64) {
        let start = stations[stations.len() - 1];
        let is_far = |distance: &f64| {
            let share = (distance - start) / (next - start);
            [EDGE, -EDGE].into_iter().any(|offset| {
                let chord = self
                    .place(start, offset, 0.0)
                    .lerp(self.place(next, offset, 0.0), share);
                chord.distance(self.place(*distance, offset, 0.0)) > self.tolerance
            })
        };
        if skipped.iter().any(is_far)
            && let Some(last) = skipped.pop()
        {
            stations.push(last);
            skipped.clear();
        }
    }

    /// Without its ends. The corners of the profile go clockwise seen from behind, that is with the
    /// solid on the right of each side. A closed one ends with its first corner.
    pub fn sweep(&self, shape: &mut Shape, profile: &Profile, stations: &[f64]) {
        for sides in profile.windows(2) {
            let [(first, material), (second, _)] = [sides[0], sides[1]];
            if *material == OPEN {
                continue;
            }
            let across = second - first;
            // As offset and height.
            let outward = DVec2::new(across.y, -across.x);
            for pair in stations.windows(2) {
                let corners = [
                    self.place(pair[0], first.x, first.y),
                    self.place(pair[1], first.x, first.y),
                    self.place(pair[1], second.x, second.y),
                    self.place(pair[0], second.x, second.y),
                ];
                let middle = pair[0].midpoint(pair[1]);
                let outward = self.leftward(middle) * outward.x + DVec3::Y * outward.y;
                shape.face(material, &corners, outward);
            }
        }
    }

    /// The end of a solid sweep, for a convex profile.
    pub fn cap(&self, shape: &mut Shape, profile: &Profile, distance: f64, is_last: bool) {
        let corners: Vec<DVec3> = profile
            .iter()
            .map(|(corner, _)| self.place(distance, corner.x, corner.y))
            .collect();
        let forward = self.forward(distance);
        let outward = if is_last { forward } else { -forward };
        shape.face(profile[0].1, &corners, outward);
    }

    /// A closed rectangular bar along the path, with its ends.
    pub fn bar(
        &self,
        shape: &mut Shape,
        material: &'static StructureMaterial,
        offsets: [f64; 2],
        heights: [f64; 2],
        stations: &[f64],
    ) {
        let profile = rectangle(material, offsets, heights);
        self.sweep(shape, &profile, stations);
        self.cap(shape, &profile, stations[0], false);
        self.cap(shape, &profile, stations[stations.len() - 1], true);
    }
}

/// The lines that a pier follows across its bridge, and its angle in degrees. `deck` has the angles of
/// both ends.
pub fn pier_way(bridge: &Bridge, pier: &Pier, deck: &Way) -> (Way, f64) {
    let is_arched = matches!(bridge.style, BridgeStyle::Arches { .. });
    match pier.skew_degrees.filter(|_| !is_arched) {
        Some(skew) => {
            let way = Way {
                slides: [skew.to_radians().tan(); 2],
                ..deck.clone()
            };
            (way, skew)
        }
        None => (deck.clone(), deck.slide(pier.distance).atan().to_degrees()),
    }
}

/// The offsets between which a pier with its own angle is under the deck, the left one first: it would
/// come out at a corner of a wide bridge. `margin` is along the deck, from the lines of both ends.
pub fn pier_limits(bridge: &Bridge, pier: &Pier, deck: &Way, margin: f64) -> [f64; 2] {
    let (way, _) = pier_way(bridge, pier, deck);
    let (mut left, mut right) = (f64::INFINITY, f64::NEG_INFINITY);
    let is_arched = matches!(bridge.style, BridgeStyle::Arches { .. });
    if pier.skew_degrees.is_none() || is_arched {
        return [left, right];
    }
    // How fast the pier comes nearer to each end for a metre to the left, and what is left before it.
    let ends = [
        (deck.slides[0] - way.slides[0], pier.distance - margin),
        (
            way.slides[1] - deck.slides[1],
            deck.length() - margin - pier.distance,
        ),
    ];
    for (nearer, room) in ends {
        let reach = room.max(0.0) / nearer.abs().max(1e-6);
        if nearer > 0.0 {
            left = left.min(reach);
        } else {
            right = right.max(-reach);
        }
    }
    [left, right]
}

/// `offsets` and `heights` are the lowest ones first.
pub fn rectangle(
    material: &'static StructureMaterial,
    [right, left]: [f64; 2],
    [low, high]: [f64; 2],
) -> Profile {
    let corners = [(left, high), (right, high), (right, low), (left, low)];
    closed(
        corners
            .map(|(offset, height)| (DVec2::new(offset, height), material))
            .to_vec(),
    )
}

pub fn closed(mut profile: Profile) -> Profile {
    profile.push(profile[0]);
    profile
}

/// Cuts the corners of a closed profile that stick out, so that they catch the light.
pub fn chamfered(profile: &Profile, size: f64) -> Profile {
    let count = profile.len() - 1;
    let mut cut = Vec::with_capacity(2 * count + 1);
    for index in 0..count {
        let (corner, material) = profile[index];
        let (before, material_before) = profile[(index + count - 1) % count];
        let after = profile[(index + 1) % count].0;
        let [back, ahead] = [before - corner, after - corner];
        let is_outer = (-back).perp_dot(ahead) > 0.0;
        if is_outer && back.length().min(ahead.length()) > 4.0 * size {
            cut.push((corner + back.normalize() * size, material_before));
            cut.push((corner + ahead.normalize() * size, material));
        } else {
            cut.push((corner, material));
        }
    }
    closed(cut)
}
