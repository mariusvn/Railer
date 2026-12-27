//! Kilometre points: positions along a line, in metres. They are surveyed marks, not exact
//! distances: a "kilometre" is rarely 1,000 m long.

use anyhow::ensure;
use glam::DVec2;

use crate::features::LineShape;

/// Known points further from the line, or further from their expected place along it, are mistakes.
const LARGEST_OFFSET: f64 = 50.0;
const LARGEST_DRIFT: f64 = 1000.0;

/// Reads `089+600` (km + m), `0-092` (92 m before 0) or `98.249` (km). The result is in metres.
pub fn parse_kilometre_point(text: &str) -> Option<f64> {
    let text = text.trim();
    let separator = text
        .char_indices()
        .skip(1)
        .find(|(_, character)| matches!(character, '+' | '-'));
    let metres = match separator {
        Some((index, sign)) => {
            let kilometres: f64 = text[..index].parse().ok()?;
            let metres: f64 = text[index + 1..].parse().ok()?;
            kilometres * 1000.0 + if sign == '+' { metres } else { -metres }
        }
        None => text.replace(',', ".").parse::<f64>().ok()? * 1000.0,
    };
    metres.is_finite().then_some(metres)
}

/// Places kilometre points on a line.
pub struct KilometreReference {
    shape: Vec<DVec2>,
    /// Distance of each point of the shape from the start.
    distances: Vec<f64>,
    /// Kilometre points and their distances, both strictly increasing, from one end to the other.
    marks: Vec<(f64, f64)>,
}

impl KilometreReference {
    /// `known_points` come from [`ImportedFeatures`](crate::ImportedFeatures), of any source.
    /// Without them, a kilometre point can be hundreds of metres off on a long line.
    pub fn new(line: &LineShape, known_points: &[(f64, DVec2)]) -> anyhow::Result<Self> {
        let (start, end) = (line.start_kilometre_point, line.end_kilometre_point);
        let mut length = 0.0;
        let mut distances = vec![0.0];
        for pair in line.shape.windows(2) {
            length += pair[0].distance(pair[1]);
            distances.push(length);
        }
        ensure!(
            length > 0.0 && end > start,
            "line {}: expected a shape and increasing kilometre points",
            line.line
        );

        let mut inner_marks: Vec<(f64, f64)> = known_points
            .iter()
            .filter(|(kilometre_point, _)| (start..end).contains(kilometre_point))
            .filter_map(|&(kilometre_point, position)| {
                let (offset, distance) = nearest(&line.shape, &distances, position);
                let expected = (kilometre_point - start) / (end - start) * length;
                (offset <= LARGEST_OFFSET && (distance - expected).abs() <= LARGEST_DRIFT)
                    .then_some((kilometre_point, distance))
            })
            .collect();
        inner_marks.sort_by(|first, second| first.0.total_cmp(&second.0));

        let mut marks = vec![(start, 0.0)];
        for mark in inner_marks {
            let last = marks[marks.len() - 1];
            if mark.0 > last.0 && mark.1 > last.1 && mark.1 < length {
                marks.push(mark);
            }
        }
        marks.push((end, length));
        Ok(Self {
            shape: line.shape.clone(),
            distances,
            marks,
        })
    }

    /// Position on the line, which is not that of each of its tracks. `None` beyond its ends.
    pub fn position(&self, kilometre_point: f64) -> Option<DVec2> {
        let next = self
            .marks
            .partition_point(|mark| mark.0 <= kilometre_point)
            .min(self.marks.len() - 1);
        let (before, after) = (self.marks.get(next.checked_sub(1)?)?, self.marks[next]);
        let ratio = (kilometre_point - before.0) / (after.0 - before.0);
        if !(0.0..=1.0).contains(&ratio) {
            return None;
        }
        let distance = before.1 + ratio * (after.1 - before.1);

        let next = self
            .distances
            .partition_point(|&start| start <= distance)
            .clamp(1, self.distances.len() - 1);
        let (start, end) = (self.distances[next - 1], self.distances[next]);
        let ratio = if end > start {
            (distance - start) / (end - start)
        } else {
            0.0
        };
        Some(self.shape[next - 1].lerp(self.shape[next], ratio))
    }
}

/// Offset from the shape and distance along it of the nearest point.
fn nearest(shape: &[DVec2], distances: &[f64], position: DVec2) -> (f64, f64) {
    shape
        .windows(2)
        .zip(distances)
        .map(|(pair, start)| {
            let direction = pair[1] - pair[0];
            let ratio = if direction == DVec2::ZERO {
                0.0
            } else {
                ((position - pair[0]).dot(direction) / direction.length_squared()).clamp(0.0, 1.0)
            };
            let offset = position.distance(pair[0] + ratio * direction);
            (offset, start + ratio * direction.length())
        })
        .min_by(|first, second| first.0.total_cmp(&second.0))
        .unwrap_or((f64::INFINITY, 0.0))
}

#[cfg(test)]
mod tests {
    use glam::dvec2;

    use super::*;

    #[test]
    fn kilometre_points_are_read() {
        assert_eq!(parse_kilometre_point("089+600"), Some(89_600.0));
        assert_eq!(parse_kilometre_point("0-092"), Some(-92.0));
        assert_eq!(parse_kilometre_point("98.249"), Some(98_249.0));
        assert_eq!(parse_kilometre_point("D+841"), None);
    }

    #[test]
    fn known_points_correct_the_reference() {
        let line = LineShape {
            identifier: String::new(),
            line: "1".to_owned(),
            line_part: None,
            name: None,
            start_kilometre_point: 10_000.0,
            end_kilometre_point: 12_000.0,
            shape: vec![dvec2(0.0, 0.0), dvec2(1000.0, 0.0), dvec2(1000.0, 1000.0)],
        };
        let known_points = [
            (11_500.0, dvec2(1002.0, 600.0)),
            (10_500.0, dvec2(400.0, -2.0)),
            // Far from the line.
            (11_000.0, dvec2(300.0, 300.0)),
        ];
        let reference = KilometreReference::new(&line, &known_points).unwrap();
        let expected = [
            (10_000.0, Some(dvec2(0.0, 0.0))),
            (10_250.0, Some(dvec2(200.0, 0.0))),
            (10_500.0, Some(dvec2(400.0, 0.0))),
            (11_000.0, Some(dvec2(1000.0, 0.0))),
            (11_500.0, Some(dvec2(1000.0, 600.0))),
            (12_000.0, Some(dvec2(1000.0, 1000.0))),
            (12_001.0, None),
            (9_999.0, None),
        ];
        for (kilometre_point, position) in expected {
            assert_eq!(
                reference.position(kilometre_point),
                position,
                "{kilometre_point}"
            );
        }
    }
}
