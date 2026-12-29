//! Walls, and the doors and windows in them.

use glam::{DVec2, DVec3};

use super::footprint::{edges_of, outward};
use super::palette::{GLASS, LIT_GLASS, TRIM};
use super::{Building, BuildingKind, Colors, Detail, Wall, chance};
use crate::track_mesh::{Material, MeshBuilder, vertex};

/// Two positions closer than this along a wall are the same.
const SAME_POSITION: f64 = 0.001;

const USUAL_STOREY_HEIGHT: f64 = 2.9;
const DOOR_HEIGHT: f64 = 2.2;
const WINDOW_HALF_WIDTH: f64 = 0.5;
const DOOR_HALF_WIDTH: f64 = 0.45;
/// Of garage doors and shop windows.
const WIDE_HALF_WIDTH: f64 = 1.2;
/// Of the windows, in the evening.
const LIT_WINDOW_SHARE: f64 = 0.35;
/// Between an opening and the eaves.
const LINTEL_HEIGHT: f64 = 0.2;
const SHORTEST_WALL_WITH_OPENINGS: f64 = 1.8;
/// Along the front of a hall.
const HALL_DOOR_SPACING: f64 = 14.0;
/// In front of the wall, to be drawn above it from far away.
const FLAT_OPENING_OFFSET: f64 = 0.04;

/// A wall seen from outside: distances along it go to the right.
pub struct WallFrame {
    pub start: DVec2,
    pub along: DVec2,
    pub outward: DVec2,
    pub length: f64,
}

impl WallFrame {
    pub fn new(start: DVec2, end: DVec2) -> Self {
        Self {
            start,
            along: (end - start).normalize_or(DVec2::X),
            outward: outward(start, end),
            length: start.distance(end),
        }
    }

    pub fn point(&self, distance: f64) -> DVec2 {
        self.start + self.along * distance
    }

    /// In world axes.
    fn place(&self, distance: f64, height: f64, offset: f64) -> DVec3 {
        let point = self.point(distance) + self.outward * offset;
        DVec3::new(point.x, height, -point.y)
    }
}

/// Distances are along the wall, heights are in the world.
#[derive(Clone, Copy)]
pub struct Opening {
    left: f64,
    right: f64,
    bottom: f64,
    top: f64,
    kind: OpeningKind,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum OpeningKind {
    Window,
    ClosedShutters,
    Door,
    WideDoor,
    ShopWindow,
}

impl OpeningKind {
    fn is_glazed(self) -> bool {
        matches!(self, Self::Window | Self::ShopWindow)
    }

    /// From the wall to the glass or the door.
    fn depth(self) -> f64 {
        match self {
            Self::Window | Self::ShopWindow => 0.2,
            Self::ClosedShutters => 0.06,
            Self::Door | Self::WideDoor => 0.14,
        }
    }
}

/// `breaks` are the distances where the top changes of slope. Vertices are shared, so that no gap
/// shows between two parts of the wall.
pub fn add_wall_surface(
    builder: &mut MeshBuilder,
    material: &'static Material,
    frame: &WallFrame,
    [bottom, top]: [&dyn Fn(f64) -> f64; 2],
    breaks: &[f64],
    openings: &[Opening],
) {
    let mut columns = vec![0.0, frame.length];
    columns.extend(breaks);
    columns.extend(
        openings
            .iter()
            .flat_map(|opening| [opening.left, opening.right]),
    );
    sort_distinct(&mut columns);
    let mut rows: Vec<f64> = openings
        .iter()
        .flat_map(|opening| [opening.bottom, opening.top])
        .collect();
    sort_distinct(&mut rows);

    // Row 0 is the bottom of the wall, the last one its top.
    let height_at = |row: usize, distance: f64| match row.checked_sub(1) {
        None => bottom(distance),
        Some(index) => rows.get(index).copied().unwrap_or_else(|| top(distance)),
    };
    let normal = DVec3::new(frame.outward.x, 0.0, -frame.outward.y);
    let origin = builder.origin;
    let vertices = (0..rows.len() + 2).flat_map(|row| {
        columns.iter().map(move |&distance| {
            let position = frame.place(distance, height_at(row, distance), 0.0);
            vertex(position - origin, normal, DVec3::ZERO, 0.0)
        })
    });
    let mut indices = Vec::new();
    for row in 0..=rows.len() {
        for (column, sides) in columns.windows(2).enumerate() {
            let distance = f64::midpoint(sides[0], sides[1]);
            let height = f64::midpoint(height_at(row, distance), height_at(row + 1, distance));
            let is_open = openings.iter().any(|opening| {
                (opening.left..opening.right).contains(&distance)
                    && (opening.bottom..opening.top).contains(&height)
            });
            if !is_open {
                let below = (row * columns.len() + column) as u32;
                let above = below + columns.len() as u32;
                indices.extend([below, below + 1, above + 1, below, above + 1, above]);
            }
        }
    }
    builder.add_triangles(material, vertices, indices);
}

fn sort_distinct(positions: &mut Vec<f64>) {
    positions.sort_by(f64::total_cmp);
    positions.dedup_by(|next, kept| *next - *kept < SAME_POSITION);
}

/// `side_number` counts the walls of the building.
pub(super) fn plan_openings(
    building: &Building,
    wall: &Wall,
    side_number: usize,
    is_front: bool,
    is_gable_end: bool,
) -> Vec<Opening> {
    let length = wall.start.distance(wall.end);
    if length < SHORTEST_WALL_WITH_OPENINGS {
        return Vec::new();
    }
    let side = Side {
        length,
        is_front,
        is_gable_end,
        seed: building.seed.wrapping_add(1 + side_number as u64),
    };
    let mut openings = match building.kind {
        BuildingKind::House | BuildingKind::ApartmentBlock => plan_storeys(building, &side),
        BuildingKind::Shed => plan_shed(building, &side),
        BuildingKind::Hall => plan_hall(building, &side),
        BuildingKind::Tank => Vec::new(),
    };
    openings.retain(|opening| {
        opening.top <= building.eaves - LINTEL_HEIGHT + SAME_POSITION
            && wall
                .shared_parts
                .iter()
                .all(|shared| shared.end < opening.left - 0.1 || shared.start > opening.right + 0.1)
    });
    openings
}

struct Side {
    length: f64,
    is_front: bool,
    is_gable_end: bool,
    seed: u64,
}

fn opening(kind: OpeningKind, middle: f64, half_width: f64, [bottom, top]: [f64; 2]) -> Opening {
    Opening {
        left: middle - half_width,
        right: middle + half_width,
        bottom,
        top,
        kind,
    }
}

fn plan_storeys(building: &Building, side: &Side) -> Vec<Opening> {
    // The gables of the region are mostly blind.
    if side.is_gable_end && !side.is_front && chance(side.seed, 1) < 0.6 {
        return Vec::new();
    }
    let height = building.eaves - building.floor;
    let storey_count = (height / USUAL_STOREY_HEIGHT).round().max(1.0);
    let storey_height = height / storey_count;
    let window_top = (storey_height - LINTEL_HEIGHT).min(DOOR_HEIGHT);
    let bay_width = 2.7 + 0.8 * chance(building.seed, 2);
    let most_bays = if side.is_gable_end {
        2.0
    } else {
        f64::INFINITY
    };
    let bay_count = (side.length / bay_width).floor().clamp(1.0, most_bays);
    let bay_width = side.length / bay_count;
    let upper_sill = if chance(building.seed, 3) < 0.3 {
        0.1
    } else {
        0.8
    };
    let door_bay = (chance(building.seed, 4) * bay_count) as usize;
    let has_garage = chance(building.seed, 5) < 0.6;

    let mut openings = Vec::new();
    for storey in 0..storey_count as usize {
        let storey_floor = building.floor + storey as f64 * storey_height;
        for bay in 0..bay_count as usize {
            let middle = (bay as f64 + 0.5) * bay_width;
            let is_beside_door = bay == (door_bay + 1) % bay_count as usize;
            let has_room = bay_width > 2.0 * WIDE_HALF_WIDTH + 0.4;
            let (kind, half_width, sill) = if storey > 0 || !side.is_front {
                let window_seed = side.seed.wrapping_add(((storey << 16) + (bay << 8)) as u64);
                let kind = if chance(window_seed, 6) < 0.25 {
                    OpeningKind::ClosedShutters
                } else {
                    OpeningKind::Window
                };
                let sill = if storey > 0 { upper_sill } else { 0.9 };
                (kind, WINDOW_HALF_WIDTH, sill)
            } else if bay == door_bay {
                (OpeningKind::Door, DOOR_HALF_WIDTH, 0.0)
            } else if building.is_shop && has_room {
                (OpeningKind::ShopWindow, WIDE_HALF_WIDTH, 0.3)
            } else if building.has_shared_walls && is_beside_door && has_garage && has_room {
                (OpeningKind::WideDoor, WIDE_HALF_WIDTH, 0.0)
            } else {
                (OpeningKind::Window, WINDOW_HALF_WIDTH, 0.9)
            };
            openings.push(opening(
                kind,
                middle,
                half_width,
                [storey_floor + sill, storey_floor + window_top],
            ));
        }
    }
    openings
}

fn plan_shed(building: &Building, side: &Side) -> Vec<Opening> {
    if !side.is_front {
        return Vec::new();
    }
    let top = building.floor + (building.eaves - building.floor - LINTEL_HEIGHT).min(DOOR_HEIGHT);
    let is_garage = side.length > 2.0 * WIDE_HALF_WIDTH + 0.6 && chance(side.seed, 1) < 0.5;
    let (kind, half_width) = if is_garage {
        (OpeningKind::WideDoor, WIDE_HALF_WIDTH)
    } else {
        (OpeningKind::Door, DOOR_HALF_WIDTH)
    };
    vec![opening(
        kind,
        side.length * 0.5,
        half_width,
        [building.floor, top],
    )]
}

fn plan_hall(building: &Building, side: &Side) -> Vec<Opening> {
    let height = building.eaves - building.floor;
    let (kind, spacing, half_width, heights) = if side.is_front {
        let door_height = (height - 0.5).min(4.2);
        (
            OpeningKind::WideDoor,
            HALL_DOOR_SPACING,
            1.8,
            [0.0, door_height],
        )
    } else if height > 4.0 && chance(side.seed, 1) < 0.5 {
        (
            OpeningKind::Window,
            5.0,
            WIDE_HALF_WIDTH,
            [height - 1.6, height - 0.6],
        )
    } else {
        return Vec::new();
    };
    let count = (side.length / spacing).floor().max(1.0);
    let half_width = half_width.min(side.length * 0.35);
    (0..count as usize)
        .map(|index| {
            let middle = (index as f64 + 0.5) * side.length / count;
            opening(
                kind,
                middle,
                half_width,
                heights.map(|height| building.floor + height),
            )
        })
        .collect()
}

/// Draws what is behind the openings of the wall, and around them.
pub(super) fn add_openings(
    builder: &mut MeshBuilder,
    building: &Building,
    colors: &Colors,
    frame: &WallFrame,
    openings: &[Opening],
) {
    let has_leaf_shutters = building.kind == BuildingKind::House && chance(building.seed, 7) < 0.6;
    for opening in openings {
        let glass = window_glass(building, frame, opening);
        let front_material = if opening.kind.is_glazed() {
            glass
        } else {
            colors.joinery
        };
        if building.detail != Detail::Detailed {
            add_panel(
                builder,
                front_material,
                frame,
                *opening,
                FLAT_OPENING_OFFSET,
            );
            continue;
        }
        let depth = opening.kind.depth();
        add_reveals(builder, colors.wall, frame, *opening, depth);
        if opening.kind.is_glazed() {
            add_panel(builder, &TRIM, frame, *opening, -depth);
            for pane in panes(*opening) {
                add_panel(builder, glass, frame, pane, 0.02 - depth);
            }
        } else {
            add_panel(builder, front_material, frame, *opening, -depth);
        }
        if building.kind == BuildingKind::Hall || opening.kind != OpeningKind::Window {
            continue;
        }
        if has_leaf_shutters {
            for leaf in shutter_leaves(*opening) {
                if leaf.left > 0.05 && leaf.right < frame.length - 0.05 {
                    add_panel(builder, colors.joinery, frame, leaf, 0.04);
                }
            }
        } else {
            for strip in surround(*opening) {
                add_panel(builder, &TRIM, frame, strip, 0.02);
            }
        }
    }
}

/// Always the same for a window: whether someone is behind it at night, and with which lamp.
fn window_glass(building: &Building, frame: &WallFrame, opening: &Opening) -> &'static Material {
    // Two windows of a building are more than ten centimetres apart in one of these.
    let place = frame.point(opening.left);
    let seed = [place.x, place.y, opening.bottom]
        .iter()
        .fold(building.seed, |seed, position| {
            seed.wrapping_mul(31)
                .wrapping_add((position * 10.0).round() as i64 as u64)
        });
    let share = if building.kind == BuildingKind::Hall {
        LIT_WINDOW_SHARE * 0.3
    } else {
        LIT_WINDOW_SHARE
    };
    if chance(seed, 8) >= share {
        return &GLASS;
    }
    &LIT_GLASS[usize::from(chance(seed, 9) < 0.5)]
}

/// The two halves of a window, inside its frame.
fn panes(opening: Opening) -> [Opening; 2] {
    const FRAME_WIDTH: f64 = 0.06;
    let middle = f64::midpoint(opening.left, opening.right);
    [(opening.left, middle), (middle, opening.right)].map(|(left, right)| Opening {
        left: left + FRAME_WIDTH,
        right: right - FRAME_WIDTH,
        bottom: opening.bottom + FRAME_WIDTH,
        top: opening.top - FRAME_WIDTH,
        ..opening
    })
}

/// Open, flat against the wall on both sides of the window.
fn shutter_leaves(opening: Opening) -> [Opening; 2] {
    let leaf_width = (opening.right - opening.left) * 0.5;
    [
        (opening.left - leaf_width, opening.left),
        (opening.right, opening.right + leaf_width),
    ]
    .map(|(left, right)| Opening {
        left,
        right,
        ..opening
    })
}

fn surround(opening: Opening) -> [Opening; 4] {
    const WIDTH: f64 = 0.13;
    let Opening {
        left,
        right,
        bottom,
        top,
        ..
    } = opening;
    [
        (left - WIDTH, left, bottom, top),
        (right, right + WIDTH, bottom, top),
        (left - WIDTH, right + WIDTH, top, top + WIDTH),
        (left - WIDTH, right + WIDTH, bottom - WIDTH, bottom),
    ]
    .map(|(left, right, bottom, top)| Opening {
        left,
        right,
        bottom,
        top,
        ..opening
    })
}

/// Parallel to the wall, `offset` in front of it.
fn add_panel(
    builder: &mut MeshBuilder,
    material: &'static Material,
    frame: &WallFrame,
    panel: Opening,
    offset: f64,
) {
    builder.add_quad(
        material,
        [
            frame.place(panel.left, panel.bottom, offset),
            frame.place(panel.right, panel.bottom, offset),
            frame.place(panel.right, panel.top, offset),
            frame.place(panel.left, panel.top, offset),
        ],
    );
}

/// The four sides of the hole, through the thickness of the wall.
fn add_reveals(
    builder: &mut MeshBuilder,
    material: &'static Material,
    frame: &WallFrame,
    opening: Opening,
    depth: f64,
) {
    let corners = [
        (opening.left, opening.bottom),
        (opening.right, opening.bottom),
        (opening.right, opening.top),
        (opening.left, opening.top),
    ];
    for (start, end) in edges_of(&corners) {
        builder.add_quad(
            material,
            [
                frame.place(start.0, start.1, 0.0),
                frame.place(end.0, end.1, 0.0),
                frame.place(end.0, end.1, -depth),
                frame.place(start.0, start.1, -depth),
            ],
        );
    }
}
