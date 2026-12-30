//! The inside of tunnels, seen from the track only: the ground hides the rest.

use std::f64::consts::PI;
use std::ops::Range;

use glam::{DVec2, DVec3};
use railer_sim::format::structure::{Masonry, Tunnel, TunnelShape, TunnelSize};

use super::Level;
use super::materials::{FLOOR, lining};
use super::shape::Shape;
use super::way::Way;

/// Of the floor, just under the ballast, from the top of the rails.
pub const FLOOR_HEIGHT: f64 = -0.8;
/// Metres in one node: only those in view are drawn, each one with its own level of detail.
const CHUNK_LENGTH: f64 = 40.0;
/// Of a vault that is too wide for a half circle: its walls keep this share of the height.
const LEAST_WALL_SHARE: f64 = 0.3;
/// Of the lining built at once, with a joint between two of them.
const RING_LENGTH: f64 = 12.0;

/// Height where a vault starts, above its walls. That of the roof for a square tunnel.
pub fn springing(shape: TunnelShape, size: TunnelSize) -> f64 {
    match shape {
        TunnelShape::Vault => (size.height - size.width / 2.0).max(size.height * LEAST_WALL_SHARE),
        TunnelShape::Square => size.height,
    }
}

/// Offsets and heights from the foot on the left, over the roof, to the foot on the right. `extra` is
/// how much larger it is all around. Always as many points for one shape and one level, with one in
/// the middle of the roof.
pub fn outline(
    shape: TunnelShape,
    size: TunnelSize,
    foot: f64,
    extra: f64,
    level: Level,
) -> Vec<(f64, f64)> {
    let half = size.width / 2.0 + extra;
    let springing = springing(shape, size);
    let mut points = vec![(size.offset + half, foot)];
    match shape {
        TunnelShape::Square => {
            let roof = [half, 0.0, -half].map(|side| (size.offset + side, springing + extra));
            points.extend(roof);
        }
        TunnelShape::Vault => {
            let rise = size.height - springing + extra;
            let piece_count = match level {
                Level::Full => 20,
                Level::Reduced => 10,
                Level::Distant => 6,
            };
            points.extend((0..=piece_count).map(|index| {
                let angle = PI * f64::from(index) / f64::from(piece_count);
                (
                    size.offset + half * angle.cos(),
                    springing + rise * angle.sin(),
                )
            }));
        }
    }
    points.push((size.offset - half, foot));
    points
}

/// The walls, the roof and the floor between two places of the path.
pub struct Lining<'a> {
    pub way: &'a Way,
    pub shape: TunnelShape,
    pub masonry: Masonry,
    pub level: Level,
}

impl Lining<'_> {
    /// `stations` are distances along the path, in order.
    pub fn build(
        &self,
        structure: &mut Shape,
        stations: &[f64],
        size_at: impl Fn(f64) -> TunnelSize,
    ) {
        let material = lining(self.masonry);
        let [tile_length, tile_height] = material.tile.unwrap_or([1.0; 2]);
        let stations = self.with_ring_ends(stations);
        for pair in stations.windows(2) {
            let middle = pair[0].midpoint(pair[1]);
            let sections = [pair[0], pair[1]].map(|distance| {
                let points = outline(self.shape, size_at(distance), FLOOR_HEIGHT, 0.0, self.level);
                self.section(distance, &points)
            });
            let [near, far] = &sections;
            let along = [pair[0], pair[1]]
                .map(|distance| self.place_on_sheet(distance, middle, tile_length));
            let last = near.len() - 1;
            for index in 0..last {
                let sides = [
                    (0, near[index]),
                    (0, near[index + 1]),
                    (1, far[index + 1]),
                    (1, far[index]),
                ];
                let flat = (near[index].normal_after + far[index].normal_after).normalize();
                structure.curved_face(
                    material,
                    sides.map(|(_, corner)| corner.place),
                    sides.map(|(end, corner)| {
                        DVec2::new(along[end], corner.from_crown / tile_height)
                    }),
                    sides.map(|(_, corner)| match self.shape {
                        TunnelShape::Square => flat,
                        TunnelShape::Vault => corner.smooth_normal(),
                    }),
                );
            }
            let floor = [near[last], near[0], far[0], far[last]].map(|corner| corner.place);
            structure.face(&FLOOR, &floor, DVec3::Y);
        }
    }

    /// Sprayed concrete and bare rock have no joints.
    fn has_rings(&self) -> bool {
        self.level != Level::Distant && !matches!(self.masonry, Masonry::Rock | Masonry::Shotcrete)
    }

    fn with_ring_ends(&self, stations: &[f64]) -> Vec<f64> {
        const CLOSEST: f64 = 0.05;
        let mut all = stations.to_vec();
        if self.has_rings() {
            let (start, end) = (stations[0], stations[stations.len() - 1]);
            let first = (start / RING_LENGTH).floor() as i64 + 1;
            let ends = (first..).map(|ring| ring as f64 * RING_LENGTH);
            for ring_end in ends.take_while(|ring_end| *ring_end < end - CLOSEST) {
                all.retain(|station| {
                    (station - ring_end).abs() > CLOSEST || *station == start || *station == end
                });
                all.push(ring_end);
            }
            all.sort_by(f64::total_cmp);
        }
        all
    }

    /// Along the sheet, in repetitions. A lining is built ring after ring: each one takes another part of
    /// the sheet, so that nothing comes back at regular distances. `middle` is inside the ring.
    fn place_on_sheet(&self, distance: f64, middle: f64, tile_length: f64) -> f64 {
        if !self.has_rings() {
            return distance / tile_length;
        }
        let ring = (middle / RING_LENGTH).floor();
        // Far from that of the rings around it.
        let shift = (ring * 0.618_033_988_749_895).rem_euclid(1.0);
        (distance - ring * RING_LENGTH) / tile_length + shift
    }

    fn section(&self, distance: f64, points: &[(f64, f64)]) -> Vec<Corner> {
        let places: Vec<DVec3> = points
            .iter()
            .map(|(offset, height)| self.way.place(distance, *offset, *height))
            .collect();
        let leftward = self.way.leftward(distance);
        // Towards the inside. The outline goes from the left to the right.
        let normals: Vec<DVec3> = points
            .windows(2)
            .map(|pair| {
                let (across, up) = (pair[1].0 - pair[0].0, pair[1].1 - pair[0].1);
                (leftward * -up + DVec3::Y * across).normalize()
            })
            .collect();
        let mut lengths = vec![0.0];
        for pair in places.windows(2) {
            lengths.push(lengths[lengths.len() - 1] + pair[0].distance(pair[1]));
        }
        let crown = lengths[places.len() / 2];
        (0..places.len())
            .map(|index| Corner {
                place: places[index],
                from_crown: (lengths[index] - crown).abs(),
                normal_before: normals[index.saturating_sub(1)],
                normal_after: normals[index.min(normals.len() - 1)],
            })
            .collect()
    }
}

/// Of a section of a lining.
#[derive(Clone, Copy)]
struct Corner {
    place: DVec3,
    /// Metres around the wall: the courses are the same on both sides.
    from_crown: f64,
    normal_before: DVec3,
    normal_after: DVec3,
}

impl Corner {
    fn smooth_normal(&self) -> DVec3 {
        (self.normal_before + self.normal_after).normalize()
    }
}

/// One range of distances for each node.
pub fn chunks(tunnel: &Tunnel) -> Vec<Range<f64>> {
    let length = tunnel.length();
    let count = (length / CHUNK_LENGTH).ceil().max(1.0) as usize;
    let end = |index: usize| length * index as f64 / count as f64;
    (0..count).map(|index| end(index)..end(index + 1)).collect()
}

pub fn build(tunnel: &Tunnel, chunk: &Range<f64>, level: Level) -> Shape {
    const CLOSEST: f64 = 0.05;
    let mut structure = Shape::default();
    let way = Way::new(&tunnel.path, [0.0; 2], level);
    let mut stations = way.stations(chunk.clone());
    let is_inside = |distance: &f64| *distance > chunk.start && *distance < chunk.end;
    let points = tunnel.points.iter().map(|point| point.distance);
    stations.extend(points.filter(is_inside));
    stations.sort_by(f64::total_cmp);
    // Both ends stay where the next chunk starts.
    let last = stations.len() - 1;
    let kept: Vec<f64> = (0..=last)
        .filter(|&index| {
            index == 0
                || index == last
                || stations[index] - stations[index - 1] > CLOSEST
                    && stations[last] - stations[index] > CLOSEST
        })
        .map(|index| stations[index])
        .collect();
    Lining {
        way: &way,
        shape: tunnel.shape,
        masonry: tunnel.masonry,
        level,
    }
    .build(&mut structure, &kept, |distance| tunnel.size_at(distance));
    structure
}
