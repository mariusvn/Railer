// The terrain, for the geometry pass and for the shadow maps. Must match terrain_drawer.rs.
//
// Tiles are drawn in square blocks. Each block has a level of detail, whose samples are twice as far
// apart as those of the previous one, and slowly takes the shape of the next level before being
// replaced by it: continuous levels of detail, after Strugar, 2010.
//
// To be used after common.wgsl, geometry_buffer.wgsl and ground.wgsl.

const TILE_SIZE: f32 = 1000.0;
// Metres between two samples of the finest level: 1000 / 1024.
const SAMPLE_SPACING: f32 = 0.9765625;
const COARSEST_LEVEL: u32 = 6u;
const BLOCK_VERTICES: u32 = 17u;
// Metres from the camera to which the finest level is drawn. Each level doubles it.
const FINEST_RANGE: f32 = 128.0;
// Shares of the range of a level between which it takes the shape of the next one.
const MORPH_START: f32 = 0.7;
const MORPH_END: f32 = 0.98;
const MOST_OPENINGS: u32 = 8u;

const GRASS_COLOR = vec3<f32>(0.125, 0.135, 0.065);
const SOIL_COLOR = vec3<f32>(0.235, 0.195, 0.14);
const SHALLOW_WATER_COLOR = vec3<f32>(0.045, 0.07, 0.06);
const DEEP_WATER_COLOR = vec3<f32>(0.008, 0.022, 0.028);
const WATER_ROUGHNESS: f32 = 0.08;
// Metres from the camera between which the aerial image replaces the materials.
const IMAGE_START: f32 = 120.0;
const IMAGE_END: f32 = 500.0;

// All lengths are in metres. Heights are above the base of the tile.
struct TunnelOpening {
    // From the corner of the tile.
    position: vec2<f32>,
    direction: vec2<f32>,
    half_width: f32,
    bottom: f32,
    top: f32,
    padding: f32,
}

struct TerrainTile {
    openings: array<TunnelOpening, MOST_OPENINGS>,
    opening_count: u32,
    padding_0: u32,
    padding_1: u32,
    padding_2: u32,
}

// Shares its place with `frame`, which the shadow maps do not use.
@group(0) @binding(0) var<uniform> terrain_shadow_projection: mat4x4<f32>;
@group(1) @binding(0) var<storage, read> terrain_heights: array<f32>;
@group(1) @binding(1) var<uniform> terrain_tile: TerrainTile;
@group(1) @binding(2) var slope_texture: texture_2d<f32>;
@group(1) @binding(3) var water_texture: texture_2d<f32>;
@group(1) @binding(4) var aerial_texture: texture_2d<f32>;
@group(1) @binding(5) var terrain_sampler: sampler;

struct TerrainBlock {
    // Base of the corner of the tile, from the corner of the tile of the camera and the whole metre
    // below the camera. Exact, like the positions of the samples: that is why two tiles place the
    // samples they share at exactly the same point.
    @location(0) tile_origin: vec3<f32>,
    // Camera, from the same point, then the least distance used to choose the level of detail.
    @location(1) camera: vec4<f32>,
    // Column and row of the first sample of the block, at its level.
    @location(2) first_sample: vec2<u32>,
    // Level, index of the first height of this level and of the next one, samples per row.
    @location(3) level: vec4<u32>,
    @location(4) is_grid_shown: u32,
}

struct PlacedVertex {
    camera_relative_position: vec3<f32>,
    // From the corner of the tile and its base.
    tile_position: vec3<f32>,
}

fn place_terrain_vertex(block: TerrainBlock, vertex_index: u32) -> PlacedVertex {
    let level = block.level.x;
    let row_length = block.level.w;
    let spacing = SAMPLE_SPACING * f32(1u << level);
    let grid_point = block.first_sample
        + vec2<u32>(vertex_index % BLOCK_VERTICES, vertex_index / BLOCK_VERTICES);

    var tile_position = vec2<f32>(grid_point) * spacing;
    var height = block.tile_origin.y
        + terrain_heights[block.level.y + grid_point.y * row_length + grid_point.x];
    if level < COARSEST_LEVEL {
        let horizontal_position = (block.tile_origin.xz + tile_position) - block.camera.xz;
        let view_distance = max(length(horizontal_position), block.camera.w);
        let level_range = FINEST_RANGE * f32(1u << level);
        let morph = saturate((view_distance / level_range - MORPH_START) / (MORPH_END - MORPH_START));

        // A sample missing from the next level is halfway between two that it has.
        let next_row_length = row_length / 2u + 1u;
        let oddness = grid_point & vec2<u32>(1u);
        let before = (grid_point - oddness) / 2u;
        let after = (grid_point + oddness) / 2u;
        let height_before = block.tile_origin.y
            + terrain_heights[block.level.z + before.y * next_row_length + before.x];
        let height_after = block.tile_origin.y
            + terrain_heights[block.level.z + after.y * next_row_length + after.x];
        height = mix(height, (height_before + height_after) * 0.5, morph);
        if morph >= 1.0 {
            // Joins a sample of the next level, so that no vertex is left alone on the edge of a
            // coarser block, where rounding would open a crack.
            tile_position = vec2<f32>(before) * (spacing * 2.0);
            height = height_before;
        }
    }

    let horizontal_position = (block.tile_origin.xz + tile_position) - block.camera.xz;
    var placed: PlacedVertex;
    placed.camera_relative_position =
        vec3<f32>(horizontal_position.x, height - block.camera.y, horizontal_position.y);
    placed.tile_position =
        vec3<f32>(tile_position.x, height - block.tile_origin.y, tile_position.y);
    return placed;
}

@vertex
fn vertex_terrain_shadow(
    @builtin(vertex_index) vertex_index: u32,
    block: TerrainBlock,
) -> @builtin(position) vec4<f32> {
    let placed = place_terrain_vertex(block, vertex_index);
    let clip_position =
        terrain_shadow_projection * vec4<f32>(placed.camera_relative_position, 1.0);
    // Same as in shadows_depth.wgsl.
    return vec4<f32>(clip_position.xy, min(clip_position.z, 1.0), 1.0);
}

struct TerrainFragment {
    @builtin(position) position: vec4<f32>,
    @location(0) camera_relative_position: vec3<f32>,
    @location(1) tile_position: vec3<f32>,
    @location(2) previous_position: vec3<f32>,
    // Metres between the samples of the block.
    @location(3) @interpolate(flat) spacing: f32,
    @location(4) @interpolate(flat) is_grid_shown: u32,
}

@vertex
fn vertex_terrain(
    @builtin(vertex_index) vertex_index: u32,
    block: TerrainBlock,
) -> TerrainFragment {
    let placed = place_terrain_vertex(block, vertex_index);
    let position = vec4<f32>(placed.camera_relative_position, 1.0);

    var fragment: TerrainFragment;
    fragment.position = frame.jittered_view_projection * position;
    fragment.camera_relative_position = placed.camera_relative_position;
    fragment.tile_position = placed.tile_position;
    fragment.previous_position = (frame.previous_view_projection * position).xyw;
    fragment.spacing = SAMPLE_SPACING * f32(1u << block.level.x);
    fragment.is_grid_shown = block.is_grid_shown;
    return fragment;
}

fn random_value(cell: vec2<u32>) -> f32 {
    var bits = (cell.x * 1597334677u) ^ (cell.y * 3812015801u);
    bits = (bits ^ (bits >> 15u)) * 2246822519u;
    bits = bits ^ (bits >> 13u);
    return f32(bits >> 8u) / 16777215.0;
}

// Smooth noise from 0 to 1. `cell_size` divides the tile, so that the pattern goes on in the next one.
fn repeated_noise(tile_position: vec2<f32>, cell_size: f32) -> f32 {
    let cell_count = u32(round(TILE_SIZE / cell_size));
    let position = max(tile_position, vec2<f32>(0.0)) / cell_size;
    let cell = vec2<u32>(position);
    let progress = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), fract(position));
    let north = mix(
        random_value(cell % cell_count),
        random_value((cell + vec2<u32>(1u, 0u)) % cell_count),
        progress.x,
    );
    let south = mix(
        random_value((cell + vec2<u32>(0u, 1u)) % cell_count),
        random_value((cell + vec2<u32>(1u, 1u)) % cell_count),
        progress.x,
    );
    return mix(north, south, progress.y);
}

// In the shape of a box around the start of the tunnel. The terrain climbs from the platform to the
// natural ground within a few samples, so a coarser level needs a longer opening.
fn is_in_tunnel_opening(tile_position: vec3<f32>, spacing: f32) -> bool {
    for (var index = 0u; index < terrain_tile.opening_count; index++) {
        let opening = terrain_tile.openings[index];
        let offset = tile_position.xz - opening.position;
        let along = dot(offset, opening.direction);
        let across = opening.direction.x * offset.y - opening.direction.y * offset.x;
        if abs(along) < 1.5 + 2.0 * spacing
            && abs(across) < opening.half_width
            && tile_position.y > opening.bottom
            && tile_position.y < opening.top
        {
            return true;
        }
    }
    return false;
}

@fragment
fn fragment_terrain(fragment: TerrainFragment) -> GeometryOutput {
    let horizontal_position = fragment.tile_position.xz;
    let texture_position = horizontal_position / TILE_SIZE;
    let slope = textureSample(slope_texture, terrain_sampler, texture_position).xy;
    let water = textureSample(water_texture, terrain_sampler, texture_position).r;
    let aerial_color = textureSample(aerial_texture, terrain_sampler, texture_position);
    let pixel_size = max(fwidth(horizontal_position), vec2<f32>(0.0001));
    if is_in_tunnel_opening(fragment.tile_position, fragment.spacing) {
        discard;
    }

    // Each noise disappears before its cells get smaller than a pixel.
    let largest_pixel_size = max(pixel_size.x, pixel_size.y);
    let patches = repeated_noise(horizontal_position, 20.0) - 0.5;
    let details = (repeated_noise(horizontal_position, 0.5) - 0.5)
        * (1.0 - smoothstep(0.1, 0.3, largest_pixel_size));
    let steepness = length(slope) + patches * 0.3 + details * 0.2;
    let material_color = mix(GRASS_COLOR, SOIL_COLOR, smoothstep(0.3, 0.6, steepness))
        * (1.0 + patches * 0.25 + details * 0.35);
    let view_distance = length(fragment.camera_relative_position);
    let image_share = smoothstep(IMAGE_START, IMAGE_END, view_distance) * aerial_color.a;
    let dry_color = mix(material_color, aerial_color.rgb, image_share);

    // See `TileTextures::water`.
    let wetness = smoothstep(0.2, 0.3, water);
    let water_color = mix(SHALLOW_WATER_COLOR, DEEP_WATER_COLOR, saturate(water * 2.0 - 1.0));
    let normal = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));

    let lines = max(
        grid_coverage(horizontal_position, pixel_size, 1.0, 0.03) * 0.4,
        grid_coverage(horizontal_position, pixel_size, 10.0, 0.10),
    ) * f32(fragment.is_grid_shown);

    var output: GeometryOutput;
    output.base_color = vec4<f32>(mix(mix(dry_color, water_color, wetness), GRID_COLOR, lines), 0.0);
    output.normal = encode_normal(normalize(mix(normal, vec3<f32>(0.0, 1.0, 0.0), wetness)));
    output.material = vec4<f32>(mix(0.95, WATER_ROUGHNESS, wetness), 0.0, 0.0, 0.0);
    output.motion = motion_from(fragment.position.xy, fragment.previous_position);
    return output;
}
