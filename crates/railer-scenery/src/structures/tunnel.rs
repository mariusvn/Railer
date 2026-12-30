//! The inside of tunnels, seen from the track only: the ground hides the rest.

use std::f64::consts::PI;
use std::ops::Range;

use glam::DVec3;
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

/// Height where a vault starts, above its walls. That of the roof for a square tunnel.
pub fn springing(shape: TunnelShape, size: TunnelSize) -> f64 {
    match shape {
        TunnelShape::Vault => (size.height - size.width / 2.0).max(size.height * LEAST_WALL_SHARE),
        TunnelShape::Square => size.height,
    }
}

/// Offsets and heights from the foot on the left, over the roof, to the foot on the right. `extra` is
/// how much larger it is all around. Always as many points for one shape and one level.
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
            points.extend([half, -half].map(|side| (size.offset + side, springing + extra)));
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
        for pair in stations.windows(2) {
            let sections = [pair[0], pair[1]].map(|distance| {
                let size = size_at(distance);
                let points = outline(self.shape, size, FLOOR_HEIGHT, 0.0, self.level);
                let place = |(offset, height)| self.way.place(distance, offset, height);
                points.into_iter().map(place).collect::<Vec<DVec3>>()
            });
            let [near, far] = &sections;
            let center = super::shape::middle(near).midpoint(super::shape::middle(far));
            for index in 0..near.len() {
                let next = (index + 1) % near.len();
                let is_floor = next == 0;
                let side = [near[index], near[next], far[next], far[index]];
                structure.face(
                    if is_floor { &FLOOR } else { material },
                    &side,
                    center - super::shape::middle(&side),
                );
            }
        }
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
