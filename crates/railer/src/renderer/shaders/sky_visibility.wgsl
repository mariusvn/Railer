// Share of the sky, and light sent back by the ground, seen from under a roof, a bridge, the ground or
// trees. Both are computed in advance, for the tiles around the camera. Must match
// renderer/sky_visibility.rs and streaming/sky_visibility.rs.

struct SkyTile {
    coordinates: vec2<i32>,
    base: f32,
    // Zero for a tile where nothing hides the sky, or that is not known.
    content: u32,
}

struct SkyWindow {
    // Tile of the camera, then its position from the corner of this tile: east and south.
    camera_tile: vec2<i32>,
    camera_in_tile: vec2<f32>,
    tiles: array<SkyTile, 16>,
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

// What a place receives, from 0 to 1.
struct Surroundings {
    // Share of the sky that is seen.
    sky: f32,
    // Light on the ground around, as a share of that of an open ground.
    ground: f32,
    // Share of the rain that falls there: none under a roof, even where the sky is seen from the side.
    rain: f32,
}

// Sky, ground and rain. `cell` is counted from the corner of the tile of the camera.
fn surroundings_in_cell(cell: vec2<i32>, height: f32) -> vec3<f32> {
    let tile_offset = vec2<i32>(floor(vec2<f32>(cell) / f32(SKY_CELLS_PER_SIDE)));
    let coordinates = sky_window.camera_tile + tile_offset;
    let place = coordinates & vec2<i32>(SKY_TILES_PER_SIDE - 1);
    let layer = place.y * SKY_TILES_PER_SIDE + place.x;
    let tile = sky_window.tiles[layer];
    var shares = vec3<f32>(1.0);
    if tile.content == 0u || any(tile.coordinates != coordinates) {
        return shares;
    }
    let cell_in_tile = cell - tile_offset * SKY_CELLS_PER_SIDE;
    let height_above_base = height - tile.base;
    if (tile.content & SKY_TILE_HAS_ROOFS) != 0u {
        let values = textureLoad(sky_cells, cell_in_tile, layer, 0);
        // Floor and underside of what hides the sky.
        let heights = vec2<f32>(values.yz) * 0.01;
        let middle = heights.y + f32(values.w & 127u) * 0.2;
        if height_above_base <= middle {
            // Stored as their square roots.
            let roots =
                vec3<f32>(vec3<u32>(values.x & 255u, values.x >> 8u, values.w >> 8u)) / 255.0;
            let stored = roots * roots;
            let climb = (height_above_base - heights.x) / max(heights.y - heights.x, 0.01);
            let is_covered = (values.w & 128u) != 0u;
            shares = vec3<f32>(
                mix(stored.x, stored.y, saturate(climb)),
                stored.z,
                select(1.0, 0.0, is_covered),
            );
        }
    }
    if (tile.content & SKY_TILE_HAS_CANOPIES) != 0u {
        let values = textureLoad(canopy_cells, cell_in_tile, layer, 0);
        let thickness = f32(values.x) * 0.001;
        // Top and bottom of the leaves.
        let heights = vec2<f32>(values.yz) * 0.01;
        let share_above =
            saturate((heights.x - height_above_base) / max(heights.x - heights.y, 0.01));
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
