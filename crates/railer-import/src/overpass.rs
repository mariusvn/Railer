//! Answers of the Overpass API (`out body geom`), read with the usual OpenStreetMap tags.

use std::collections::HashMap;

use anyhow::{Context, bail, ensure};
use glam::{DVec2, dvec2};
use serde::Deserialize;
use serde_json::value::RawValue;

use crate::features::{
    Building, ImportedFeatures, PavedArea, PlantedArea, RailwayPoint, RailwayPointKind, Side,
    SkippedFeature, Track, TrackStructure, line_code, piece_identifier, ring,
};
use crate::kilometre_point::parse_kilometre_point;
use crate::projection::{Area, Converter};
use crate::source::Source;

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

/// Tags that say what grows somewhere, the most precise first.
const LAND_COVER_TAGS: [&str; 3] = ["wetland", "natural", "landuse"];

/// Tags that say what a paved area is made of, or else what it is.
const PAVING_TAGS: [&str; 6] = [
    "surface",
    "area:highway",
    "highway",
    "railway",
    "amenity",
    "place",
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
    source: &Source,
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
                import_element(
                    &element,
                    &identifier,
                    source,
                    converter,
                    area,
                    &mut features,
                )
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
    source: &Source,
    converter: &Converter,
    area: &Area,
    features: &mut ImportedFeatures,
) -> anyhow::Result<()> {
    let tags = &element.tags;
    if !source.paving.is_empty() {
        return import_paved_areas(element, identifier, source, converter, area, features);
    }
    let land_cover = LAND_COVER_TAGS.iter().find_map(|name| tags.get(*name));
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
        ElementKind::Way if !tags.contains_key("railway") && land_cover.is_some() => {
            let outline = ring(shape(converter, &element.geometry)?)?;
            if area.touches(&outline)
                && let Some(word) = land_cover
            {
                features.vegetation.push(PlantedArea {
                    identifier: identifier.to_owned(),
                    outline,
                    holes: Vec::new(),
                    planting: source.planting(word)?,
                });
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
            let outlines = member_rings(element, "outer", converter)?;
            let mut holes = member_rings(element, "inner", converter)?;
            if !tags.contains_key("building") {
                let word =
                    land_cover.context("only the relations of buildings and plants are read")?;
                for (index, outline) in outlines.into_iter().enumerate() {
                    let own_holes = take_holes(&mut holes, &outline);
                    if area.touches(&outline) {
                        features.vegetation.push(PlantedArea {
                            identifier: piece_identifier(identifier, index),
                            outline,
                            holes: own_holes,
                            planting: source.planting(word)?,
                        });
                    }
                }
                return Ok(());
            }
            let [footprint] = <[_; 1]>::try_from(outlines).map_err(|outlines| {
                anyhow::anyhow!("expected 1 outline, got {}", outlines.len())
            })?;
            if area.touches(&footprint) {
                features
                    .buildings
                    .push(building(tags, identifier, footprint, holes));
            }
        }
    }
    Ok(())
}

fn import_paved_areas(
    element: &Element,
    identifier: &str,
    source: &Source,
    converter: &Converter,
    area: &Area,
    features: &mut ImportedFeatures,
) -> anyhow::Result<()> {
    let word = PAVING_TAGS
        .iter()
        .find_map(|name| element.tags.get(*name))
        .context("nothing says what covers the ground")?;
    let surface = source.paving(word)?.surface;
    let (outlines, mut holes) = match element.kind {
        ElementKind::Node => bail!("expected an outline"),
        ElementKind::Way => (
            vec![ring(shape(converter, &element.geometry)?)?],
            Vec::new(),
        ),
        ElementKind::Relation => (
            member_rings(element, "outer", converter)?,
            member_rings(element, "inner", converter)?,
        ),
    };
    for (index, outline) in outlines.into_iter().enumerate() {
        let own_holes = take_holes(&mut holes, &outline);
        if area.touches(&outline) {
            features.paved_areas.push(PavedArea {
                identifier: piece_identifier(identifier, index),
                outline,
                holes: own_holes,
                surface,
            });
        }
    }
    Ok(())
}

/// Those that are in this outline. The others stay in the list.
fn take_holes(holes: &mut Vec<Vec<DVec2>>, outline: &[DVec2]) -> Vec<Vec<DVec2>> {
    let (own_holes, other_holes) = std::mem::take(holes)
        .into_iter()
        .partition(|hole| hole.iter().any(|corner| is_inside(outline, *corner)));
    *holes = other_holes;
    own_holes
}

/// Closed outlines. OpenStreetMap cuts the long ones into several ways, in any order and direction.
fn member_rings(
    element: &Element,
    role: &str,
    converter: &Converter,
) -> anyhow::Result<Vec<Vec<DVec2>>> {
    let mut pieces = element
        .members
        .iter()
        .filter(|member| member.role == role)
        .map(|member| shape(converter, &member.geometry))
        .collect::<anyhow::Result<Vec<_>>>()?;
    let mut rings = Vec::new();
    while let Some(mut joined) = pieces.pop() {
        while joined.first() != joined.last() {
            let end = joined.last().copied();
            let next = pieces
                .iter()
                .position(|piece| piece.first().copied() == end || piece.last().copied() == end);
            let Some(index) = next else { break };
            let mut piece = pieces.swap_remove(index);
            if piece.first().copied() != end {
                piece.reverse();
            }
            joined.extend(piece.into_iter().skip(1));
        }
        rings.push(ring(joined)?);
    }
    Ok(rings)
}

/// Even-odd rule.
fn is_inside(outline: &[DVec2], point: DVec2) -> bool {
    let next_corners = outline.iter().cycle().skip(1);
    let crossing_count = outline
        .iter()
        .zip(next_corners)
        .filter(|(start, end)| {
            (start.y > point.y) != (end.y > point.y)
                && point.x < start.x + (end.x - start.x) * (point.y - start.y) / (end.y - start.y)
        })
        .count();
    crossing_count % 2 == 1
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
pub(crate) mod tests {
    use railer_sim::format::parse as parse_file;
    use railer_sim::format::route::Projection;

    use super::*;
    use crate::source::{SourceFile, Surface};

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

    pub fn source(id: &str) -> Source {
        let text = include_str!("../../../content/sources/france.ron");
        let file: SourceFile = parse_file(text).unwrap();
        let mut sources = file.sources.into_iter();
        sources.find(|source| source.id == id).unwrap()
    }

    #[test]
    fn reads_tracks_points_and_buildings() {
        let source = source("osm_railway");
        let features = parse(ANSWER.as_bytes(), &source, &converter(), &AREA).unwrap();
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
        let source = source("osm_coastline");
        let features = parse(answer.as_bytes(), &source, &converter(), &AREA).unwrap();
        assert!(features.tracks.is_empty() && features.skipped.is_empty());
        let [coastline] = &features.coastlines[..] else {
            panic!("expected 1 coastline, got {}", features.coastlines.len());
        };
        assert!(coastline[0].length() < 0.001 && coastline[1].cmpgt(DVec2::splat(800.0)).all());
    }

    #[test]
    fn wetlands_have_plants_and_holes() {
        let area = Area {
            west: -20_000.0,
            south: -20_000.0,
            east: 20_000.0,
            north: 20_000.0,
        };
        let answer = include_str!("../tests/fixtures/wetlands.json");
        let source = source("osm_wetlands");
        let features = parse(answer.as_bytes(), &source, &converter(), &area).unwrap();
        assert!(features.tracks.is_empty() && features.skipped.is_empty());
        let mut found: Vec<(&str, usize, &str)> = features
            .vegetation
            .iter()
            .map(|area| {
                let plants = area.planting.plants[0].as_str();
                (area.identifier.as_str(), area.holes.len(), plants)
            })
            .collect();
        found.sort_unstable();
        assert_eq!(
            found,
            [
                ("relation/7481749", 1, "salt_marsh"),
                ("way/1376100704", 0, "reed_bed"),
                ("way/39960080", 0, "salt_marsh"),
            ]
        );
    }

    /// Two squares of 0.01 degree. The first one is cut in two ways, the second one has the hole.
    #[test]
    fn outlines_in_several_pieces_are_joined() {
        let geometry = |corners: &[(f64, f64)]| {
            let corners: Vec<String> = corners
                .iter()
                .map(|(lat, lon)| format!(r#"{{"lat": {lat}, "lon": {lon}}}"#))
                .collect();
            corners.join(",")
        };
        let square = |south: f64, west: f64, side: f64| {
            geometry(&[
                (south, west),
                (south, west + side),
                (south + side, west + side),
                (south + side, west),
                (south, west),
            ])
        };
        let first_half = geometry(&[(43.40, 3.70), (43.40, 3.71), (43.41, 3.71)]);
        let second_half = geometry(&[(43.40, 3.70), (43.41, 3.70), (43.41, 3.71)]);
        let members = [
            ("outer", first_half),
            ("inner", square(43.424, 3.724, 0.002)),
            ("outer", square(43.42, 3.72, 0.01)),
            ("outer", second_half),
        ]
        .map(|(role, geometry)| {
            format!(r#"{{"type": "way", "role": "{role}", "geometry": [{geometry}]}}"#)
        })
        .join(",");
        let answer = format!(
            r#"{{"elements": [{{"type": "relation", "id": 1, "members": [{members}],
                "tags": {{"natural": "wetland", "wetland": "reedbed"}}}}]}}"#
        );
        let source = source("osm_wetlands");
        let features = parse(answer.as_bytes(), &source, &converter(), &AREA).unwrap();
        assert!(features.skipped.is_empty(), "{:?}", features.skipped);
        let mut found: Vec<(bool, usize, usize)> = features
            .vegetation
            .iter()
            .map(|area| {
                let is_first = area.outline[0].x < 1000.0;
                (is_first, area.outline.len(), area.holes.len())
            })
            .collect();
        found.sort_unstable();
        assert_eq!(found, [(false, 4, 1), (true, 4, 0)]);
        assert_ne!(
            features.vegetation[0].identifier,
            features.vegetation[1].identifier
        );
    }

    #[test]
    fn a_paved_area_takes_the_surface_that_is_known() {
        let square = r#""geometry": [{"lat": 43.40, "lon": 3.70}, {"lat": 43.40, "lon": 3.71},
            {"lat": 43.41, "lon": 3.71}, {"lat": 43.40, "lon": 3.70}]"#;
        let answer = format!(
            r#"{{"elements": [
                {{"type": "way", "id": 1, {square}, "tags": {{"highway": "pedestrian", "surface": "concrete"}}}},
                {{"type": "way", "id": 2, {square}, "tags": {{"amenity": "parking"}}}},
                {{"type": "way", "id": 3, {square}, "tags": {{"amenity": "parking", "surface": "grass"}}}}
            ]}}"#
        );
        let source = source("osm_paved_areas");
        let features = parse(answer.as_bytes(), &source, &converter(), &AREA).unwrap();
        let surfaces: Vec<Surface> = features
            .paved_areas
            .iter()
            .map(|area| area.surface)
            .collect();
        assert_eq!(surfaces, [Surface::Concrete, Surface::OldAsphalt]);
        assert_eq!(features.skipped[0].identifier, "way/3");
    }

    #[test]
    fn an_incomplete_answer_is_refused() {
        let answer = r#"{"elements": [], "remark": "runtime error: Query timed out"}"#;
        assert!(
            parse(
                answer.as_bytes(),
                &source("osm_railway"),
                &converter(),
                &AREA
            )
            .is_err()
        );
    }
}
