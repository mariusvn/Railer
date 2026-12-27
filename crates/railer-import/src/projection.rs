use anyhow::{anyhow, ensure};
use glam::{DVec2, dvec2};
use proj4rs::Proj;
use proj4rs::transform::transform;
use railer_sim::format::route::Projection;

/// Points taken along each edge of an area, because a straight edge is curved in another projection.
const POINTS_PER_EDGE: u32 = 16;

/// A box along the axes, in route coordinates unless stated otherwise.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub west: f64,
    pub south: f64,
    pub east: f64,
    pub north: f64,
}

impl Area {
    pub fn width(&self) -> f64 {
        self.east - self.west
    }

    pub fn height(&self) -> f64 {
        self.north - self.south
    }

    pub(crate) fn validate(&self) -> anyhow::Result<()> {
        ensure!(
            self.width().is_finite()
                && self.height().is_finite()
                && self.width() > 0.0
                && self.height() > 0.0,
            "area: expected west before east and south before north, got {self:?}"
        );
        Ok(())
    }

    fn around(points: impl IntoIterator<Item = DVec2>) -> Option<Self> {
        let mut points = points.into_iter();
        let first = points.next()?;
        let (minimum, maximum) = points.fold((first, first), |(minimum, maximum), point| {
            (minimum.min(point), maximum.max(point))
        });
        Some(Self {
            west: minimum.x,
            south: minimum.y,
            east: maximum.x,
            north: maximum.y,
        })
    }

    /// What replaces the placeholders of a source address, in the projection of the source.
    pub(crate) fn placeholder_values(&self) -> [(&'static str, String); 4] {
        // 1e-7 degree is 1 cm. Adding 0 turns -0 into 0.
        let text = |value: f64| ((value * 1e7).round() / 1e7 + 0.0).to_string();
        [
            ("west", text(self.west)),
            ("south", text(self.south)),
            ("east", text(self.east)),
            ("north", text(self.north)),
        ]
    }

    /// Whether the box around the points meets this area.
    pub(crate) fn touches(&self, points: &[DVec2]) -> bool {
        Self::around(points.iter().copied()).is_some_and(|other| {
            other.west <= self.east
                && other.east >= self.west
                && other.south <= self.north
                && other.north >= self.south
        })
    }
}

/// Converts between the projection of a source and the route.
///
/// Source coordinates are always in the order `x` = east or longitude, `y` = north or latitude, in
/// the units of the projection (degrees for WGS84), whatever order the EPSG definition states.
pub struct Converter {
    source: Proj,
    route: Proj,
}

impl Converter {
    pub fn new(epsg_code: u16, route: &Projection) -> anyhow::Result<Self> {
        let source = Proj::from_epsg_code(epsg_code)
            .map_err(|error| anyhow!("projection: cannot use EPSG:{epsg_code} ({error})"))?;
        let route = Proj::from_proj_string(&format!(
            "+proj=tmerc +lat_0={} +lon_0={} +k=1 +x_0=0 +y_0=0 +datum=WGS84 +units=m +no_defs",
            route.central_latitude_degrees, route.central_longitude_degrees
        ))
        .map_err(|error| anyhow!("projection of the route: {error}"))?;
        Ok(Self { source, route })
    }

    pub fn source_to_route(&self, position: DVec2) -> anyhow::Result<DVec2> {
        convert(&self.source, &self.route, position)
    }

    pub fn route_to_source(&self, position: DVec2) -> anyhow::Result<DVec2> {
        convert(&self.route, &self.source, position)
    }

    /// The box around the area in source coordinates.
    pub(crate) fn source_bounds(&self, area: &Area) -> anyhow::Result<Area> {
        area.validate()?;
        let mut boundary = Vec::new();
        for step in 0..=POINTS_PER_EDGE {
            let ratio = f64::from(step) / f64::from(POINTS_PER_EDGE);
            let east = area.west + ratio * area.width();
            let north = area.south + ratio * area.height();
            for position in [
                dvec2(east, area.south),
                dvec2(east, area.north),
                dvec2(area.west, north),
                dvec2(area.east, north),
            ] {
                boundary.push(self.route_to_source(position)?);
            }
        }
        Ok(Area::around(boundary).expect("the boundary has points"))
    }
}

fn convert(from: &Proj, to: &Proj, position: DVec2) -> anyhow::Result<DVec2> {
    let mut point = (position.x, position.y, 0.0);
    if from.is_latlong() {
        point = (point.0.to_radians(), point.1.to_radians(), 0.0);
    }
    transform(from, to, &mut point)
        .map_err(|error| anyhow!("position {position}: cannot be projected ({error})"))?;
    if to.is_latlong() {
        point = (point.0.to_degrees(), point.1.to_degrees(), 0.0);
    }
    let converted = dvec2(point.0, point.1);
    ensure!(
        converted.is_finite(),
        "position {position}: outside the projection"
    );
    Ok(converted)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROUTE: Projection = Projection {
        central_latitude_degrees: 43.4,
        central_longitude_degrees: 3.7,
    };

    /// Expected values computed with pyproj 3 (PROJ 9).
    #[test]
    fn projections_match_proj() {
        let cases = [
            // Near Frontignan.
            (4326, dvec2(3.75, 43.44), dvec2(4047.83609, 4445.25137)),
            (
                2154,
                dvec2(760744.839299, 6260387.846878),
                dvec2(4047.83609, 4445.25137),
            ),
            (
                3857,
                dvec2(417448.090475, 5379185.950498),
                dvec2(4047.83609, 4445.25137),
            ),
            // Avignon and Port-Bou, the two ends of the line.
            (4326, dvec2(4.81, 43.95), dvec2(89103.82014, 61707.30797)),
            (
                2154,
                dvec2(713186.659604, 6147801.085069),
                dvec2(-44437.00412, -107617.06495),
            ),
        ];
        for (epsg_code, source, route) in cases {
            let converter = Converter::new(epsg_code, &ROUTE).unwrap();
            let converted = converter.source_to_route(source).unwrap();
            assert!(
                converted.distance(route) < 0.001,
                "EPSG:{epsg_code}: {converted}, expected {route}"
            );
            let back = converter.route_to_source(converted).unwrap();
            assert!(back.distance(source) < 0.001, "EPSG:{epsg_code}: {back}");
        }
    }
}
