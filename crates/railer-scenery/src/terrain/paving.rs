//! Roads and paved areas: their file, `content-packs/routes/<route>/paving.bin`, and what the ground
//! of a tile needs to draw them.
//!
//! The file starts with `RLPV`. Everything else is a whole number on 4 bytes, little-endian, except
//! the ids of the sources, which are their length and their bytes. Lengths are in centimetres, and
//! positions are x and z in the world:
//! - the version, then the number of sources and for each one its id;
//! - its number of roads, then for each one: surface, width, number of lanes, 1 for a main road,
//!   number of points, points;
//! - its number of areas, then for each one: surface, number of rings, then for each one: number of
//!   corners, corners. The first ring is the outline, the others are its holes.

use std::collections::{BTreeMap, HashMap};

use anyhow::{Context, ensure};
use bytemuck::{Pod, Zeroable};
use glam::{DVec2, Vec2};
use railer_sim::format::roads::{RoadSurface, RoadsFile};
use railer_sim::format::terrain_layers::ClearedKind;

use super::layers::TerrainLayers;
use super::textures::with_smaller_levels;
use super::{FINEST_INTERVALS, SAMPLE_SPACING, TILE_SIZE, TileCoordinates};
use crate::vegetation::{bounds, distance_to_line, edges};

const SIGNATURE: [u8; 4] = *b"RLPV";
const VERSION: i32 = 1;
const UNITS: f64 = 100.0;
const LARGEST_WIDTH: f64 = 100.0;

/// Texels along one side of a tile, at the places of `TileTextures`. Tiles with fewer details have
/// no paving: they are far away, where the aerial image shows it.
const SIDE: usize = FINEST_INTERVALS;
/// Metres on each side of an edge within which the distance to it is known. Must match terrain.wgsl.
pub(super) const EDGE_REACH: f64 = 4.0;
/// Metres added around each area, so that two neighbours leave no dust between them.
const AREA_OVERLAP: f64 = 0.3;
/// The surface of the area is above the number of the road.
const ROAD_NUMBER_BITS: u32 = 13;
const MOST_ROAD_PIECES: usize = (1 << ROAD_NUMBER_BITS) - 1;
/// Longer lines are cut, to look at fewer texels around them.
const LONGEST_PART: f64 = 32.0;

/// Metres. Narrower roads have no marking.
const NARROWEST_PAINTED_ROAD: f64 = 5.0;
const NARROWEST_ROAD_WITH_EDGE_LINES: f64 = 6.0;
/// Metres without marking beside a junction.
const JUNCTION_CLEARANCE: f64 = 7.0;

/// The numbers are those of the file and of terrain.wgsl.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GroundSurface {
    Asphalt = 1,
    OldAsphalt = 2,
    Concrete = 3,
    PavingStones = 4,
    Gravel = 5,
}

/// Positions are x and z in the world.
#[derive(Clone, Debug, PartialEq)]
pub struct Road {
    /// Roads that meet share exactly the same end.
    pub shape: Vec<DVec2>,
    pub surface: GroundSurface,
    /// In metres.
    pub width: f64,
    pub lane_count: u8,
    pub is_main: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PavedArea {
    pub surface: GroundSurface,
    /// The outline, then the holes. They do not repeat their first corner.
    pub rings: Vec<Vec<DVec2>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PavedSource {
    pub roads: Vec<Road>,
    pub areas: Vec<PavedArea>,
}

/// Of a whole route, by source, so that each one can be imported again alone.
#[derive(Debug, Default, PartialEq)]
pub struct Paving {
    sources: BTreeMap<String, PavedSource>,
    /// Around the stations placed on the route, under every other area. Not in the file.
    pub(super) structures: Vec<PavedArea>,
}

/// A straight piece of road, as the graphics card reads it. Must match terrain.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct RoadPiece {
    /// From the corner of the tile.
    start: Vec2,
    end: Vec2,
    half_width: f32,
    /// Metres of road before the start of the piece.
    distance: f32,
    /// Between which the road has its markings.
    paint_start: f32,
    paint_end: f32,
    surface: u32,
    /// 1 when no line separates them.
    lane_count: u32,
    has_edge_lines: u32,
    padding: u32,
}

/// The paving of a detailed tile. Textures hold all their levels one after the other.
pub struct TilePaving {
    /// Distance to the nearest edge of a road, then of an area: 128 on the edge, 255 at `EDGE_REACH`
    /// inside and 1 as far outside.
    pub edges: Vec<[u8; 2]>,
    /// One more than the index of the road, or 0 without any near, then the surface of the area in
    /// the 3 upper bits.
    pub covers: Vec<u16>,
    pub roads: Vec<RoadPiece>,
}

impl GroundSurface {
    fn from_number(number: i32) -> anyhow::Result<Self> {
        [
            Self::Asphalt,
            Self::OldAsphalt,
            Self::Concrete,
            Self::PavingStones,
            Self::Gravel,
        ]
        .into_iter()
        .find(|surface| *surface as i32 == number)
        .with_context(|| format!("the surface {number} does not exist"))
    }
}

impl From<RoadSurface> for GroundSurface {
    fn from(surface: RoadSurface) -> Self {
        match surface {
            RoadSurface::Asphalt => Self::Asphalt,
            RoadSurface::OldAsphalt => Self::OldAsphalt,
            RoadSurface::Concrete => Self::Concrete,
            RoadSurface::PavingStones => Self::PavingStones,
            RoadSurface::Gravel => Self::Gravel,
        }
    }
}

impl From<&RoadsFile> for PavedSource {
    fn from(file: &RoadsFile) -> Self {
        let roads = file
            .roads
            .iter()
            .map(|road| Road {
                // North is -z.
                shape: road
                    .points
                    .iter()
                    .map(|&[east, north]| DVec2::new(east, -north))
                    .collect(),
                surface: road.surface.into(),
                width: road.width,
                lane_count: road.lane_count,
                is_main: road.is_main,
            })
            .collect();
        let areas = file
            .areas
            .iter()
            .map(|area| PavedArea {
                surface: area.surface.into(),
                rings: vec![
                    area.points
                        .iter()
                        .map(|&[east, north]| DVec2::new(east, -north))
                        .collect(),
                ],
            })
            .collect();
        Self { roads, areas }
    }
}

/// Whether the box around the points meets another one.
fn touches(points: &[DVec2], low: DVec2, high: DVec2) -> bool {
    let (first, last) = bounds(points);
    last.cmpge(low).all() && first.cmple(high).all()
}

impl Paving {
    /// Those of every source.
    pub fn roads(&self) -> impl Iterator<Item = &Road> {
        self.sources.values().flat_map(|source| &source.roads)
    }

    /// Those of every source.
    pub fn areas(&self) -> impl Iterator<Item = &PavedArea> {
        self.sources.values().flat_map(|source| &source.areas)
    }

    /// Those of every source.
    pub fn all_roads(&self) -> Vec<Road> {
        self.roads().cloned().collect()
    }

    /// Gives a source all its content at once.
    pub(super) fn set_source(&mut self, id: String, source: PavedSource) {
        self.sources.insert(id, source);
    }

    /// Replaces what this source gave in a box.
    pub fn replace(&mut self, id: String, low: DVec2, high: DVec2, new: PavedSource) {
        let known = self.sources.entry(id).or_default();
        known.roads.retain(|road| !touches(&road.shape, low, high));
        known
            .areas
            .retain(|area| !touches(&area.rings[0], low, high));
        known.roads.extend(new.roads);
        known.areas.extend(new.areas);
    }

    pub(super) fn encode(&self) -> Vec<u8> {
        fn write(bytes: &mut Vec<u8>, number: i32) {
            bytes.extend(number.to_le_bytes());
        }
        fn write_points(bytes: &mut Vec<u8>, points: &[DVec2]) {
            write(bytes, points.len() as i32);
            for coordinate in points.iter().flat_map(|point| point.to_array()) {
                write(bytes, (coordinate * UNITS).round() as i32);
            }
        }
        let mut bytes = SIGNATURE.to_vec();
        write(&mut bytes, VERSION);
        write(&mut bytes, self.sources.len() as i32);
        for (id, PavedSource { roads, areas }) in &self.sources {
            write(&mut bytes, id.len() as i32);
            bytes.extend(id.as_bytes());
            write(&mut bytes, roads.len() as i32);
            for road in roads {
                write(&mut bytes, road.surface as i32);
                write(&mut bytes, (road.width * UNITS).round() as i32);
                write(&mut bytes, i32::from(road.lane_count));
                write(&mut bytes, i32::from(road.is_main));
                write_points(&mut bytes, &road.shape);
            }
            write(&mut bytes, areas.len() as i32);
            for area in areas {
                write(&mut bytes, area.surface as i32);
                write(&mut bytes, area.rings.len() as i32);
                for ring in &area.rings {
                    write_points(&mut bytes, ring);
                }
            }
        }
        bytes
    }

    pub(super) fn decode(bytes: &[u8]) -> anyhow::Result<Self> {
        let rest = bytes
            .strip_prefix(&SIGNATURE)
            .context("this is not a file of paving")?;
        let mut reader = Reader { rest };
        let version = reader.number()?;
        ensure!(
            version == VERSION,
            "version: this game reads version {VERSION}, got {version}"
        );
        let mut paving = Self::default();
        for _ in 0..reader.count()? {
            let id = reader.text()?;
            let mut source = PavedSource::default();
            for _ in 0..reader.count()? {
                source.roads.push(reader.road()?);
            }
            for _ in 0..reader.count()? {
                let surface = GroundSurface::from_number(reader.number()?)?;
                let ring_count = reader.count()?;
                ensure!(ring_count > 0, "an area without an outline");
                let rings = (0..ring_count)
                    .map(|_| reader.points(3))
                    .collect::<anyhow::Result<_>>()?;
                source.areas.push(PavedArea { surface, rings });
            }
            paving.sources.insert(id, source);
        }
        ensure!(reader.rest.is_empty(), "there is more than expected");
        Ok(paving)
    }

    /// Nothing when there is none in the tile. The layers cut the imported roads and areas, not the
    /// ground of the structures.
    pub fn of_tile(&self, tile: TileCoordinates, layers: &TerrainLayers) -> Option<TilePaving> {
        let corner = tile.corner();
        let is_near = |points: &[DVec2], reach: f64| {
            touches(points, corner - reach, corner + TILE_SIZE + reach)
        };
        let roads: Vec<&Road> = self
            .sources
            .values()
            .flat_map(|source| &source.roads)
            .filter(|road| is_near(&road.shape, road.width / 2.0 + EDGE_REACH))
            .collect();
        let mut areas: Vec<&PavedArea> = self
            .sources
            .values()
            .flat_map(|source| &source.areas)
            .filter(|area| is_near(&area.rings[0], EDGE_REACH))
            .collect();
        let structures: Vec<&PavedArea> = self
            .structures
            .iter()
            .filter(|area| is_near(&area.rings[0], EDGE_REACH))
            .collect();
        if roads.is_empty() && areas.is_empty() && structures.is_empty() {
            return None;
        }
        // The smallest are drawn last, over those that contain them.
        areas.sort_by(|first, second| {
            let size = |area: &PavedArea| {
                let (low, high) = bounds(&area.rings[0]);
                (high - low).element_product()
            };
            size(second).total_cmp(&size(first))
        });

        let pieces = road_pieces(&roads, corner);
        let mut road_edges = vec![-EDGE_REACH; SIDE * SIDE];
        let mut covers = vec![0_u16; SIDE * SIDE];
        draw_roads(&pieces, &mut road_edges, &mut covers);
        let mut area_edges = vec![-EDGE_REACH; SIDE * SIDE];
        for area in structures {
            draw_area(area, corner, &mut area_edges, &mut covers);
        }
        let cleared = layers.cleared_distances(ClearedKind::Roads, tile, SIDE);
        let under_areas = cleared
            .as_ref()
            .map(|_| (area_edges.clone(), covers.clone()));
        for area in areas {
            draw_area(area, corner, &mut area_edges, &mut covers);
        }
        if let (Some(cleared), Some((structure_edges, structure_covers))) = (cleared, under_areas) {
            let road_bits = MOST_ROAD_PIECES as u16;
            for (texel, distance) in cleared.into_iter().enumerate() {
                road_edges[texel] = road_edges[texel].min(distance);
                area_edges[texel] = area_edges[texel].min(distance).max(structure_edges[texel]);
                if distance < structure_edges[texel] {
                    covers[texel] =
                        (covers[texel] & road_bits) | (structure_covers[texel] & !road_bits);
                }
                if distance <= -EDGE_REACH {
                    covers[texel] &= !road_bits;
                }
            }
        }

        let edges = road_edges
            .into_iter()
            .zip(area_edges)
            .map(|(road, area)| {
                [road, area].map(|distance| {
                    let share = (distance / EDGE_REACH).clamp(-1.0, 1.0);
                    (share * 127.0 + 128.0).round() as u8
                })
            })
            .collect();
        Some(TilePaving {
            edges: with_smaller_levels(edges, SIDE, |texels: [[u8; 2]; 4]| {
                [0, 1].map(|channel| {
                    let sum: u32 = texels.iter().map(|texel| u32::from(texel[channel])).sum();
                    (sum / 4) as u8
                })
            }),
            covers: with_smaller_levels(covers, SIDE, |texels: [u16; 4]| texels[0]),
            roads: pieces,
        })
    }
}

impl TilePaving {
    /// Metres to the nearest edge, positive on the paving, up to `EDGE_REACH`. `position` is from the
    /// corner of the tile.
    pub fn edge_distance(&self, position: DVec2) -> f64 {
        let last = SIDE - 1;
        let place = (position / SAMPLE_SPACING - 0.5).clamp(DVec2::ZERO, DVec2::splat(last as f64));
        let (column, row) = (place.x as usize, place.y as usize);
        let share = place.fract();
        let texel = |row: usize, column: usize| {
            let [road, area] = self.edges[row.min(last) * SIDE + column.min(last)];
            f64::from(road.max(area))
        };
        let along_row =
            |row: usize| texel(row, column) * (1.0 - share.x) + texel(row, column + 1) * share.x;
        let value = along_row(row) * (1.0 - share.y) + along_row(row + 1) * share.y;
        (value - 128.0) / 127.0 * EDGE_REACH
    }
}

struct Reader<'a> {
    rest: &'a [u8],
}

impl Reader<'_> {
    fn number(&mut self) -> anyhow::Result<i32> {
        let (number, rest) = self
            .rest
            .split_first_chunk::<4>()
            .context("the file is cut")?;
        self.rest = rest;
        Ok(i32::from_le_bytes(*number))
    }

    fn count(&mut self) -> anyhow::Result<usize> {
        usize::try_from(self.number()?).context("expected a number above 0")
    }

    fn text(&mut self) -> anyhow::Result<String> {
        let length = self.count()?;
        let (text, rest) = self
            .rest
            .split_at_checked(length)
            .context("the file is cut")?;
        self.rest = rest;
        Ok(std::str::from_utf8(text)
            .context("expected text in UTF-8")?
            .to_owned())
    }

    fn points(&mut self, least_count: usize) -> anyhow::Result<Vec<DVec2>> {
        let count = self.count()?;
        ensure!(
            count >= least_count,
            "expected {least_count} points or more, got {count}"
        );
        (0..count)
            .map(|_| {
                let (east, south) = (self.number()?, self.number()?);
                anyhow::Ok(DVec2::new(f64::from(east), f64::from(south)) / UNITS)
            })
            .collect()
    }

    fn road(&mut self) -> anyhow::Result<Road> {
        let surface = GroundSurface::from_number(self.number()?)?;
        let width = f64::from(self.number()?) / UNITS;
        ensure!(
            width > 0.0 && width <= LARGEST_WIDTH,
            "expected a width up to {LARGEST_WIDTH} m, got {width}"
        );
        Ok(Road {
            surface,
            width,
            lane_count: u8::try_from(self.number()?).context("expected up to 255 lanes")?,
            is_main: self.number()? != 0,
            shape: self.points(2)?,
        })
    }
}

/// Those near the tile whose corner is given.
fn road_pieces(roads: &[&Road], corner: DVec2) -> Vec<RoadPiece> {
    let key = |place: DVec2| {
        (place * UNITS)
            .to_array()
            .map(|metres| metres.round() as i64)
    };
    let is_paved = |road: &Road| road.surface != GroundSurface::Gravel;
    let mut road_ends: HashMap<_, usize> = HashMap::new();
    for road in roads.iter().filter(|road| is_paved(road)) {
        for end in [road.shape.first(), road.shape.last()]
            .into_iter()
            .flatten()
        {
            *road_ends.entry(key(*end)).or_default() += 1;
        }
    }
    let clearance = |end: DVec2| {
        let is_junction = road_ends.get(&key(end)).is_some_and(|count| *count > 2);
        if is_junction { JUNCTION_CLEARANCE } else { 0.0 }
    };

    let mut pieces = Vec::new();
    for road in roads {
        let length: f64 = road
            .shape
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .sum();
        let paint_start = clearance(road.shape[0]);
        let paint_end = length - clearance(road.shape[road.shape.len() - 1]);
        let is_painted = is_paved(road)
            && road.lane_count > 1
            && road.width >= NARROWEST_PAINTED_ROAD
            && paint_end > paint_start;
        let has_edge_lines =
            is_painted && road.is_main && road.width >= NARROWEST_ROAD_WITH_EDGE_LINES;
        let reach = road.width / 2.0 + EDGE_REACH;
        let mut distance = 0.0;
        for pair in road.shape.windows(2) {
            let piece_start = distance;
            let piece_length = pair[0].distance(pair[1]);
            distance += piece_length;
            if piece_length == 0.0 || !touches(pair, corner - reach, corner + TILE_SIZE + reach) {
                continue;
            }
            pieces.push(RoadPiece {
                start: (pair[0] - corner).as_vec2(),
                end: (pair[1] - corner).as_vec2(),
                half_width: (road.width / 2.0) as f32,
                distance: piece_start as f32,
                paint_start: paint_start as f32,
                paint_end: paint_end as f32,
                surface: road.surface as u32,
                lane_count: if is_painted {
                    u32::from(road.lane_count)
                } else {
                    1
                },
                has_edge_lines: u32::from(has_edge_lines),
                padding: 0,
            });
        }
    }
    if pieces.len() > MOST_ROAD_PIECES {
        log::warn!(
            "a tile has {} pieces of road, some are left out",
            pieces.len()
        );
        pieces.truncate(MOST_ROAD_PIECES);
    }
    pieces
}

/// Distances to the edges, and the number of the road to which each texel belongs.
fn draw_roads(pieces: &[RoadPiece], road_edges: &mut [f64], covers: &mut [u16]) {
    /// Metres. A path never cuts the edge of a road that it meets.
    const PRIORITY_OVER_PATHS: f64 = 1000.0;
    let mut priorities = vec![-EDGE_REACH; SIDE * SIDE];
    for (number, piece) in (1_u16..).zip(pieces) {
        let (start, end) = (piece.start.as_dvec2(), piece.end.as_dvec2());
        let half_width = f64::from(piece.half_width);
        for_each_texel_near(start, end, half_width + EDGE_REACH, |texel, place| {
            let edge = half_width - distance_to_line(place, start, end);
            let mut priority = edge;
            if edge > 0.0 && piece.surface != GroundSurface::Gravel as u32 {
                priority += PRIORITY_OVER_PATHS;
            }
            if priority > priorities[texel] {
                priorities[texel] = priority;
                covers[texel] = number;
            }
            road_edges[texel] = road_edges[texel].max(edge);
        });
    }
}

fn draw_area(area: &PavedArea, corner: DVec2, area_edges: &mut [f64], covers: &mut [u16]) {
    let rings: Vec<Vec<DVec2>> = area
        .rings
        .iter()
        .map(|ring| ring.iter().map(|place| *place - corner).collect())
        .collect();
    let (low, high) = bounds(&rings[0]);
    // One texel more than what is read, against roundings.
    let reach = EDGE_REACH + SAMPLE_SPACING;
    let texel_index = |metres: f64| ((metres / SAMPLE_SPACING).max(0.0) as usize).min(SIDE);
    let columns = texel_index(low.x - reach)..texel_index(high.x + reach + SAMPLE_SPACING);
    let rows = texel_index(low.y - reach)..texel_index(high.y + reach + SAMPLE_SPACING);
    let mut distances = vec![EDGE_REACH; columns.len() * rows.len()];
    for (start, end) in rings.iter().flat_map(|ring| edges(ring)) {
        for_each_texel_near(start, end, EDGE_REACH, |texel, place| {
            let (row, column) = (texel / SIDE, texel % SIDE);
            if rows.contains(&row) && columns.contains(&column) {
                let known =
                    &mut distances[(row - rows.start) * columns.len() + column - columns.start];
                *known = known.min(distance_to_line(place, start, end));
            }
        });
    }

    let surface = (area.surface as u16) << ROAD_NUMBER_BITS;
    for row in rows.clone() {
        let y = (row as f64 + 0.5) * SAMPLE_SPACING;
        let mut crossings: Vec<f64> = rings
            .iter()
            .flat_map(|ring| edges(ring))
            .filter(|(start, end)| (start.y > y) != (end.y > y))
            .map(|(start, end)| start.x + (end.x - start.x) * (y - start.y) / (end.y - start.y))
            .collect();
        crossings.sort_by(f64::total_cmp);
        for column in columns.clone() {
            let x = (column as f64 + 0.5) * SAMPLE_SPACING;
            let is_inside = crossings.partition_point(|crossing| *crossing <= x) % 2 == 1;
            let distance = distances[(row - rows.start) * columns.len() + column - columns.start];
            let edge = if is_inside { distance } else { -distance } + AREA_OVERLAP;
            let texel = row * SIDE + column;
            if edge > 0.0 || edge > area_edges[texel] {
                covers[texel] = (covers[texel] & MOST_ROAD_PIECES as u16) | surface;
            }
            area_edges[texel] = area_edges[texel].max(edge);
        }
    }
}

/// Gives the index and the middle of texels: all those within `reach` of the line, and some others.
/// Some come several times. Positions are from the corner of the tile.
fn for_each_texel_near(start: DVec2, end: DVec2, reach: f64, mut visit: impl FnMut(usize, DVec2)) {
    let part_count = (start.distance(end) / LONGEST_PART).ceil().max(1.0) as usize;
    let place_at = |part: usize| start.lerp(end, part as f64 / part_count as f64);
    let index = |samples: f64| (samples.max(0.0) as usize).min(SIDE);
    for part in 0..part_count {
        let (first, last) = (place_at(part), place_at(part + 1));
        let low = (first.min(last) - reach) / SAMPLE_SPACING;
        let high = (first.max(last) + reach) / SAMPLE_SPACING;
        for row in index(low.y)..index(high.y + 1.0) {
            for column in index(low.x)..index(high.x + 1.0) {
                let place = (DVec2::new(column as f64, row as f64) + 0.5) * SAMPLE_SPACING;
                visit(row * SIDE + column, place);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use railer_sim::format::scenery::{SceneryFile, SceneryId};
    use railer_sim::format::terrain_layers::{
        FadeShape, TerrainBox, TerrainEffect, TerrainEffectKind, TerrainLayer, TerrainShape,
    };

    use super::*;

    const TILE: TileCoordinates = TileCoordinates { east: 1, south: -1 };

    /// In the tile: a road from west to east with a path that ends on it, and a square car park with
    /// a hole, on a larger paved area.
    fn paving() -> Paving {
        let corner = TILE.corner();
        let points = |points: &[(f64, f64)]| -> Vec<DVec2> {
            points
                .iter()
                .map(|&(x, y)| corner + DVec2::new(x, y))
                .collect()
        };
        let square = |x: f64, y: f64, side: f64| {
            points(&[(x, y), (x + side, y), (x + side, y + side), (x, y + side)])
        };
        let source = PavedSource {
            roads: vec![
                Road {
                    shape: points(&[(-50.0, 100.0), (500.25, 100.0), (1200.0, 100.0)]),
                    surface: GroundSurface::Asphalt,
                    width: 7.0,
                    lane_count: 2,
                    is_main: true,
                },
                Road {
                    shape: points(&[(300.0, 100.0), (300.0, 200.0)]),
                    surface: GroundSurface::Gravel,
                    width: 2.0,
                    lane_count: 1,
                    is_main: false,
                },
            ],
            areas: vec![
                PavedArea {
                    surface: GroundSurface::Concrete,
                    rings: vec![square(420.0, 420.0, 40.0), square(435.0, 435.0, 10.0)],
                },
                PavedArea {
                    surface: GroundSurface::OldAsphalt,
                    rings: vec![square(400.0, 400.0, 34.0)],
                },
                PavedArea {
                    surface: GroundSurface::PavingStones,
                    rings: vec![square(600.0, 600.0, 300.0)],
                },
            ],
        };
        let mut paving = Paving::default();
        paving.replace("roads".to_owned(), DVec2::ZERO, DVec2::ZERO, source);
        paving
    }

    #[test]
    fn paving_comes_back_identical_and_a_cut_file_is_refused() {
        let whole = paving();
        let bytes = whole.encode();
        assert_eq!(Paving::decode(&bytes).unwrap(), whole);
        for length in 0..bytes.len() {
            assert!(Paving::decode(&bytes[..length]).is_err(), "{length}");
        }
    }

    #[test]
    fn importing_a_box_again_only_replaces_what_touches_it() {
        let mut paving = paving();
        let corner = TILE.corner();
        paving.replace(
            "roads".to_owned(),
            corner + 550.0,
            corner + 650.0,
            PavedSource::default(),
        );
        let source = &paving.sources["roads"];
        assert_eq!((source.roads.len(), source.areas.len()), (2, 2));
    }

    #[test]
    fn the_ground_of_a_structure_stays_under_the_other_areas() {
        let mut paving = paving();
        let corner = TILE.corner();
        // Smaller than the concrete, which would put it on top.
        let outline = [
            (410.0, 440.0),
            (430.0, 440.0),
            (430.0, 450.0),
            (410.0, 450.0),
        ];
        paving.structures.push(PavedArea {
            surface: GroundSurface::Asphalt,
            rings: vec![outline.map(|(x, y)| corner + DVec2::new(x, y)).to_vec()],
        });
        let tile = paving.of_tile(TILE, &TerrainLayers::default()).unwrap();
        let surface_at = |x: f64, y: f64| {
            let texel = |metres: f64| (metres / SAMPLE_SPACING) as usize;
            tile.covers[texel(y) * SIDE + texel(x)] >> ROAD_NUMBER_BITS
        };
        assert_eq!(surface_at(415.0, 445.0), GroundSurface::Asphalt as u16);
        assert_eq!(surface_at(425.0, 445.0), GroundSurface::Concrete as u16);
    }

    #[test]
    fn a_layer_that_clears_roads_cuts_them_at_its_edge() {
        let corner = TILE.corner();
        let layer = TerrainLayer {
            id: SceneryId(1),
            name: String::new(),
            is_visible: true,
            group: None,
            shape: TerrainShape::Rectangle(TerrainBox {
                centre: [corner.x + 200.0, -(corner.y + 100.0)],
                width: 100.0,
                length: 50.0,
                heading_degrees: 0.0,
            }),
            effects: vec![TerrainEffect {
                is_enabled: true,
                size: 0.0,
                fade: 0.0,
                fade_shape: FadeShape::Smooth,
                unevenness_percent: 0,
                strength_percent: 100,
                kind: TerrainEffectKind::Clear {
                    kinds: vec![ClearedKind::Roads],
                },
            }],
        };
        let layers = TerrainLayers::new(&SceneryFile {
            terrain_layers: vec![Arc::new(layer)],
            ..SceneryFile::default()
        });
        let tile = paving().of_tile(TILE, &layers).unwrap();
        let distance = |x: f64| tile.edge_distance(DVec2::new(x, 100.0));
        assert!(distance(200.0) < -3.9 && distance(152.0) < -1.5);
        assert!(distance(148.0) > 1.5 && distance(300.0) > 3.0);
    }

    #[test]
    fn distances_and_surfaces_are_right_around_the_edges() {
        let tile = paving().of_tile(TILE, &TerrainLayers::default()).unwrap();
        let cover_at = |x: f64, y: f64| {
            let texel = |metres: f64| (metres / SAMPLE_SPACING) as usize;
            let cover = tile.covers[texel(y) * SIDE + texel(x)];
            (
                usize::from(cover) & MOST_ROAD_PIECES,
                cover >> ROAD_NUMBER_BITS,
            )
        };
        for (x, y, expected) in [
            (700.0, 100.0, 3.5),
            (700.3, 103.0, 0.5),
            (700.0, 96.0, -0.5),
            (700.0, 110.0, -4.0),
            // Just inside and outside the car park, then in the middle of its hole.
            (450.0, 459.0, 1.0 + AREA_OVERLAP),
            (450.0, 461.0, -1.0 + AREA_OVERLAP),
            (440.0, 440.0, -4.0 + AREA_OVERLAP),
            (750.0, 750.0, 4.0),
        ] {
            let distance = tile.edge_distance(DVec2::new(x, y));
            // The roads are not drawn sharper than a texel along their middle.
            assert!((distance - expected).abs() < 0.35, "{x} {y}: {distance}");
        }
        // Both pieces of the road, then the path that must not cut its edge.
        assert_eq!(cover_at(200.0, 100.0).0, 1);
        assert_eq!(cover_at(900.0, 100.0).0, 2);
        assert_eq!(cover_at(300.0, 102.0).0, 1);
        assert_eq!(cover_at(300.0, 150.0).0, 3);
        // The smaller of two areas is on top.
        assert_eq!(cover_at(428.0, 428.0).1, GroundSurface::OldAsphalt as u16);
        assert_eq!(cover_at(455.0, 455.0).1, GroundSurface::Concrete as u16);

        assert_eq!(
            (tile.roads[0].lane_count, tile.roads[0].has_edge_lines),
            (2, 1)
        );
        assert_eq!(tile.roads[1].distance, 550.25);
        assert_eq!(tile.roads[2].lane_count, 1);
        assert!(
            paving()
                .of_tile(
                    TileCoordinates { east: 5, south: 5 },
                    &TerrainLayers::default()
                )
                .is_none()
        );
    }
}
