//! Curves and gradients published per line and track, placed on the map.

use glam::DVec2;

use super::LayingWarning;
use super::polyline::Polyline;
use crate::KilometreReference;
use crate::features::{ImportedFeatures, LineSection};

/// Shorter sections are left out.
const SHORTEST_SECTION: f64 = 5.0;

#[derive(Clone, Debug)]
pub(super) struct OfficialSection {
    line: String,
    track: Option<String>,
    start: DVec2,
    end: DVec2,
    /// Curvature in 1/m or gradient in rise per metre, going towards increasing kilometre points.
    value: f64,
}

/// A section along a source track, seen in the direction of that track.
#[derive(Clone, Copy, Debug)]
pub(super) struct PlacedSection {
    pub start: f64,
    pub end: f64,
    pub value: f64,
}

pub(super) struct OfficialData {
    pub curves: Vec<OfficialSection>,
    pub gradients: Vec<OfficialSection>,
}

/// `810000-1-V2`, `V2` and `2` are the same track.
pub(super) fn track_name(text: &str) -> &str {
    let name = text.rsplit('-').next().unwrap_or(text);
    match name.strip_prefix('V') {
        Some(number) if number.starts_with(|character: char| character.is_ascii_digit()) => number,
        _ => name,
    }
}

impl OfficialData {
    pub fn new(features: &ImportedFeatures, warnings: &mut Vec<LayingWarning>) -> Self {
        let mut references = Vec::new();
        for shape in &features.line_shapes {
            match KilometreReference::new(shape, &features.known_kilometre_points(shape)) {
                Ok(reference) => references.push((shape, reference)),
                Err(error) => warnings.push(LayingWarning {
                    position: shape.shape.first().copied().unwrap_or_default(),
                    message: format!("kilometre points cannot be placed: {error:#}"),
                }),
            }
        }
        let place = |section: &LineSection, kilometre_point: f64| {
            references
                .iter()
                .filter(|(shape, _)| {
                    shape.line == section.line
                        && (shape.line_part.is_none()
                            || section.line_part.is_none()
                            || shape.line_part == section.line_part)
                })
                .find_map(|(_, reference)| reference.position(kilometre_point))
        };
        // Sections that cannot be placed are in another area.
        let official = |section: &LineSection, value: f64| {
            Some(OfficialSection {
                line: section.line.clone(),
                track: section
                    .track
                    .as_deref()
                    .map(|track| track_name(track).to_owned()),
                start: section
                    .start_position
                    .or_else(|| place(section, section.start_kilometre_point))?,
                end: section
                    .end_position
                    .or_else(|| place(section, section.end_kilometre_point))?,
                value,
            })
        };
        Self {
            curves: features
                .curves
                .iter()
                .filter_map(|curve| official(&curve.section, curve.radius.map_or(0.0, f64::recip)))
                .collect(),
            gradients: features
                .gradients
                .iter()
                .filter_map(|gradient| official(&gradient.section, gradient.per_mille / 1000.0))
                .collect(),
        }
    }
}

impl OfficialSection {
    pub fn is_on(&self, line: Option<&str>, track: Option<&str>) -> bool {
        self.is_on_line(line) && self.track.is_some() && self.track.as_deref() == track
    }

    pub fn is_on_line(&self, line: Option<&str>) -> bool {
        Some(self.line.as_str()) == line
    }

    /// `None` when the section is elsewhere. Each of its ends is within `largest_offset` of the
    /// source track or beyond one end of it.
    pub fn place(&self, source: &Polyline, largest_offset: f64) -> Option<PlacedSection> {
        let mut distances = [0.0; 2];
        let mut is_near = false;
        for (distance, position) in distances.iter_mut().zip([self.start, self.end]) {
            let (offset, nearest) = source.nearest(position);
            *distance = nearest;
            if offset <= largest_offset {
                is_near = true;
            } else if nearest > 0.0 && nearest < source.length() {
                return None;
            }
        }
        let [start, end] = distances;
        if !is_near || (end - start).abs() < SHORTEST_SECTION {
            return None;
        }
        Some(if start < end {
            PlacedSection {
                start,
                end,
                value: self.value,
            }
        } else {
            PlacedSection {
                start: end,
                end: start,
                value: -self.value,
            }
        })
    }
}
