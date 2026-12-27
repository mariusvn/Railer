//! Answers of the Overpass API (`out body geom`), read with the usual OpenStreetMap tags.

use std::collections::HashMap;

use anyhow::{Context, bail, ensure};
use glam::{DVec2, dvec2};
use serde::Deserialize;
use serde_json::value::RawValue;

use crate::features::{
    Building, ImportedFeatures, RailwayPoint, RailwayPointKind, Side, SkippedFeature, Track,
    TrackStructure, line_code, ring,
};
use crate::kilometre_point::parse_kilometre_point;
use crate::projection::{Area, Converter};

const KILOMETRES_PER_MILE: f64 = 1.609344;
/// Used when a building only states its number of levels.
const METRES_PER_LEVEL: f64 = 3.0;
const TRACK_KINDS: [&str; 7] = [
    "rail",
    "light_rail",
    "narrow_gauge",
    "subway",
    "tram",
    "preserved",
    "disused",
];
/// Tags that say what a signal is, the main one first.
const SIGNAL_TAGS: [&str; 10] = [
    "railway:signal:main",
    "railway:signal:combined",
    "railway:signal:distant",
    "railway:signal:shunting",
    "railway:signal:speed_limit",
    "railway:signal:speed_limit_distant",
    "railway:signal:minor",
    "railway:signal:stop",
    "railway:signal:whistle",
    "railway:signal:electricity",
];

type Tags = HashMap<String, String>;

#[derive(Deserialize)]
struct Answer<'text> {
    #[serde(borrow)]
    elements: Vec<&'text RawValue>,
    /// Given when the query failed, after an incomplete list of elements.
    remark: Option<String>,
}

#[derive(Deserialize)]
struct Element {
    #[serde(rename = "type")]
    kind: ElementKind,
    id: u64,
    /// Only given for nodes.
    lat: Option<f64>,
    lon: Option<f64>,
    #[serde(default)]
    geometry: Vec<Position>,
    #[serde(default)]
    members: Vec<Member>,
    #[serde(default)]
    tags: Tags,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum ElementKind {
    Node,
    Way,
    Relation,
}

#[derive(Clone, Copy, Deserialize)]
struct Position {
    lat: f64,
    lon: f64,
}

#[derive(Deserialize)]
struct Member {
    role: String,
    #[serde(default)]
    geometry: Vec<Position>,
}

pub(crate) fn parse(
    bytes: &[u8],
    converter: &Converter,
    area: &Area,
) -> anyhow::Result<ImportedFeatures> {
    let answer: Answer = serde_json::from_slice(bytes).context("expected JSON from Overpass")?;
    if let Some(remark) = answer.remark {
        bail!("the query failed: {remark}");
    }
    let mut features = ImportedFeatures::default();
    for (index, raw_element) in answer.elements.iter().enumerate() {
        let mut identifier = format!("element {index}");
        let result = serde_json::from_str::<Element>(raw_element.get())
            .map_err(anyhow::Error::from)
            .and_then(|element| {
                identifier = format!("{:?}/{}", element.kind, element.id).to_lowercase();
                import_element(&element, &identifier, converter, area, &mut features)
            });
        if let Err(error) = result {
            features.skipped.push(SkippedFeature {
                identifier,
                reason: format!("{error:#}"),
            });
        }
    }
    Ok(features)
}

fn import_element(
    element: &Element,
    identifier: &str,
    converter: &Converter,
    area: &Area,
    features: &mut ImportedFeatures,
) -> anyhow::Result<()> {
    let tags = &element.tags;
    match element.kind {
        ElementKind::Node => {
            let (lat, lon) = element
                .lat
                .zip(element.lon)
                .context("expected a position")?;
            let position = convert(converter, Position { lat, lon })?;
            if area.touches(&[position]) {
                features
                    .points
                    .push(railway_point(tags, identifier, position)?);
            }
        }
        ElementKind::Way if tags.contains_key("building") => {
            let footprint = ring(shape(converter, &element.geometry)?)?;
            if area.touches(&footprint) {
                features
                    .buildings
                    .push(building(tags, identifier, footprint, Vec::new()));
            }
        }
        ElementKind::Way
            if tags
                .get("natural")
                .is_some_and(|value| value == "coastline") =>
        {
            let shape = shape(converter, &element.geometry)?;
            if area.touches(&shape) {
                features.coastlines.push(shape);
            }
        }
        ElementKind::Way => {
            let shape = shape(converter, &element.geometry)?;
            ensure!(shape.len() >= 2, "expected 2 points or more");
            if area.touches(&shape) {
                features.tracks.push(track(tags, identifier, shape)?);
            }
        }
        ElementKind::Relation => {
            ensure!(
                tags.contains_key("building"),
                "only the relations of buildings are read"
            );
            let rings = |role: &str| {
                element
                    .members
                    .iter()
                    .filter(|member| member.role == role)
                    .map(|member| ring(shape(converter, &member.geometry)?))
                    .collect::<anyhow::Result<Vec<_>>>()
            };
            let [footprint] = <[_; 1]>::try_from(rings("outer")?).map_err(|outlines| {
                anyhow::anyhow!("expected 1 outline, got {}", outlines.len())
            })?;
            if area.touches(&footprint) {
                let holes = rings("inner")?;
                features
                    .buildings
                    .push(building(tags, identifier, footprint, holes));
            }
        }
    }
    Ok(())
}

fn track(tags: &Tags, identifier: &str, shape: Vec<DVec2>) -> anyhow::Result<Track> {
    let kind = tags.get("railway").map_or("", String::as_str);
    ensure!(
        TRACK_KINDS.contains(&kind),
        "`railway={kind}` is not a track"
    );
    let is_set = |name: &str| tags.get(name).is_some_and(|value| value != "no");
    Ok(Track {
        identifier: identifier.to_owned(),
        shape,
        name: tags.get("name").cloned(),
        line: tags.get("ref").map(|text| line_code(text)),
        track: tags.get("railway:track_ref").cloned(),
        service: tags.get("service").cloned(),
        gauges_millimetres: numbers(tags, "gauge"),
        electrification: tags.get("electrified").cloned(),
        voltages: numbers(tags, "voltage"),
        frequency: numbers(tags, "frequency").first().copied(),
        maximum_speed_kilometres_per_hour: tags.get("maxspeed").and_then(|text| speed(text)),
        structure: Some(if is_set("tunnel") {
            TrackStructure::Tunnel
        } else if is_set("bridge") {
            TrackStructure::Bridge
        } else {
            TrackStructure::Ground
        }),
        layer: tags
            .get("layer")
            .and_then(|text| text.parse().ok())
            .unwrap_or(0),
    })
}

fn railway_point(tags: &Tags, identifier: &str, position: DVec2) -> anyhow::Result<RailwayPoint> {
    let value = tags.get("railway").map_or("", String::as_str);
    let kind = match value {
        "switch" => RailwayPointKind::Switch,
        "railway_crossing" => RailwayPointKind::TrackCrossing,
        "buffer_stop" => RailwayPointKind::BufferStop,
        "derail" => RailwayPointKind::Derailer,
        // `crossing` is for pedestrians only.
        "level_crossing" | "crossing" => RailwayPointKind::LevelCrossing,
        "signal" => RailwayPointKind::Signal,
        "station" | "halt" => RailwayPointKind::Station,
        "stop" => RailwayPointKind::StopPosition,
        "milestone" => RailwayPointKind::KilometrePost,
        _ => bail!("`railway={value}` is not a known point"),
    };
    let category = match kind {
        RailwayPointKind::Signal => SIGNAL_TAGS.iter().find_map(|name| tags.get(*name)).cloned(),
        _ => Some(value.to_owned()),
    };
    Ok(RailwayPoint {
        identifier: identifier.to_owned(),
        kind,
        position: Some(position),
        name: tags.get("name").or(tags.get("ref")).cloned(),
        category,
        line: None,
        line_part: None,
        track: None,
        kilometre_point: tags
            .get("railway:position:exact")
            .or(tags.get("railway:position"))
            .and_then(|text| parse_kilometre_point(text)),
        direction: None,
        side: match tags.get("railway:signal:position").map(String::as_str) {
            Some("left") => Some(Side::Left),
            Some("right") => Some(Side::Right),
            Some("overhead" | "bridge") => Some(Side::Above),
            _ => None,
        },
    })
}

fn building(
    tags: &Tags,
    identifier: &str,
    footprint: Vec<DVec2>,
    holes: Vec<Vec<DVec2>>,
) -> Building {
    let height = tags
        .get("height")
        .and_then(|text| text.trim_end_matches('m').trim().parse().ok());
    let levels = || numbers(tags, "building:levels").first().copied();
    Building {
        identifier: identifier.to_owned(),
        footprint,
        holes,
        height: height.or_else(|| levels().map(|levels| levels * METRES_PER_LEVEL)),
        name: tags.get("name").cloned(),
        usage: tags
            .get("building")
            .filter(|value| *value != "yes")
            .cloned(),
    }
}

/// `160` in km/h or `100 mph`. Words such as `none` give nothing.
fn speed(text: &str) -> Option<f64> {
    match text.strip_suffix("mph") {
        Some(miles) => Some(miles.trim().parse::<f64>().ok()? * KILOMETRES_PER_MILE),
        None => text.parse().ok(),
    }
}

/// OpenStreetMap separates several values with `;`.
fn numbers(tags: &Tags, name: &str) -> Vec<f64> {
    tags.get(name)
        .into_iter()
        .flat_map(|text| text.split(';'))
        .filter_map(|value| value.trim().parse().ok())
        .collect()
}

fn shape(converter: &Converter, positions: &[Position]) -> anyhow::Result<Vec<DVec2>> {
    positions
        .iter()
        .map(|&position| convert(converter, position))
        .collect()
}

fn convert(converter: &Converter, position: Position) -> anyhow::Result<DVec2> {
    converter.source_to_route(dvec2(position.lon, position.lat))
}

#[cfg(test)]
mod tests {
    use railer_sim::format::route::Projection;

    use super::*;

    const ANSWER: &str = include_str!("../tests/fixtures/overpass.json");
    const AREA: Area = Area {
        west: -2000.0,
        south: -1000.0,
        east: 6000.0,
        north: 7000.0,
    };

    fn converter() -> Converter {
        let route = Projection {
            central_latitude_degrees: 43.4,
            central_longitude_degrees: 3.7,
        };
        Converter::new(4326, &route).unwrap()
    }

    #[test]
    fn reads_tracks_points_and_buildings() {
        let features = parse(ANSWER.as_bytes(), &converter(), &AREA).unwrap();
        assert!(features.skipped.is_empty(), "{:?}", features.skipped);

        let [bridge, crossover] = &features.tracks[..] else {
            panic!("expected 2 tracks, got {}", features.tracks.len());
        };
        assert_eq!(bridge.structure, Some(TrackStructure::Bridge));
        assert_eq!(bridge.layer, 1);
        assert_eq!(bridge.gauges_millimetres, [1435.0]);
        assert_eq!(bridge.voltages, [1500.0]);
        assert_eq!(bridge.maximum_speed_kilometres_per_hour, Some(160.0));
        assert_eq!(bridge.line.as_deref(), Some("810000"));
        assert_eq!(crossover.service.as_deref(), Some("crossover"));

        let kinds: Vec<_> = features.points.iter().map(|point| point.kind).collect();
        assert_eq!(
            kinds,
            [
                RailwayPointKind::Switch,
                RailwayPointKind::Switch,
                RailwayPointKind::Station
            ]
        );
        for switch in &features.points[..2] {
            assert!(crossover.shape.contains(&switch.position.unwrap()));
        }
        assert_eq!(features.points[0].kilometre_point, Some(98_249.0));

        assert_eq!(features.buildings.len(), 1);
        assert_eq!(features.buildings[0].holes.len(), 1);
    }

    #[test]
    fn coastlines_keep_their_direction() {
        let answer = r#"{"elements": [{
            "type": "way", "id": 1, "tags": {"natural": "coastline"},
            "geometry": [{"lat": 43.40, "lon": 3.70}, {"lat": 43.41, "lon": 3.71}]
        }]}"#;
        let features = parse(answer.as_bytes(), &converter(), &AREA).unwrap();
        assert!(features.tracks.is_empty() && features.skipped.is_empty());
        let [coastline] = &features.coastlines[..] else {
            panic!("expected 1 coastline, got {}", features.coastlines.len());
        };
        assert!(coastline[0].length() < 0.001 && coastline[1].cmpgt(DVec2::splat(800.0)).all());
    }

    #[test]
    fn an_incomplete_answer_is_refused() {
        let answer = r#"{"elements": [], "remark": "runtime error: Query timed out"}"#;
        assert!(parse(answer.as_bytes(), &converter(), &AREA).is_err());
    }
}
