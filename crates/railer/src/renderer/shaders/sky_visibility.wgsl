// Share of the sky seen from under a roof, a bridge or the ground. It is computed in advance, for the
// tiles around the camera. Must match renderer/sky_visibility.rs and streaming/sky_visibility.rs.

struct SkyTile {
    coordinates: vec2<i32>,
    base: f32,
    is_filled: u32,
}

struct SkyWindow {
    // Tile of the camera, then its position from the corner of this tile: east and south.
    camera_tile: vec2<i32>,
    camera_in_tile: vec2<f32>,
    tiles: array<SkyTile, 16>,
}

@group(1) @binding(6) var<uniform> sky_window: SkyWindow;
@group(1) @binding(7) var sky_cells: texture_2d_array<u32>;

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

// `cell` is counted from the corner of the tile of the camera.
fn sky_visibility_in_cell(cell: vec2<i32>, height: f32) -> f32 {
    let tile_offset = vec2<i32>(floor(vec2<f32>(cell) / f32(SKY_CELLS_PER_SIDE)));
    let coordinates = sky_window.camera_tile + tile_offset;
    let place = coordinates & vec2<i32>(SKY_TILES_PER_SIDE - 1);
    let layer = place.y * SKY_TILES_PER_SIDE + place.x;
    let tile = sky_window.tiles[layer];
    if tile.is_filled == 0u || any(tile.coordinates != coordinates) {
        return 1.0;
    }
    let values = textureLoad(sky_cells, cell - tile_offset * SKY_CELLS_PER_SIDE, layer, 0);
    let height_above_base = height - tile.base;
    // Floor, underside and top of what hides the sky.
    let heights = vec3<f32>(values.yzw) * 0.01;
    if height_above_base > (heights.y + heights.z) * 0.5 {
        return 1.0;
    }
    let near_floor = f32(values.x & 255u) / 255.0;
    let near_underside = f32(values.x >> 8u) / 255.0;
    let climb = (height_above_base - heights.x) / max(heights.y - heights.x, 0.01);
    return mix(near_floor, near_underside, saturate(climb));
}

// Between the middles of four cells.
struct SkySample {
    // North-west, north-east, south-west and south-east.
    visibilities: vec4<f32>,
    progress: vec2<f32>,
}

fn sample_sky(camera_relative_position: vec3<f32>, normal: vec3<f32>) -> SkySample {
    let place = camera_relative_position
        + normal * vec3<f32>(SKY_SIDE_OFFSET, SKY_HEIGHT_OFFSET, SKY_SIDE_OFFSET);
    let height = frame.camera_height_metres + place.y;
    // From the middle of the cells.
    let cells = (sky_window.camera_in_tile + place.xz) / SKY_CELL_SIZE - 0.5;
    let first = floor(cells);
    let progress = cells - first;
    let cell = vec2<i32>(first);
    return SkySample(
        vec4<f32>(
            sky_visibility_in_cell(cell, height),
            sky_visibility_in_cell(cell + vec2<i32>(1, 0), height),
            sky_visibility_in_cell(cell + vec2<i32>(0, 1), height),
            sky_visibility_in_cell(cell + vec2<i32>(1, 1), height),
        ),
        progress,
    );
}

fn blend_cells(values: vec4<f32>, progress: vec2<f32>) -> f32 {
    let north = mix(values.x, values.y, progress.x);
    let south = mix(values.z, values.w, progress.x);
    return mix(north, south, progress.y);
}

fn sky_visibility(camera_relative_position: vec3<f32>, normal: vec3<f32>) -> f32 {
    let distance = length(camera_relative_position.xz);
    if distance >= SKY_FADE_END {
        return 1.0;
    }
    let sky = sample_sky(camera_relative_position, normal);
    let fade = smoothstep(SKY_FADE_START, SKY_FADE_END, distance);
    return mix(blend_cells(sky.visibilities, sky.progress), 1.0, fade);
}

// Share of the rain that falls there: none under a roof, even where the sky is seen from the side.
fn rain_exposure(camera_relative_position: vec3<f32>, normal: vec3<f32>) -> f32 {
    if length(camera_relative_position.xz) >= SKY_FADE_END {
        return 1.0;
    }
    // Only a cell without anything above sees the whole sky.
    let sky = sample_sky(camera_relative_position, normal);
    return blend_cells(step(vec4<f32>(0.999), sky.visibilities), sky.progress);
}
