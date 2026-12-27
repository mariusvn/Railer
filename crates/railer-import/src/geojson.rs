//! GeoJSON, read with the field mapping of the source. A bare list of features is accepted too, as
//! well as `fields` for `properties`: open data portals once exported files in that form.

use anyhow::{Context, bail, ensure};
use glam::{DVec2, dvec2};
use serde::Deserialize;
use serde_json::value::RawValue;
use serde_json::{Map, Value};

use crate::features::{
    Building, CurveSection, GradientSection, ImportedFeatures, LineSection, LineShape, PavedArea,
    PlantedArea, RailwayPoint, RailwayPointKind, Road, RunningDirection, Side, SkippedFeature,
    Track, WaterArea, line_code, piece_identifier, ring,
};
use crate::kilometre_point::parse_kilometre_point;
use crate::projection::{Area, Converter};
use crate::source::{FeatureContent, Field, Meaning, Source};

struct Polygon {
    /// Among those of its feature.
    index: usize,
    outline: Vec<DVec2>,
    holes: Vec<Vec<DVec2>>,
}

pub(crate) struct Page {
    pub features: ImportedFeatures,
    /// Features read, including those outside the area.
    pub feature_count: usize,
    /// Features the service has in all, when it says so.
    pub matched_count: Option<usize>,
}

/// Features are parsed one by one, so that a wrong one does not lose the others.
#[derive(Deserialize)]
struct Collection<'text> {
    #[serde(borrow)]
    features: Vec<&'text RawValue>,
    #[serde(default, rename = "numberMatched")]
    number_matched: Value,
}

#[derive(Deserialize)]
struct Feature {
    #[serde(default)]
    id: Value,
    geometry: Option<Geometry>,
    #[serde(alias = "fields")]
    properties: Option<Map<String, Value>>,
}

/// Positions are east then north, or longitude then latitude, with an optional height.
#[derive(Deserialize)]
#[serde(tag = "type", content = "coordinates")]
enum Geometry {
    Point(Vec<f64>),
    LineString(Vec<Vec<f64>>),
    MultiLineString(Vec<Vec<Vec<f64>>>),
    Polygon(Vec<Vec<Vec<f64>>>),
    MultiPolygon(Vec<Vec<Vec<Vec<f64>>>>),
}

pub(crate) fn parse(
    bytes: &[u8],
    source: &Source,
    content: FeatureContent,
    converter: &Converter,
    area: &Area,
) -> anyhow::Result<Page> {
    let text = std::str::from_utf8(bytes).context("expected GeoJSON in UTF-8")?;
    let collection = if text.trim_start().starts_with('[') {
        Collection {
            features: serde_json::from_str(text).context("expected a list of features")?,
            number_matched: Value::Null,
        }
    } else {
        serde_json::from_str(text).context("expected a GeoJSON FeatureCollection")?
    };

    let mut features = ImportedFeatures::default();
    for (index, raw_feature) in collection.features.iter().enumerate() {
        let mut identifier = format!("feature {index}");
        let result = serde_json::from_str::<Feature>(raw_feature.get())
            .map_err(anyhow::Error::from)
            .and_then(|feature| {
                let mut record = Record {
                    source,
                    converter,
                    area,
                    properties: feature.properties.unwrap_or_default(),
                    identifier: String::new(),
                };
                if let Some(text) = record.text(Field::Identifier).or(value_text(&feature.id)) {
                    identifier = text;
                }
                record.identifier.clone_from(&identifier);
                record.import(content, feature.geometry, &mut features)
            });
        if let Err(error) = result {
            features.skipped.push(SkippedFeature {
                identifier,
                reason: format!("{error:#}"),
            });
        }
    }
    Ok(Page {
        features,
        feature_count: collection.features.len(),
        matched_count: collection
            .number_matched
            .as_u64()
            .and_then(|count| count.try_into().ok()),
    })
}

struct Record<'a> {
    source: &'a Source,
    converter: &'a Converter,
    area: &'a Area,
    properties: Map<String, Value>,
    identifier: String,
}

impl Record<'_> {
    fn import(
        &self,
        content: FeatureContent,
        geometry: Option<Geometry>,
        features: &mut ImportedFeatures,
    ) -> anyhow::Result<()> {
        match content {
            FeatureContent::Tracks => {
                for shape in self.lines(geometry)? {
                    if self.area.touches(&shape) {
                        features.tracks.push(self.track(shape));
                    }
                }
            }
            FeatureContent::Signals => {
                features
                    .points
                    .extend(self.point(RailwayPointKind::Signal, geometry)?);
            }
            FeatureContent::LevelCrossings => {
                features
                    .points
                    .extend(self.point(RailwayPointKind::LevelCrossing, geometry)?);
            }
            FeatureContent::Buildings => self.import_buildings(geometry, features)?,
            FeatureContent::Water => self.import_water(geometry, features)?,
            FeatureContent::Vegetation => self.import_vegetation(geometry, features)?,
            FeatureContent::Roads => self.import_roads(geometry, features)?,
            FeatureContent::PavedAreas => self.import_paved_areas(geometry, features)?,
            FeatureContent::Gradients => {
                if let Some(section) = self.section(geometry)? {
                    let per_mille = self.per_mille()?;
                    features
                        .gradients
                        .push(GradientSection { section, per_mille });
                }
            }
            FeatureContent::Curves => {
                if let Some(section) = self.section(geometry)? {
                    let radius = self.radius()?;
                    features.curves.push(CurveSection { section, radius });
                }
            }
            FeatureContent::LineShapes => {
                let shapes = self.lines(geometry)?;
                let [shape] = <[_; 1]>::try_from(shapes)
                    .map_err(|shapes| anyhow::anyhow!("expected 1 line, got {}", shapes.len()))?;
                if self.area.touches(&shape) {
                    features.line_shapes.push(LineShape {
                        identifier: self.identifier.clone(),
                        line: self.line()?,
                        line_part: self.text(Field::LinePart),
                        name: self.text(Field::Name),
                        start_kilometre_point: self.kilometre_point(Field::KilometrePoint)?,
                        end_kilometre_point: self.kilometre_point(Field::EndKilometrePoint)?,
                        shape,
                    });
                }
            }
        }
        Ok(())
    }

    fn track(&self, shape: Vec<DVec2>) -> Track {
        Track {
            identifier: self.identifier.clone(),
            shape,
            name: self.text(Field::Name),
            line: self.line().ok(),
            track: self.track_name(),
            service: self.text(Field::Service),
            gauges_millimetres: self.number(Field::Gauge).into_iter().collect(),
            electrification: None,
            voltages: self.number(Field::Voltage).into_iter().collect(),
            frequency: None,
            maximum_speed_kilometres_per_hour: self.number(Field::MaximumSpeed),
            structure: None,
            layer: 0,
        }
    }

    /// `None` outside the area.
    fn point(
        &self,
        kind: RailwayPointKind,
        geometry: Option<Geometry>,
    ) -> anyhow::Result<Option<RailwayPoint>> {
        let position = match geometry {
            Some(Geometry::Point(coordinates)) => Some(self.position(&coordinates)?),
            Some(_) => bail!("expected a point"),
            None => None,
        };
        let line = self.line().ok();
        let kilometre_point = self.kilometre_point(Field::KilometrePoint).ok();
        match position {
            Some(position) if !self.area.touches(&[position]) => return Ok(None),
            None => ensure!(
                line.is_some() && kilometre_point.is_some(),
                "no position, and no line with a kilometre point"
            ),
            Some(_) => {}
        }
        Ok(Some(RailwayPoint {
            identifier: self.identifier.clone(),
            kind,
            position,
            name: self.text(Field::Name),
            category: self.text(Field::Category),
            line,
            line_part: self.text(Field::LinePart),
            track: self.track_name(),
            kilometre_point,
            direction: match self.meaning(Field::RunningDirection) {
                Some(Meaning::IncreasingKilometrePoints) => {
                    Some(RunningDirection::IncreasingKilometrePoints)
                }
                Some(Meaning::DecreasingKilometrePoints) => {
                    Some(RunningDirection::DecreasingKilometrePoints)
                }
                Some(Meaning::BothDirections) => Some(RunningDirection::Both),
                _ => None,
            },
            side: match self.meaning(Field::Side) {
                Some(Meaning::Left) => Some(Side::Left),
                Some(Meaning::Right) => Some(Side::Right),
                Some(Meaning::Above) => Some(Side::Above),
                _ => None,
            },
        }))
    }

    fn import_buildings(
        &self,
        geometry: Option<Geometry>,
        features: &mut ImportedFeatures,
    ) -> anyhow::Result<()> {
        for polygon in self.polygons(geometry)? {
            features.buildings.push(Building {
                identifier: self.identifier.clone(),
                footprint: polygon.outline,
                holes: polygon.holes,
                height: self.number(Field::Height),
                name: self.text(Field::Name),
                usage: self.text(Field::Use),
            });
        }
        Ok(())
    }

    fn import_water(
        &self,
        geometry: Option<Geometry>,
        features: &mut ImportedFeatures,
    ) -> anyhow::Result<()> {
        if self.meaning(Field::Permanence) == Some(Meaning::Intermittent)
            || self.number(Field::Layer).is_some_and(|layer| layer != 0.0)
        {
            return Ok(());
        }
        for polygon in self.polygons(geometry)? {
            features.water.push(WaterArea {
                identifier: self.identifier.clone(),
                outline: polygon.outline,
                holes: polygon.holes,
            });
        }
        Ok(())
    }

    fn import_vegetation(
        &self,
        geometry: Option<Geometry>,
        features: &mut ImportedFeatures,
    ) -> anyhow::Result<()> {
        let polygons = self.polygons(geometry)?;
        if polygons.is_empty() {
            return Ok(());
        }
        let word = self
            .text(Field::Category)
            .context("Category: expected a kind of vegetation")?;
        let planting = self.source.planting(&word)?;
        for polygon in polygons {
            features.vegetation.push(PlantedArea {
                identifier: piece_identifier(&self.identifier, polygon.index),
                outline: polygon.outline,
                holes: polygon.holes,
                planting: planting.clone(),
            });
        }
        Ok(())
    }

    fn import_roads(
        &self,
        geometry: Option<Geometry>,
        features: &mut ImportedFeatures,
    ) -> anyhow::Result<()> {
        let paving = self.source.paving(&self.category()?)?;
        let small_number = |field: Field| {
            let number = self.number(field)?;
            (1.0..=20.0).contains(&number).then_some(number as u8)
        };
        for (index, shape) in self.lines(geometry)?.into_iter().enumerate() {
            ensure!(shape.len() >= 2, "expected 2 points or more");
            if self.area.touches(&shape) {
                features.roads.push(Road {
                    identifier: piece_identifier(&self.identifier, index),
                    shape,
                    surface: paving.surface,
                    width: self
                        .number(Field::Width)
                        .filter(|width| *width > 0.0)
                        .or(paving.usual_width)
                        .context("Width: expected a number above 0")?,
                    lane_count: small_number(Field::LaneCount),
                    importance: small_number(Field::Importance),
                });
            }
        }
        Ok(())
    }

    fn import_paved_areas(
        &self,
        geometry: Option<Geometry>,
        features: &mut ImportedFeatures,
    ) -> anyhow::Result<()> {
        let paving = self.source.paving(&self.category()?)?;
        for polygon in self.polygons(geometry)? {
            features.paved_areas.push(PavedArea {
                identifier: piece_identifier(&self.identifier, polygon.index),
                outline: polygon.outline,
                holes: polygon.holes,
                surface: paving.surface,
            });
        }
        Ok(())
    }

    fn category(&self) -> anyhow::Result<String> {
        self.text(Field::Category)
            .context("Category: expected a word")
    }

    /// Those that touch the area.
    fn polygons(&self, geometry: Option<Geometry>) -> anyhow::Result<Vec<Polygon>> {
        let polygons = match geometry {
            Some(Geometry::Polygon(rings)) => vec![rings],
            Some(Geometry::MultiPolygon(polygons)) => polygons,
            _ => bail!("expected a polygon"),
        };
        let mut touching: Vec<Polygon> = Vec::new();
        for (index, rings) in polygons.into_iter().enumerate() {
            let mut rings = rings.iter().map(|points| ring(self.line_string(points)?));
            let outline = rings
                .next()
                .context("expected a polygon with an outline")??;
            if self.area.touches(&outline) {
                touching.push(Polygon {
                    index,
                    outline,
                    holes: rings.collect::<anyhow::Result<_>>()?,
                });
            }
        }
        Ok(touching)
    }

    /// `None` outside the area. A section without any position is kept: its kilometre points are
    /// enough to place it.
    fn section(&self, geometry: Option<Geometry>) -> anyhow::Result<Option<LineSection>> {
        let (start_position, mut end_position) = match geometry {
            Some(Geometry::Point(coordinates)) => (Some(self.position(&coordinates)?), None),
            Some(Geometry::LineString(coordinates)) => {
                let shape = self.line_string(&coordinates)?;
                (shape.first().copied(), shape.last().copied())
            }
            Some(_) => bail!("expected a point or a line"),
            None => (None, None),
        };
        if let (Some(east), Some(north)) =
            (self.number(Field::EndEast), self.number(Field::EndNorth))
        {
            end_position = Some(self.converter.source_to_route(dvec2(east, north))?);
        }
        let positions: Vec<DVec2> = [start_position, end_position]
            .into_iter()
            .flatten()
            .collect();
        if !positions.is_empty() && !self.area.touches(&positions) {
            return Ok(None);
        }

        let start_kilometre_point = self.kilometre_point(Field::KilometrePoint)?;
        let end_kilometre_point = self.kilometre_point(Field::EndKilometrePoint)?;
        ensure!(
            start_kilometre_point < end_kilometre_point,
            "expected increasing kilometre points, got {start_kilometre_point} m to {end_kilometre_point} m"
        );
        Ok(Some(LineSection {
            identifier: self.identifier.clone(),
            line: self.line()?,
            line_part: self.text(Field::LinePart),
            track: self.track_name(),
            start_kilometre_point,
            end_kilometre_point,
            start_position,
            end_position,
        }))
    }

    fn per_mille(&self) -> anyhow::Result<f64> {
        let value = self.required_number(Field::Gradient)?;
        if !self.source.fields.contains_key(&Field::GradientDirection) {
            return Ok(value);
        }
        match self.meaning(Field::GradientDirection) {
            Some(Meaning::Uphill) if value >= 0.0 => Ok(value),
            Some(Meaning::Downhill) if value >= 0.0 => Ok(-value),
            Some(Meaning::Level) if value == 0.0 => Ok(0.0),
            _ => bail!(
                "unclear gradient: {value} per mille, direction {:?}",
                self.text(Field::GradientDirection)
            ),
        }
    }

    fn radius(&self) -> anyhow::Result<Option<f64>> {
        let value = self.required_number(Field::Radius)?;
        if !self.source.fields.contains_key(&Field::CurveDirection) {
            return Ok((value != 0.0).then_some(value));
        }
        match self.meaning(Field::CurveDirection) {
            Some(Meaning::Right) if value > 0.0 => Ok(Some(value)),
            Some(Meaning::Left) if value > 0.0 => Ok(Some(-value)),
            Some(Meaning::Straight) if value == 0.0 => Ok(None),
            _ => bail!(
                "unclear curve: radius {value} m, direction {:?}",
                self.text(Field::CurveDirection)
            ),
        }
    }

    fn lines(&self, geometry: Option<Geometry>) -> anyhow::Result<Vec<Vec<DVec2>>> {
        let lines = match geometry {
            Some(Geometry::LineString(points)) => vec![points],
            Some(Geometry::MultiLineString(lines)) => lines,
            _ => bail!("expected a line"),
        };
        lines
            .iter()
            .map(|points| self.line_string(points))
            .collect()
    }

    fn line_string(&self, points: &[Vec<f64>]) -> anyhow::Result<Vec<DVec2>> {
        points
            .iter()
            .map(|coordinates| self.position(coordinates))
            .collect()
    }

    fn position(&self, coordinates: &[f64]) -> anyhow::Result<DVec2> {
        let &[east, north, ..] = coordinates else {
            bail!("expected positions of 2 numbers or more");
        };
        self.converter.source_to_route(dvec2(east, north))
    }

    fn property(&self, field: Field) -> Option<&Value> {
        self.properties.get(self.source.fields.get(&field)?)
    }

    fn text(&self, field: Field) -> Option<String> {
        value_text(self.property(field)?)
    }

    fn number(&self, field: Field) -> Option<f64> {
        match self.property(field)? {
            Value::Number(number) => number.as_f64(),
            Value::String(text) => text.trim().replace(',', ".").parse().ok(),
            _ => None,
        }
        .filter(|number: &f64| number.is_finite())
    }

    fn required_number(&self, field: Field) -> anyhow::Result<f64> {
        self.number(field)
            .with_context(|| format!("{field:?}: expected a number"))
    }

    fn meaning(&self, field: Field) -> Option<Meaning> {
        self.source.meanings.get(&self.text(field)?).copied()
    }

    fn line(&self) -> anyhow::Result<String> {
        self.text(Field::Line)
            .map(|text| line_code(&text))
            .context("Line: expected a line code")
    }

    fn kilometre_point(&self, field: Field) -> anyhow::Result<f64> {
        let text = self.text(field);
        text.as_deref()
            .and_then(parse_kilometre_point)
            .with_context(|| format!("{field:?}: expected a kilometre point, got {text:?}"))
    }

    /// Some sources write `810000-1-V2`: line, part, then track.
    fn track_name(&self) -> Option<String> {
        let name = self.text(Field::Track)?;
        let short_name = self
            .text(Field::Line)
            .zip(self.text(Field::LinePart))
            .and_then(|(line, part)| name.strip_prefix(&format!("{line}-{part}-")));
        Some(short_name.map_or_else(|| name.clone(), str::to_owned))
    }
}

/// Whole numbers are written without decimals: sources mix `1` and `1.0`.
fn value_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.trim().to_owned()).filter(|text| !text.is_empty()),
        Value::Number(number) => Some(match number.as_f64() {
            Some(number) if number.fract() == 0.0 => format!("{number:.0}"),
            _ => number.to_string(),
        }),
        _ => None,
    }
}
