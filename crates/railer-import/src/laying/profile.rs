//! Heights along a track: straight slopes joined by roundings.

use railer_sim::format::track::ProfileElement;

use super::rules::{shorten_to_fit, vertical_radius};

const SHORTEST_ELEMENT: f64 = 1e-6;
/// Slopes closer than this are the same, in rise per metre.
const SAME_GRADIENT: f64 = 1e-9;

#[derive(Clone, Copy, Debug)]
pub(super) struct ProfilePoint {
    pub distance: f64,
    /// Where the two slopes meet, before rounding.
    pub height: f64,
    /// Length of the rounding, centred on the point. 0 at both ends of the track.
    pub rounding: f64,
}

/// At least two points, in order.
#[derive(Clone, Debug)]
pub(super) struct Profile {
    pub points: Vec<ProfilePoint>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Level {
    pub height: f64,
    /// Rise per metre.
    pub gradient: f64,
}

impl Profile {
    pub fn from_elements(start_height: f64, elements: &[ProfileElement]) -> Self {
        let mut points = vec![ProfilePoint {
            distance: 0.0,
            height: start_height,
            rounding: 0.0,
        }];
        let (mut distance, mut height) = (0.0, start_height);
        let mut last_gradient = None;
        for element in elements {
            let length = element.length();
            let (start, end) = element.gradients_per_mille();
            let (start, end) = (start / 1000.0, end / 1000.0);
            let is_broken =
                last_gradient.is_some_and(|last: f64| (last - start).abs() > SAME_GRADIENT);
            if is_broken {
                points.push(ProfilePoint {
                    distance,
                    height,
                    rounding: 0.0,
                });
            }
            if start != end {
                points.push(ProfilePoint {
                    distance: distance + length / 2.0,
                    height: height + start * length / 2.0,
                    rounding: length,
                });
            }
            distance += length;
            height += (start + end) / 2.0 * length;
            last_gradient = Some(end);
        }
        points.push(ProfilePoint {
            distance,
            height,
            rounding: 0.0,
        });
        Self { points }
    }

    pub fn length(&self) -> f64 {
        self.points[self.points.len() - 1].distance
    }

    /// Of the slope that starts at a point.
    fn gradient(&self, point: usize) -> f64 {
        let (start, end) = (self.points[point], self.points[point + 1]);
        (end.height - start.height) / (end.distance - start.distance)
    }

    pub fn elements(&self) -> Vec<ProfileElement> {
        let mut elements = Vec::new();
        for index in 1..self.points.len() {
            let (start, end) = (self.points[index - 1], self.points[index]);
            let length = end.distance - start.distance - (start.rounding + end.rounding) / 2.0;
            let per_mille = 1000.0 * self.gradient(index - 1);
            if length > SHORTEST_ELEMENT {
                elements.push(ProfileElement::Gradient { length, per_mille });
            }
            if end.rounding > SHORTEST_ELEMENT {
                elements.push(ProfileElement::Rounding {
                    length: end.rounding,
                    start_per_mille: per_mille,
                    end_per_mille: 1000.0 * self.gradient(index),
                });
            }
        }
        elements
    }

    pub fn at(&self, distance: f64) -> Level {
        let index = self
            .points
            .partition_point(|point| point.distance <= distance)
            .clamp(1, self.points.len() - 1);
        for (point, before) in [(index - 1, index.checked_sub(2)), (index, Some(index - 1))] {
            let ProfilePoint {
                distance: middle,
                height,
                rounding,
            } = self.points[point];
            let offset = distance - middle + rounding / 2.0;
            if let Some(before) = before
                && rounding > 0.0
                && (0.0..=rounding).contains(&offset)
            {
                let start_gradient = self.gradient(before);
                let change = (self.gradient(point) - start_gradient) / rounding;
                return Level {
                    height: height
                        + start_gradient * (offset - rounding / 2.0)
                        + change * offset * offset / 2.0,
                    gradient: start_gradient + change * offset,
                };
            }
        }
        let start = self.points[index - 1];
        let gradient = self.gradient(index - 1);
        Level {
            height: start.height + gradient * (distance - start.distance),
            gradient,
        }
    }

    /// Between two distances, with distances from the first one.
    pub fn slice(&self, from: f64, to: f64) -> (f64, Vec<ProfileElement>) {
        let mut start = 0.0;
        let mut elements = Vec::new();
        for element in self.elements() {
            let length = element.length();
            let first = (from - start).max(0.0);
            let last = (to - start).min(length);
            start += length;
            if last - first <= SHORTEST_ELEMENT {
                continue;
            }
            elements.push(match element {
                ProfileElement::Gradient { per_mille, .. } => ProfileElement::Gradient {
                    length: last - first,
                    per_mille,
                },
                ProfileElement::Rounding {
                    start_per_mille,
                    end_per_mille,
                    ..
                } => {
                    let per_mille_at = |offset: f64| {
                        start_per_mille + (end_per_mille - start_per_mille) * offset / length
                    };
                    ProfileElement::Rounding {
                        length: last - first,
                        start_per_mille: per_mille_at(first),
                        end_per_mille: per_mille_at(last),
                    }
                }
            });
        }
        (self.at(from).height, elements)
    }

    /// Rounds every change of slope with the radius usual at this speed, less when there is no
    /// space for it.
    pub fn round(&mut self, speed_at: impl Fn(f64) -> f64) {
        let last = self.points.len() - 1;
        let mut roundings: Vec<f64> = (1..last)
            .map(|index| {
                let change = self.gradient(index) - self.gradient(index - 1);
                if change.abs() < SAME_GRADIENT {
                    return 0.0;
                }
                change.abs() * vertical_radius(speed_at(self.points[index].distance))
            })
            .collect();
        let slopes: Vec<f64> = self
            .points
            .windows(2)
            .map(|pair| pair[1].distance - pair[0].distance)
            .collect();
        shorten_to_fit(&mut roundings, &slopes, 1.0);
        for (point, rounding) in self.points[1..last].iter_mut().zip(roundings) {
            point.rounding = rounding;
        }
    }

    /// Smallest radius of the roundings and the distance of that one.
    pub fn sharpest_rounding(&self) -> Option<(f64, f64)> {
        (1..self.points.len() - 1)
            .filter_map(|index| {
                let point = self.points[index];
                let change = (self.gradient(index) - self.gradient(index - 1)).abs();
                (change > 1e-6).then_some((point.rounding / change, point.distance))
            })
            .min_by(|first, second| first.0.total_cmp(&second.0))
    }

    /// Imposes the level at both ends, by moving the points between them.
    pub fn fit_ends(&mut self, start: Level, end: Level) {
        let length = self.length();
        let last = self.points.len() - 1;
        if last < 3 {
            // Two inner points are needed: they carry the slopes of both ends.
            let middle = if last == 2 {
                self.points[1].distance
            } else {
                length / 2.0
            };
            let reach = (middle.min(length - middle) / 2.0).min(50.0);
            let inner = |distance: f64| ProfilePoint {
                distance,
                height: 0.0,
                rounding: 0.0,
            };
            self.points = vec![
                self.points[0],
                inner(middle - reach),
                inner(middle + reach),
                self.points[last],
            ];
        }
        let last = self.points.len() - 1;
        self.points[0].height = start.height;
        self.points[1].height = start.height + start.gradient * self.points[1].distance;
        self.points[last].height = end.height;
        self.points[last - 1].height =
            end.height - end.gradient * (length - self.points[last - 1].distance);
    }
}
