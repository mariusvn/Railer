use glam::DVec2;

/// Points of a source, with their distances from the first one.
#[derive(Clone, Debug)]
pub(super) struct Polyline {
    pub points: Vec<DVec2>,
    pub distances: Vec<f64>,
}

impl Polyline {
    pub fn new(points: Vec<DVec2>) -> Self {
        let mut length = 0.0;
        let mut distances = vec![0.0];
        for pair in points.windows(2) {
            length += pair[0].distance(pair[1]);
            distances.push(length);
        }
        Self { points, distances }
    }

    pub fn length(&self) -> f64 {
        self.distances[self.distances.len() - 1]
    }

    /// Index of the edge that holds a distance.
    pub fn edge_at(&self, distance: f64) -> usize {
        self.distances
            .partition_point(|&start| start <= distance)
            .clamp(1, self.distances.len() - 1)
            - 1
    }

    /// Clamped to the ends.
    pub fn at(&self, distance: f64) -> DVec2 {
        let edge = self.edge_at(distance);
        let (start, end) = (self.distances[edge], self.distances[edge + 1]);
        let ratio = ((distance - start) / (end - start)).clamp(0.0, 1.0);
        self.points[edge].lerp(self.points[edge + 1], ratio)
    }

    /// Offset and distance along the line of the nearest place.
    pub fn nearest(&self, point: DVec2) -> (f64, f64) {
        self.points
            .windows(2)
            .zip(&self.distances)
            .map(|(pair, start)| {
                let edge = pair[1] - pair[0];
                let ratio = ((point - pair[0]).dot(edge) / edge.length_squared()).clamp(0.0, 1.0);
                (
                    point.distance(pair[0] + ratio * edge),
                    start + ratio * edge.length(),
                )
            })
            .min_by(|first, second| first.0.total_cmp(&second.0))
            .unwrap_or((f64::INFINITY, 0.0))
    }
}
