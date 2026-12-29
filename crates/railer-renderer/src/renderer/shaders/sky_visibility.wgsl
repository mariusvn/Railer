// Share of the sky, and light sent back by the ground, seen from under a roof, a bridge, the ground or
// trees. Both are computed in advance, for the tiles around the camera. Must match
// renderer/sky_visibility.rs and railer-scenery/src/sky_visibility.rs.

struct SkyTile {
    coordinates: vec2<i32>,
    base: f32,
    // Zero for a tile where nothing hides the sky, or that is not known.
    content: u32,
}

// A box around the dark places of a tile, from the camera.
struct DarkArea {
    low: vec3<f32>,
    padding_0: f32,
    high: vec3<f32>,
    padding_1: f32,
}

struct SkyWindow {
    // Tile of the camera, then its position from the corner of this tile: east and south.
    camera_tile: vec2<i32>,
    camera_in_tile: vec2<f32>,
    tiles: array<SkyTile, 16>,
    // The nearest ones.
    dark_areas: array<DarkArea, 4>,
    dark_area_count: u32,
    padding_0: u32,
    padding_1: u32,
    padding_2: u32,
}

@group(1) @binding(6) var<uniform> sky_window: SkyWindow;
@group(1) @binding(7) var sky_cells: texture_2d_array<u32>;
@group(1) @binding(10) var canopy_cells: texture_2d_array<u32>;

const SKY_TILE_HAS_ROOFS: u32 = 1u;
const SKY_TILE_HAS_CANOPIES: u32 = 2u;

// Metres.
const SKY_CELL_SIZE: f32 = 2.5;
const SKY_CELLS_PER_SIDE: i32 = 400;
const SKY_TILES_PER_SIDE: i32 = 4;
// Metres from a surface to the place where the sky is looked for: sideways, more than one cell away
// from a wall, whose other side can be open, and upwards.
const SKY_SIDE_OFFSET: f32 = 3.0;
const SKY_HEIGHT_OFFSET: f32 = 1.0;
// Metres from the camera. All the tiles closer than the second one are known.
const SKY_FADE_START: f32 = 1200.0;
const SKY_FADE_END: f32 = 1500.0;
// However thick the leaves are, some light comes through their gaps and from leaf to leaf.
const LEAST_LIGHT_UNDER_LEAVES: f32 = 0.25;
const LEAST_RAIN_UNDER_LEAVES: f32 = 0.65;
// Along the part of a ray that crosses a dark area.
const DARK_AIR_STEPS: u32 = 8u;
// Metres. Nearer, no haze can be seen.
const LEAST_DARK_AIR_DISTANCE: f32 = 5.0;

// What a place receives, from 0 to 1.
struct Surroundings {
    // Share of the sky that is seen.
    sky: f32,
    // Light on the ground around, as a share of that of an open ground.
    ground: f32,
    // Share of the rain that falls there: none under a roof, even where the sky is seen from the side.
    rain: f32,
}

// A cell in the textures.
struct SkyPlace {
    // Zero where nothing is known, or nothing hides the sky.
    content: u32,
    layer: i32,
    cell: vec2<i32>,
    base: f32,
}

// `cell` is counted from the corner of the tile of the camera.
fn sky_place(cell: vec2<i32>) -> SkyPlace {
    let tile_offset = vec2<i32>(floor(vec2<f32>(cell) / f32(SKY_CELLS_PER_SIDE)));
    let coordinates = sky_window.camera_tile + tile_offset;
    let place = coordinates & vec2<i32>(SKY_TILES_PER_SIDE - 1);
    let layer = place.y * SKY_TILES_PER_SIDE + place.x;
    let tile = sky_window.tiles[layer];
    let is_known = all(tile.coordinates == coordinates);
    return SkyPlace(
        select(0u, tile.content, is_known),
        layer,
        cell - tile_offset * SKY_CELLS_PER_SIDE,
        tile.base,
    );
}

// Sky, ground and rain, like the next one.
fn shares_under_roofs(place: SkyPlace, height: f32) -> vec3<f32> {
    if (place.content & SKY_TILE_HAS_ROOFS) == 0u {
        return vec3<f32>(1.0);
    }
    let values = textureLoad(sky_cells, place.cell, place.layer, 0);
    // Floor and underside of what hides the sky.
    let heights = vec2<f32>(values.yz) * 0.01;
    let middle = heights.y + f32(values.w & 127u) * 0.2;
    let height_above_base = height - place.base;
    if height_above_base > middle {
        return vec3<f32>(1.0);
    }
    // Stored as their square roots.
    let roots = vec3<f32>(vec3<u32>(values.x & 255u, values.x >> 8u, values.w >> 8u)) / 255.0;
    let stored = roots * roots;
    let climb = (height_above_base - heights.x) / max(heights.y - heights.x, 0.01);
    let is_covered = (values.w & 128u) != 0u;
    return vec3<f32>(
        mix(stored.x, stored.y, saturate(climb)),
        stored.z,
        select(1.0, 0.0, is_covered),
    );
}

fn surroundings_in_cell(cell: vec2<i32>, height: f32) -> vec3<f32> {
    let place = sky_place(cell);
    var shares = shares_under_roofs(place, height);
    if (place.content & SKY_TILE_HAS_CANOPIES) != 0u {
        let values = textureLoad(canopy_cells, place.cell, place.layer, 0);
        let thickness = f32(values.x) * 0.001;
        // Top and bottom of the leaves.
        let heights = vec2<f32>(values.yz) * 0.01;
        let share_above =
            saturate((heights.x - (height - place.base)) / max(heights.x - heights.y, 0.01));
        let light = exp(-thickness * vec2<f32>(share_above, 1.0));
        shares *= vec3<f32>(
            mix(vec2<f32>(LEAST_LIGHT_UNDER_LEAVES), vec2<f32>(1.0), light),
            mix(LEAST_RAIN_UNDER_LEAVES, 1.0, light.x),
        );
    }
    return shares;
}

fn surroundings(camera_relative_position: vec3<f32>, normal: vec3<f32>) -> Surroundings {
    let distance = length(camera_relative_position.xz);
    if distance >= SKY_FADE_END {
        return Surroundings(1.0, 1.0, 1.0);
    }
    let place = camera_relative_position
        + normal * vec3<f32>(SKY_SIDE_OFFSET, SKY_HEIGHT_OFFSET, SKY_SIDE_OFFSET);
    let height = frame.camera_height_metres + place.y;
    // Between the middles of four cells.
    let cells = (sky_window.camera_in_tile + place.xz) / SKY_CELL_SIZE - 0.5;
    let first = floor(cells);
    let progress = cells - first;
    let cell = vec2<i32>(first);
    let north = mix(
        surroundings_in_cell(cell, height),
        surroundings_in_cell(cell + vec2<i32>(1, 0), height),
        progress.x,
    );
    let south = mix(
        surroundings_in_cell(cell + vec2<i32>(0, 1), height),
        surroundings_in_cell(cell + vec2<i32>(1, 1), height),
        progress.x,
    );
    let shares = mix(
        mix(north, south, progress.y),
        vec3<f32>(1.0),
        smoothstep(SKY_FADE_START, SKY_FADE_END, distance),
    );
    return Surroundings(shares.x, shares.y, shares.z);
}

fn rain_exposure(camera_relative_position: vec3<f32>, normal: vec3<f32>) -> f32 {
    return surroundings(camera_relative_position, normal).rain;
}

// Share of the light of the open air that a point of the air receives under the roofs.
fn light_at_point(point: vec3<f32>) -> f32 {
    let cell = vec2<i32>(floor((sky_window.camera_in_tile + point.xz) / SKY_CELL_SIZE));
    return shares_under_roofs(sky_place(cell), frame.camera_height_metres + point.y).x;
}

// The same for the fog, which has no surface. Only reads the cells near a dark place.
fn light_in_air(point: vec3<f32>) -> f32 {
    for (var index = 0u; index < sky_window.dark_area_count; index++) {
        let area = sky_window.dark_areas[index];
        if all(point > area.low) && all(point < area.high) {
            return light_at_point(point);
        }
    }
    return 1.0;
}

// Share of the way from the camera to a surface that is in the dark, where the air sends no light back.
// Nothing is read for the rays that cross no dark place.
fn dark_air(camera_relative_position: vec3<f32>, pixel: vec2<f32>) -> f32 {
    if sky_window.dark_area_count == 0u
        || length(camera_relative_position) < LEAST_DARK_AIR_DISTANCE {
        return 0.0;
    }
    let noise = interleaved_gradient_noise(pixel);
    let ray = select(
        camera_relative_position,
        vec3<f32>(0.0001),
        abs(camera_relative_position) < vec3<f32>(0.0001),
    );
    var dark_share = 0.0;
    for (var index = 0u; index < sky_window.dark_area_count; index++) {
        let area = sky_window.dark_areas[index];
        let to_low = area.low / ray;
        let to_high = area.high / ray;
        let entrances = min(to_low, to_high);
        let exits = max(to_low, to_high);
        let start = max(max(entrances.x, entrances.y), max(entrances.z, 0.0));
        let end = min(min(exits.x, exits.y), min(exits.z, 1.0));
        if start >= end {
            continue;
        }
        let step_share = (end - start) / f32(DARK_AIR_STEPS);
        for (var step_index = 0u; step_index < DARK_AIR_STEPS; step_index++) {
            let point = ray * (start + (f32(step_index) + noise) * step_share);
            dark_share += (1.0 - light_at_point(point)) * step_share;
        }
    }
    return dark_share;
}
