//! Ordinary buildings, generated from their footprint, their height and their use. The same file
//! always gives the same buildings.
//!
//! In plan, points are east and north. In the world: X east, Y up, Z south.

mod facade;
mod footprint;
mod palette;
mod roof;

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::sync::Arc;

use glam::{DVec2, DVec3};
use railer_sim::format::scenery::GeneratedBuilding;
use railer_sim::track::Track;

use crate::renderer::StaticMesh;
use crate::track_mesh::{Material, MeshBuilder, vertex};
use facade::{WallFrame, add_openings, add_wall_surface, plan_openings};
use footprint::{
    Footprint, SurroundingBox, Wing, contains, distance_to_segment, edges_of, extent, offset_ring,
    outward, split_into_wings,
};
use palette::{
    GRAVEL, HALL_WALLS, JOINERY, METAL_ROOFS, RENDERED_WALL_SHARES, RENDERED_WALLS, ROOF_TILES,
    TRIM,
};
use roof::Roof;

/// Metres, side of the squares whose buildings are gathered in one mesh.
const CELL_SIZE: f64 = 200.0;
/// The same for buildings without details, which take little.
const DISTANT_CELL_SIZE: f64 = 500.0;
/// Metres from the nearest track.
const DETAILED_DISTANCE: f64 = 150.0;
const SIMPLE_DISTANCE: f64 = 500.0;
pub const TRACK_POINT_SPACING: f64 = 25.0;

/// Walls go this far below the lowest ground around the building.
const FOUNDATION_DEPTH: f64 = 0.5;
/// The ground floor is at most this far below the highest ground around.
const DEEPEST_FLOOR: f64 = 0.8;
const LOWEST_EAVES: f64 = 2.0;
/// Of the ground below the rails, where the terrain is unknown.
const GROUND_BELOW_RAILS: f64 = 0.75;

const TILE_STEEPNESS: f64 = 0.3;
const METAL_STEEPNESS: f64 = 0.1;
const ROOF_THICKNESS: f64 = 0.12;
/// Beyond the walls at the ends of a ridge.
const GABLE_OVERHANG: f64 = 0.12;
const PARAPET_HEIGHT: f64 = 0.4;
const PARAPET_WIDTH: f64 = 0.25;

/// Between the walls of two buildings that touch, as drawn in the source.
const SHARED_WALL_GAP: f64 = 0.35;
const SHORTEST_SHARED_WALL: f64 = 0.3;
const WALL_SEARCH_CELL: f64 = 20.0;
/// A wall this much shared has nothing to show below the roof of its neighbour.
const HIDDEN_SHARE: f64 = 0.97;

#[derive(Clone, Copy, Eq, PartialEq)]
enum Detail {
    /// Walls and a roof.
    Distant,
    /// With overhanging roofs and flat windows.
    Simple,
    /// With openings through the walls.
    Detailed,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum BuildingKind {
    House,
    ApartmentBlock,
    /// Garages, garden sheds and other small outbuildings.
    Shed,
    /// Industry, farms, large shops and sports.
    Hall,
    /// Silos and anything else much higher than wide.
    Tank,
}

struct Building {
    /// Or only there for the walls it shares.
    is_drawn: bool,
    seed: u64,
    kind: BuildingKind,
    is_shop: bool,
    detail: Detail,
    footprint: Footprint,
    /// Only the outline of the footprint when the roof is flat.
    wings: Vec<Wing>,
    has_flat_roof: bool,
    /// World heights of the bottom of the walls, of the ground floor and of the eaves.
    base: f64,
    floor: f64,
    eaves: f64,
    /// Among the walls of all buildings.
    walls: Range<usize>,
    has_shared_walls: bool,
}

struct Wall {
    building: usize,
    wing: usize,
    start: DVec2,
    end: DVec2,
    shared_parts: Vec<SharedPart>,
}

/// Where the wall of another building touches this one. Distances are along this wall.
struct SharedPart {
    building: usize,
    start: f64,
    end: f64,
}

struct Colors {
    wall: &'static Material,
    roof: &'static Material,
    joinery: &'static Material,
}

/// `ground_height` takes east and north, like `Terrain::ground_height`. Walls shared with a building
/// that is not in the list are drawn as if it did not exist.
pub fn build_building_meshes(
    buildings: &[Arc<GeneratedBuilding>],
    track: &Track,
    ground_height: impl Fn(f64, f64) -> Option<f64>,
) -> Vec<StaticMesh> {
    let track_points = track_points(track);
    build_some_buildings(
        buildings,
        buildings.len(),
        &track_points,
        true,
        ground_height,
    )
}

/// Along every track, to know which buildings are close to it.
pub fn track_points(track: &Track) -> Vec<DVec3> {
    track
        .segments()
        .flat_map(|(_, segment)| {
            let step_count = (segment.length() / TRACK_POINT_SPACING).ceil() as usize;
            (0..=step_count)
                .map(move |step| segment.pose_at(step as f64 * TRACK_POINT_SPACING).position)
        })
        .collect()
}

/// Only draws the first `drawn_count` buildings. The next ones are their neighbours, for the walls
/// they share. Without details, all of them are drawn as if they were far from the track.
pub fn build_some_buildings(
    buildings: &[Arc<GeneratedBuilding>],
    drawn_count: usize,
    track_points: &[DVec3],
    are_detailed: bool,
    ground_height: impl Fn(f64, f64) -> Option<f64>,
) -> Vec<StaticMesh> {
    let mut planned: Vec<Building> = buildings
        .iter()
        .enumerate()
        .filter_map(|(index, source)| {
            Some(Building {
                is_drawn: index < drawn_count,
                ..plan_building(source, track_points, are_detailed, &ground_height)?
            })
        })
        .collect();
    let mut walls = list_walls(&mut planned);
    find_shared_walls(&mut walls);
    for building in &mut planned {
        building.has_shared_walls = walls[building.walls.clone()]
            .iter()
            .any(|wall| !wall.shared_parts.is_empty());
    }

    let cell_size = if are_detailed {
        CELL_SIZE
    } else {
        DISTANT_CELL_SIZE
    };
    let mut builders: BTreeMap<(i64, i64), MeshBuilder> = BTreeMap::new();
    let colors = choose_colors(&planned, &walls);
    for (building, colors) in planned
        .iter()
        .zip(colors)
        .filter(|(building, _)| building.is_drawn)
    {
        let (west, east) = extent(&building.footprint.outline, DVec2::X);
        let (south, north) = extent(&building.footprint.outline, DVec2::Y);
        let middle = DVec2::new(f64::midpoint(west, east), f64::midpoint(south, north));
        let cell = (middle / cell_size).floor();
        let cell_middle = (cell + 0.5) * cell_size;
        let builder = builders
            .entry((cell.x as i64, cell.y as i64))
            .or_insert_with(|| {
                MeshBuilder::new(DVec3::new(cell_middle.x, building.floor, -cell_middle.y))
            });
        add_building(builder, building, &colors, &planned, &walls);
    }
    builders.into_values().map(MeshBuilder::finish).collect()
}

/// Evenly spread from 0 to 1, and always the same for the same seed and question.
fn chance(seed: u64, question: u64) -> f64 {
    let mut bits = seed
        .wrapping_add(question.wrapping_mul(0xD6E8_FEB8_6659_FD93))
        .wrapping_add(0x9E37_79B9_7F4A_7C15);
    bits = (bits ^ (bits >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    bits = (bits ^ (bits >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    bits ^= bits >> 31;
    (bits >> 11) as f64 / (1_u64 << 53) as f64
}

/// Nothing when the footprint is too small.
fn plan_building(
    source: &GeneratedBuilding,
    track_points: &[DVec3],
    is_detailed: bool,
    ground_height: &impl Fn(f64, f64) -> Option<f64>,
) -> Option<Building> {
    let points =
        |ring: &[[f64; 2]]| -> Vec<DVec2> { ring.iter().copied().map(DVec2::from_array).collect() };
    let holes: Vec<Vec<DVec2>> = source.holes.iter().map(|hole| points(hole)).collect();
    let footprint = Footprint::clean(&points(&source.footprint), &holes)?;
    let surrounding_box = SurroundingBox::around(&footprint.outline);
    let area = footprint.area();
    let height = source.height.max(LOWEST_EAVES);
    let kind = building_kind(source.usage.as_deref(), area, height);
    let seed = u64::from(source.id.0) << 32;

    let corner = footprint.outline[0];
    let (track_distance, rail_height) = track_points
        .iter()
        .map(|point| (corner.distance(DVec2::new(point.x, -point.z)), point.y))
        .min_by(|first, second| first.0.total_cmp(&second.0))
        .unwrap_or((f64::INFINITY, 0.0));
    let nearest_distance = track_distance - surrounding_box.length;
    let detail = if !is_detailed {
        Detail::Distant
    } else if nearest_distance < DETAILED_DISTANCE {
        Detail::Detailed
    } else if nearest_distance < SIMPLE_DISTANCE {
        Detail::Simple
    } else {
        Detail::Distant
    };

    let mut ground_heights: Vec<f64> = edges_of(&footprint.outline)
        .flat_map(|(start, end)| [start, start.midpoint(end)])
        .filter_map(|point| ground_height(point.x, point.y))
        .collect();
    if ground_heights.is_empty() {
        ground_heights.push(rail_height - GROUND_BELOW_RAILS);
    }
    let average = ground_heights.iter().sum::<f64>() / ground_heights.len() as f64;
    let lowest = ground_heights.iter().copied().fold(f64::INFINITY, f64::min);
    let highest = ground_heights
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    let floor = average.max(highest - DEEPEST_FLOOR);

    let has_flat_roof = !footprint.holes.is_empty()
        || has_flat_roof(kind, area, &surrounding_box, chance(seed, 10));
    let wings = if has_flat_roof || detail == Detail::Distant {
        vec![Wing {
            is_cut: vec![false; footprint.outline.len()],
            outline: footprint.outline.clone(),
        }]
    } else {
        split_into_wings(&footprint.outline)
    };
    Some(Building {
        is_drawn: true,
        seed,
        kind,
        is_shop: source.usage.as_deref() == Some("Commercial et services"),
        detail,
        footprint,
        wings,
        has_flat_roof,
        base: lowest - FOUNDATION_DEPTH,
        floor,
        eaves: floor + height,
        walls: 0..0,
        has_shared_walls: false,
    })
}

/// `usage` is a value of `usage_1` in the BD TOPO of IGN. Any other text counts as unknown.
fn building_kind(usage: Option<&str>, area: f64, height: f64) -> BuildingKind {
    let usage = usage.unwrap_or("");
    let is_hall = match usage {
        "Industriel" | "Agricole" | "Sportif" => area >= 80.0,
        "Commercial et services" => area >= 350.0 && height < 9.0,
        "Résidentiel" | "Religieux" | "Annexe" => false,
        _ => area >= 500.0,
    };
    let is_outbuilding = match usage {
        "Industriel" | "Agricole" => true,
        "Annexe" => area < 100.0,
        _ => false,
    };
    if area < 40.0 && height > 7.0 && height > 2.2 * area.sqrt() {
        BuildingKind::Tank
    } else if is_hall {
        BuildingKind::Hall
    } else if is_outbuilding || area < 30.0 || height < 2.4 {
        BuildingKind::Shed
    } else if height >= 9.5 && area >= 250.0 {
        BuildingKind::ApartmentBlock
    } else {
        BuildingKind::House
    }
}

fn has_flat_roof(
    kind: BuildingKind,
    area: f64,
    surrounding_box: &SurroundingBox,
    draw: f64,
) -> bool {
    let filling = area / surrounding_box.area();
    match kind {
        BuildingKind::House => surrounding_box.width > 20.0 || draw < 0.06,
        BuildingKind::ApartmentBlock => surrounding_box.width > 16.0 || filling < 0.8 || draw < 0.5,
        BuildingKind::Shed => area < 9.0 || draw < 0.15,
        BuildingKind::Hall => surrounding_box.width > 45.0 || filling < 0.75 || draw < 0.25,
        BuildingKind::Tank => true,
    }
}

/// One after the other, building by building. Leaves out the cuts between two wings.
fn list_walls(buildings: &mut [Building]) -> Vec<Wall> {
    let mut walls = Vec::new();
    for (building_index, building) in buildings.iter_mut().enumerate() {
        let first = walls.len();
        let mut add_ring = |wing: usize, ring: &[DVec2], is_cut: &[bool]| {
            for (edge, (start, end)) in edges_of(ring).enumerate() {
                if !is_cut.get(edge).is_some_and(|is_cut| *is_cut) {
                    walls.push(Wall {
                        building: building_index,
                        wing,
                        start,
                        end,
                        shared_parts: Vec::new(),
                    });
                }
            }
        };
        for (wing_index, wing) in building.wings.iter().enumerate() {
            add_ring(wing_index, &wing.outline, &wing.is_cut);
        }
        for hole in &building.footprint.holes {
            add_ring(0, hole, &[]);
        }
        building.walls = first..walls.len();
    }
    walls
}

fn find_shared_walls(walls: &mut [Wall]) {
    let mut walls_in_cell: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (index, wall) in walls.iter().enumerate() {
        for cell in cells_around(wall) {
            walls_in_cell.entry(cell).or_default().push(index);
        }
    }
    let shared_parts: Vec<Vec<SharedPart>> = walls
        .iter()
        .map(|wall| {
            let mut candidates: Vec<usize> = cells_around(wall)
                .iter()
                .filter_map(|cell| walls_in_cell.get(cell))
                .flatten()
                .copied()
                .collect();
            candidates.sort_unstable();
            candidates.dedup();
            candidates
                .into_iter()
                .filter_map(|other| shared_part(wall, &walls[other]))
                .collect()
        })
        .collect();
    for (wall, shared_parts) in walls.iter_mut().zip(shared_parts) {
        wall.shared_parts = shared_parts;
    }
}

fn cells_around(wall: &Wall) -> Vec<(i64, i64)> {
    let lowest = wall.start.min(wall.end) - SHARED_WALL_GAP;
    let highest = wall.start.max(wall.end) + SHARED_WALL_GAP;
    let cell = |position: f64| (position / WALL_SEARCH_CELL).floor() as i64;
    (cell(lowest.x)..=cell(highest.x))
        .flat_map(|east| (cell(lowest.y)..=cell(highest.y)).map(move |north| (east, north)))
        .collect()
}

/// Two walls touch when they face each other from both sides of the same line.
fn shared_part(wall: &Wall, other: &Wall) -> Option<SharedPart> {
    let along = (wall.end - wall.start).normalize_or(DVec2::X);
    let other_along = (other.end - other.start).normalize_or(DVec2::X);
    let is_near = |point: DVec2| along.perp_dot(point - wall.start).abs() < SHARED_WALL_GAP;
    if wall.building == other.building
        || along.dot(other_along) > -0.98
        || !is_near(other.start)
        || !is_near(other.end)
    {
        return None;
    }
    let start = along.dot(other.end - wall.start).max(0.0);
    let end = along
        .dot(other.start - wall.start)
        .min(wall.start.distance(wall.end));
    (end - start > SHORTEST_SHARED_WALL).then_some(SharedPart {
        building: other.building,
        start,
        end,
    })
}

fn shared_length(wall: &Wall) -> f64 {
    let lengths = wall.shared_parts.iter().map(|part| part.end - part.start);
    lengths.sum()
}

fn is_mostly_shared(wall: &Wall) -> bool {
    shared_length(wall) > 0.5 * wall.start.distance(wall.end)
}

/// Two buildings that touch have walls of different colours.
fn choose_colors(buildings: &[Building], walls: &[Wall]) -> Vec<Colors> {
    let mut wall_colors: Vec<usize> = Vec::new();
    let mut all_colors = Vec::new();
    for building in buildings {
        let is_hall = matches!(building.kind, BuildingKind::Hall | BuildingKind::Tank);
        let palette: &'static [Material] = if is_hall {
            &HALL_WALLS
        } else {
            &RENDERED_WALLS
        };
        let first_choice = if is_hall {
            (chance(building.seed, 11) * HALL_WALLS.len() as f64) as usize
        } else {
            let total: usize = RENDERED_WALL_SHARES.iter().sum();
            let mut draw = (chance(building.seed, 11) * total as f64) as usize;
            RENDERED_WALL_SHARES
                .iter()
                .position(|&share| {
                    let is_chosen = draw < share;
                    draw = draw.saturating_sub(share);
                    is_chosen
                })
                .unwrap_or(0)
        };
        // Only the neighbours that already have their colour.
        let taken: Vec<usize> = walls[building.walls.clone()]
            .iter()
            .flat_map(|wall| &wall.shared_parts)
            .filter(|part| (buildings[part.building].kind == BuildingKind::Hall) == is_hall)
            .filter_map(|part| wall_colors.get(part.building).copied())
            .collect();
        let color = (0..palette.len())
            .map(|step| (first_choice + step) % palette.len())
            .find(|color| !taken.contains(color))
            .unwrap_or(first_choice);
        wall_colors.push(color);

        let pick = |materials: &'static [Material], question: u64| {
            &materials[(chance(building.seed, question) * materials.len() as f64) as usize]
        };
        all_colors.push(Colors {
            wall: &palette[color],
            roof: if building.has_flat_roof {
                &GRAVEL
            } else if is_hall {
                pick(&METAL_ROOFS, 12)
            } else {
                pick(&ROOF_TILES, 12)
            },
            joinery: pick(&JOINERY, 13),
        });
    }
    all_colors
}

/// The roof of one wing.
struct WingRoof {
    roof: Roof,
    ridge: DVec2,
    outline: Vec<DVec2>,
    /// An attached wing goes on inside the roof of the main body, so that a valley forms where the two
    /// meet.
    extension: Option<Extension>,
}

struct Extension {
    /// After the last corner of the outline, and before the first one.
    corners: [DVec2; 2],
    /// Not deep enough to be hidden by the main roof: it needs a wall.
    is_visible: bool,
}

fn plan_roofs(building: &Building, walls: &[Wall]) -> Vec<WingRoof> {
    let main = &building.wings[0].outline;
    let surrounding_box = SurroundingBox::around(main);
    let shared_along = |direction: DVec2| -> f64 {
        walls
            .iter()
            .filter(|wall| {
                let normal = outward(wall.start, wall.end);
                normal.dot(direction).abs() > 0.7
            })
            .map(shared_length)
            .sum()
    };
    // In a row of houses, the ridge follows the street and the gables are shared.
    let mut ridge = surrounding_box.axis;
    if shared_along(ridge.perp()) > shared_along(ridge) + 1.0 {
        ridge = ridge.perp();
    }
    let steepness = if building.kind == BuildingKind::Hall {
        METAL_STEEPNESS
    } else {
        TILE_STEEPNESS
    };
    let is_compact = surrounding_box.length < 1.5 * surrounding_box.width;
    let has_hips = !building.has_shared_walls
        && match building.kind {
            BuildingKind::House => is_compact && chance(building.seed, 14) < 0.5,
            BuildingKind::ApartmentBlock => true,
            _ => false,
        };
    let mut main_roof = Roof::gable(main, ridge, steepness);
    let main_steepness = main_roof.steepness;
    if has_hips {
        main_roof = main_roof.with_hip(main, ridge).with_hip(main, -ridge);
    }
    let mut roofs = vec![WingRoof {
        roof: main_roof,
        ridge,
        outline: main.clone(),
        extension: None,
    }];
    for wing in &building.wings[1..] {
        let (Some(&first), Some(&last)) = (wing.outline.first(), wing.outline.last()) else {
            continue;
        };
        let inwards = outward(last, first);
        let (right, left) = extent(&wing.outline, inwards.perp());
        let half_width = (left - right) * 0.5;
        let middle = last.midpoint(first);
        let main_depth = edges_of(main)
            .filter_map(|(start, end)| distance_to_segment(middle, inwards, start, end))
            .filter(|distance| *distance > 0.1)
            .fold(f64::INFINITY, f64::min);
        let depth = half_width.min(main_depth * 0.5);
        let mut roof = Roof::gable(&wing.outline, inwards, main_steepness);
        if has_hips {
            roof = roof.with_hip(&wing.outline, inwards);
        }
        roofs.push(WingRoof {
            roof,
            ridge: inwards,
            outline: wing.outline.clone(),
            extension: Some(Extension {
                corners: [last, first].map(|corner| corner + inwards * depth),
                is_visible: depth < half_width - 0.01,
            }),
        });
    }
    roofs
}

fn add_building(
    builder: &mut MeshBuilder,
    building: &Building,
    colors: &Colors,
    buildings: &[Building],
    all_walls: &[Wall],
) {
    let walls = &all_walls[building.walls.clone()];
    let roofs = if building.has_flat_roof {
        vec![WingRoof {
            roof: Roof::flat(),
            ridge: DVec2::X,
            outline: building.footprint.outline.clone(),
            extension: None,
        }]
    } else {
        plan_roofs(building, walls)
    };
    let has_parapet =
        building.has_flat_roof && !matches!(building.kind, BuildingKind::Shed | BuildingKind::Tank);
    let wall_top = building.eaves + if has_parapet { PARAPET_HEIGHT } else { 0.0 };
    let is_gable_end = |wall: &Wall| {
        let normal = outward(wall.start, wall.end);
        !building.has_flat_roof && normal.dot(roofs[wall.wing].ridge).abs() > 0.7
    };
    let front = (0..walls.len()).max_by(|&first, &second| {
        let score = |index: usize| {
            let wall = &walls[index];
            let free_length = wall.start.distance(wall.end) - shared_length(wall);
            free_length * if is_gable_end(wall) { 0.6 } else { 1.0 }
        };
        score(first).total_cmp(&score(second))
    });

    for (side_number, wall) in walls.iter().enumerate() {
        let frame = WallFrame::new(wall.start, wall.end);
        let roof = &roofs[wall.wing].roof;
        let breaks: Vec<f64> = roof
            .breaks(wall.start, wall.end)
            .iter()
            .map(|share| share * frame.length)
            .collect();
        let top = |distance: f64| wall_top + roof.height_at(frame.point(distance));
        let highest_top = breaks
            .iter()
            .chain(&[0.0, frame.length])
            .map(|&distance| top(distance))
            .fold(f64::NEG_INFINITY, f64::max);
        let mut base = building.base;
        if shared_length(wall) > HIDDEN_SHARE * frame.length {
            let lowest_neighbour = wall
                .shared_parts
                .iter()
                .map(|part| buildings[part.building].eaves)
                .fold(f64::INFINITY, f64::min);
            base = base.max(lowest_neighbour - 0.2);
            if base >= highest_top {
                continue;
            }
            // Not above the lower end of a sloping top.
            base = base.min(top(0.0)).min(top(frame.length));
        }
        let openings = if building.detail == Detail::Distant {
            Vec::new()
        } else {
            let is_front = front == Some(side_number);
            plan_openings(building, wall, side_number, is_front, is_gable_end(wall))
        };
        let holes: &[_] = if building.detail == Detail::Detailed {
            openings.as_slice()
        } else {
            &[]
        };
        add_wall_surface(
            builder,
            colors.wall,
            &frame,
            [&|_| base, &top],
            &breaks,
            holes,
        );
        add_openings(builder, building, colors, &frame, &openings);
    }

    if building.has_flat_roof {
        add_flat_roof(builder, building, colors, wall_top);
        return;
    }
    for (wing_index, wing_roof) in roofs.iter().enumerate() {
        add_wing_roof(builder, building, colors, wing_index, wing_roof, walls);
    }
    if building.detail == Detail::Detailed && building.kind == BuildingKind::House {
        add_chimney(builder, building, colors, &roofs[0]);
    }
}

fn add_flat_roof(builder: &mut MeshBuilder, building: &Building, colors: &Colors, top: f64) {
    let world = |point: DVec2, height: f64| DVec3::new(point.x, height, -point.y);
    let has_parapet = building.detail == Detail::Detailed && top > building.eaves;
    let inset = building
        .footprint
        .inset(PARAPET_WIDTH)
        .filter(|_| has_parapet);
    let (surface, height) = match &inset {
        Some(inset) => (inset, building.eaves),
        None => (&building.footprint, top),
    };
    for triangle in surface.triangles() {
        let corners = triangle.map(|corner| world(corner, height));
        add_flat_face(builder, colors.roof, &corners, DVec3::Y);
    }
    let Some(inset) = &inset else {
        return;
    };
    for (outer_ring, inner_ring) in building.footprint.rings().zip(inset.rings()) {
        for ((start, end), (inner_start, inner_end)) in
            edges_of(outer_ring).zip(edges_of(inner_ring))
        {
            builder.add_quad(
                &TRIM,
                [start, end, inner_end, inner_start].map(|corner| world(corner, top)),
            );
            builder.add_quad(
                colors.wall,
                [
                    world(inner_end, building.eaves),
                    world(inner_start, building.eaves),
                    world(inner_start, top),
                    world(inner_end, top),
                ],
            );
        }
    }
}

fn add_wing_roof(
    builder: &mut MeshBuilder,
    building: &Building,
    colors: &Colors,
    wing_index: usize,
    wing_roof: &WingRoof,
    walls: &[Wall],
) {
    let WingRoof {
        roof,
        ridge,
        outline,
        extension,
    } = wing_roof;
    let eaves_overhang: f64 = match building.kind {
        _ if building.detail == Detail::Distant => 0.0,
        BuildingKind::Shed => 0.15,
        BuildingKind::Hall => 0.1,
        _ => 0.35,
    };
    // The last edge of an attached wing is inside the building.
    let outer_edge_count = outline.len() - usize::from(extension.is_some());
    let overhangs: Vec<f64> = edges_of(outline)
        .enumerate()
        .map(|(edge, (start, end))| {
            let is_shared = walls.iter().any(|wall| {
                wall.wing == wing_index && wall.start == start && is_mostly_shared(wall)
            });
            if is_shared || edge >= outer_edge_count {
                0.0
            } else if outward(start, end).dot(*ridge).abs() > 0.7 {
                eaves_overhang.min(GABLE_OVERHANG)
            } else {
                eaves_overhang
            }
        })
        .collect();
    let edge_ring = offset_ring(outline, &overhangs);
    let mut roof_ring = edge_ring.clone();
    if let Some(extension) = extension {
        let [after_last, before_first] = extension.corners;
        roof_ring.extend([
            outline[outer_edge_count],
            after_last,
            before_first,
            outline[0],
        ]);
    }
    let thickness = if building.detail == Detail::Detailed {
        ROOF_THICKNESS
    } else {
        0.0
    };
    let underside =
        |point: DVec2| DVec3::new(point.x, building.eaves + roof.height_at(point), -point.y);
    for (face, normal) in roof.faces(&roof_ring) {
        let corners: Vec<DVec3> = face
            .iter()
            .map(|&corner| underside(corner) + DVec3::Y * thickness)
            .collect();
        add_flat_face(builder, colors.roof, &corners, normal);
    }

    let add_edge = |builder: &mut MeshBuilder, material, start, end, thickness: f64| {
        let frame = WallFrame::new(start, end);
        let breaks: Vec<f64> = roof
            .breaks(start, end)
            .iter()
            .map(|share| share * frame.length)
            .collect();
        let bottom = |distance: f64| underside(frame.point(distance)).y;
        let bottom_of_end = |distance: f64| bottom(distance).min(building.eaves);
        let top = |distance: f64| bottom(distance) + thickness;
        let bottom: &dyn Fn(f64) -> f64 = if thickness > 0.0 {
            &bottom
        } else {
            &bottom_of_end
        };
        add_wall_surface(builder, material, &frame, [bottom, &top], &breaks, &[]);
    };
    if let Some(extension) = extension.as_ref().filter(|extension| extension.is_visible) {
        let [start, end] = extension.corners;
        add_edge(builder, colors.wall, start, end, 0.0);
    }
    if thickness == 0.0 {
        return;
    }
    let outer_edges = edges_of(&edge_ring).zip(edges_of(outline)).zip(&overhangs);
    for (((start, end), (wall_start, wall_end)), overhang) in outer_edges.take(outer_edge_count) {
        add_edge(builder, colors.roof, start, end, thickness);
        if *overhang == 0.0 {
            continue;
        }
        let mut shares = vec![0.0];
        shares.extend(roof.breaks(start, end));
        shares.push(1.0);
        for part in shares.windows(2) {
            let corners = [
                wall_start.lerp(wall_end, part[0]),
                wall_start.lerp(wall_end, part[1]),
                start.lerp(end, part[1]),
                start.lerp(end, part[0]),
            ];
            builder.add_quad(&TRIM, corners.map(underside));
        }
    }
}

/// Flat and convex. Corners are in the world, counter-clockwise seen from the visible side.
fn add_flat_face(
    builder: &mut MeshBuilder,
    material: &'static Material,
    corners: &[DVec3],
    normal: DVec3,
) {
    let origin = builder.origin;
    let vertices = corners
        .iter()
        .map(|&corner| vertex(corner - origin, normal, DVec3::ZERO, 0.0));
    let triangles = (2..corners.len() as u32).flat_map(|corner| [0, corner - 1, corner]);
    builder.add_triangles(material, vertices, triangles);
}

fn add_chimney(
    builder: &mut MeshBuilder,
    building: &Building,
    colors: &Colors,
    main_roof: &WingRoof,
) {
    const HALF_SIZE: DVec2 = DVec2::new(0.35, 0.25);
    const HEIGHT: f64 = 0.9;
    let WingRoof {
        roof,
        ridge,
        outline,
        ..
    } = main_roof;
    let side = ridge.perp();
    let (back, front) = extent(outline, *ridge);
    let (right, left) = extent(outline, side);
    let share = 0.2 + 0.6 * chance(building.seed, 15);
    let middle = *ridge * (back + (front - back) * share) + side * (right + (left - right) * 0.42);
    if chance(building.seed, 16) > 0.7 || !contains(outline, middle) {
        return;
    }
    let ring = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .map(|(along, across)| middle + *ridge * along * HALF_SIZE.x + side * across * HALF_SIZE.y);
    let foot = building.eaves + roof.height_at(middle);
    let world = |point: DVec2, height: f64| DVec3::new(point.x, foot + height, -point.y);
    for (start, end) in edges_of(&ring) {
        builder.add_quad(
            colors.wall,
            [
                world(start, -0.2),
                world(end, -0.2),
                world(end, HEIGHT),
                world(start, HEIGHT),
            ],
        );
    }
    builder.add_quad(colors.roof, ring.map(|corner| world(corner, HEIGHT)));
}

#[cfg(test)]
mod tests;
