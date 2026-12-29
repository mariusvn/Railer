// The terrain, for the geometry pass and for the shadow maps. Must match terrain_drawer.rs.
//
// Tiles are drawn in square blocks. Each block has a level of detail, whose samples are twice as far
// apart as those of the previous one, and slowly takes the shape of the next level before being
// replaced by it: continuous levels of detail, after Strugar, 2010.
//
// To be used after common.wgsl, geometry_buffer.wgsl, ground.wgsl and ground_materials.wgsl.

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

const SHALLOW_WATER_COLOR = vec3<f32>(0.045, 0.07, 0.06);
const DEEP_WATER_COLOR = vec3<f32>(0.008, 0.022, 0.028);
// Metres from the camera between which the aerial image replaces the materials.
const IMAGE_START: f32 = 120.0;
const IMAGE_END: f32 = 500.0;
// From the colours of the aerial image to those of the ground, without its blue haze. Measured on the
// line: brings an old road, which is about as grey as (0.12, 0.12, 0.12), to its true colour.
const IMAGE_GAIN = vec3<f32>(0.68, 0.60, 0.52);
// Estimated for a flight around noon in July. Unit vector.
const SUN_OF_IMAGE = vec3<f32>(0.10, 0.87, 0.48);
// Metres of each texel of the aerial image that colours the materials. About twice as many are
// averaged, which hides trees, cars and their shadows.
const TINT_TEXEL_SIZE: f32 = 4.0;
// The same for water: hides boats and pontoons.
const WATER_TINT_SIZE: f32 = 32.0;
// Metres around a point where water makes a shore of it.
const SHORE_SIZE: f32 = 45.0;
// Must match TRACK_REACH in terrain/textures.rs, in metres.
const TRACK_REACH: f32 = 16.0;
// Metres from the middle of the track to which its platform is covered with gravel.
const GRAVEL_REACH: f32 = 4.6;
// Metres from the middle of the track to the foot of the ballast, where the roads that cross it stop.
const BALLAST_REACH: f32 = 2.7;

// These four must match terrain/paving.rs. Metres on each side of an edge.
const PAVING_REACH: f32 = 4.0;
const ROAD_NUMBER_BITS: u32 = 13u;
const SURFACE_COUNT: u32 = 6u;
const GRAVEL_SURFACE: u32 = 5u;
// Must match TOWN_SIDE in terrain/textures.rs.
const TOWN_SIDE: f32 = 64.0;
// Metres of the lines between two lanes, and from the start of one to that of the next.
const DASH_LENGTH: f32 = 3.0;
const DASH_PERIOD: f32 = 13.0;
const LANE_LINE_WIDTH: f32 = 0.12;
const EDGE_LINE_WIDTH: f32 = 0.18;
// Metres from an edge line to the end of the asphalt.
const EDGE_LINE_MARGIN: f32 = 0.25;
const PAINT_COLOR = vec3<f32>(0.58, 0.58, 0.55);
const KERB_WIDTH: f32 = 0.15;
// In pixels.
const CONTOUR_WIDTH: f32 = 1.5;
const CONTOUR_COLOR = vec3<f32>(0.30, 0.30, 0.30);
const KERB_COLOR = vec3<f32>(0.40, 0.385, 0.35);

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
    tile_east: i32,
    tile_south: i32,
    padding: u32,
}

// See `RoadPiece` in terrain/paving.rs.
struct RoadPiece {
    start: vec2<f32>,
    end: vec2<f32>,
    half_width: f32,
    distance: f32,
    paint_start: f32,
    paint_end: f32,
    surface: u32,
    lane_count: u32,
    has_edge_lines: u32,
    padding: u32,
}

// Shares its place with `frame`, which the shadow maps do not use.
@group(0) @binding(0) var<uniform> terrain_shadow_projection: mat4x4<f32>;
@group(1) @binding(0) var<storage, read> terrain_heights: array<f32>;
@group(1) @binding(1) var<uniform> terrain_tile: TerrainTile;
@group(1) @binding(2) var slope_texture: texture_2d<f32>;
// See `TileTextures::surroundings`.
@group(1) @binding(3) var surroundings_texture: texture_2d<f32>;
@group(1) @binding(4) var aerial_texture: texture_2d<f32>;
@group(1) @binding(5) var terrain_sampler: sampler;
// See `TilePaving`.
@group(1) @binding(6) var paving_edges: texture_2d<f32>;
@group(1) @binding(7) var paving_covers: texture_2d<u32>;
@group(1) @binding(8) var<storage, read> road_pieces: array<RoadPiece>;
// See `TileTextures::town_shares`.
@group(1) @binding(9) var town_texture: texture_2d<f32>;
// See `TilePaint` in terrain/layers.rs: material, strength, covers roads. A single empty texel
// without paint.
@group(1) @binding(10) var paint_texture: texture_2d<u32>;
// The smaller levels of the aerial texture. Not compressed near the camera: the materials are chosen
// from ratios between colours, which BC1 moves towards grey.
@group(1) @binding(11) var tint_texture: texture_2d<f32>;
// See `TileTextures::ground_shares`.
@group(1) @binding(12) var ground_share_texture: texture_2d<f32>;
// See `TileTextures::ground_materials`: material, 0 without opinion, then the direction of the rows
// in sixteenths of a half turn, from east towards south, then how worn it is.
@group(1) @binding(13) var ground_material_texture: texture_2d<u32>;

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
    // Seconds, from 0 to 1000.
    @location(5) water_time: f32,
    // Metres between two contour lines, 0 without any, then their opacity.
    @location(6) contours: vec2<f32>,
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
    @location(5) @interpolate(flat) water_time: f32,
    @location(6) @interpolate(flat) contours: vec2<f32>,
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
    fragment.water_time = block.water_time;
    fragment.contours = block.contours;
    return fragment;
}

// Smooth noise from 0 to 1. `cell_size` divides the tile, so that the pattern goes on in the next one.
fn tile_noise(tile_position: vec2<f32>, cell_size: f32) -> f32 {
    return repeated_noise(tile_position, cell_size, u32(round(TILE_SIZE / cell_size)));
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

// What the aerial image shows was lit by the sun of that day.
fn color_from_image(image_color: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let light = 0.25 + 0.75 * max(dot(normal, SUN_OF_IMAGE), 0.0) / SUN_OF_IMAGE.y;
    return image_color * IMAGE_GAIN / clamp(light, 0.5, 1.6);
}

// A cubic filter made of four linear ones, after Sigg and Hadwiger, 2005. Large texels read with a
// linear filter would show the star shape of each one, once compared with a limit.
fn smooth_image(texture_position: vec2<f32>, level: u32) -> vec4<f32> {
    let side = vec2<f32>(textureDimensions(tint_texture, level));
    let place = texture_position * side - 0.5;
    let texel = floor(place);
    let after = place - texel;
    let before = 1.0 - after;
    let first_share = before * before * before / 6.0;
    let second_share = 2.0 / 3.0 - 0.5 * after * after * (2.0 - after);
    let fourth_share = after * after * after / 6.0;
    let low_share = first_share + second_share;
    let high_share = 1.0 - low_share;
    let low = (texel - 0.5 + second_share / low_share) / side;
    let high = (texel + 1.5 + fourth_share / high_share) / side;
    let detail = f32(level);
    let north = low_share.x * textureSampleLevel(tint_texture, terrain_sampler, low, detail)
        + high_share.x
            * textureSampleLevel(tint_texture, terrain_sampler, vec2<f32>(high.x, low.y), detail);
    let south = low_share.x
        * textureSampleLevel(tint_texture, terrain_sampler, vec2<f32>(low.x, high.y), detail)
        + high_share.x * textureSampleLevel(tint_texture, terrain_sampler, high, detail);
    return low_share.y * north + high_share.y * south;
}

// The level of the aerial image whose texels have about this size, in metres.
fn image_level(texel_size: f32) -> u32 {
    let side = f32(textureDimensions(tint_texture).x);
    return u32(max(round(log2(texel_size * side / TILE_SIZE)), 0.0));
}

struct GroundCover {
    first: u32,
    second: u32,
    second_share: f32,
}

// The materials that the shader chooses by itself, and that can be painted, are all below this.
const CHOSEN_COUNT: u32 = PAVING_STONES + 1u;

// The two strongest materials. The third one is subtracted from both, so that nothing jumps when it
// takes the place of the second.
fn strongest_materials(weights: array<f32, CHOSEN_COUNT>) -> GroundCover {
    var strengths = weights;
    var first = DRY_GRASS;
    var second = DRY_GRASS;
    var first_weight = -1.0;
    var second_weight = -1.0;
    var third_weight = 0.0;
    for (var material = DRY_GRASS; material <= PAVING_STONES; material++) {
        let weight = strengths[material];
        if weight > first_weight {
            third_weight = max(second_weight, 0.0);
            second = first;
            second_weight = first_weight;
            first = material;
            first_weight = weight;
        } else if weight > second_weight {
            third_weight = max(second_weight, 0.0);
            second = material;
            second_weight = weight;
        } else {
            third_weight = max(third_weight, weight);
        }
    }
    let first_part = first_weight - third_weight;
    let second_part = max(second_weight, 0.0) - third_weight;
    return GroundCover(first, second, second_part / max(first_part + second_part, 0.0001));
}

struct Surroundings {
    steepness: f32,
    altitude: f32,
    track_distance: f32,
    // Share of water within a few dozen metres.
    near_water: f32,
    // Corrected colour of the aerial image, and how much there is of it.
    image: vec4<f32>,
    // Slow noise from -0.5 to 0.5.
    patches: f32,
    // From 0 in the country to 1 between houses.
    town: f32,
    // From 0 to 1 along a road, where dust and gravel gather.
    roadside: f32,
    // Plants, scrub, open ground and hard ground: see `TileGrass::ground_shares`.
    ground: vec4<f32>,
}

// Share of bare rock on a slope, away from the track.
fn cliff_share(steepness: f32, patches: f32, track_distance: f32) -> f32 {
    return smoothstep(0.75, 1.1, steepness + patches * 0.3)
        * smoothstep(0.7, 1.0, track_distance / TRACK_REACH);
}

fn choose_cover(place: Surroundings) -> GroundCover {
    let brightest = max(place.image.r, max(place.image.g, place.image.b));
    let darkest = min(place.image.r, min(place.image.g, place.image.b));
    let saturation = (brightest - darkest) / max(brightest, 0.001);
    let greenness = place.image.g / max(max(place.image.r, place.image.b), 0.001);
    // A narrow limit: half soil and half grass over a whole field looks like waste ground.
    let plants = smoothstep(0.25, 0.55, place.ground.x + place.patches * 0.2);
    let scrub = place.ground.y;
    // What is known to be open ground is not paved, and is not a yard between houses.
    let open = place.ground.z;
    let town = place.town * (1.0 - open);
    // What is much bluer than asphalt is a shadow.
    let shadow = smoothstep(1.1, 1.3, place.image.b / max(place.image.r, 0.001));
    let paved = (1.0 - smoothstep(0.10, 0.24, saturation + place.patches * 0.08))
        * smoothstep(0.06, 0.12, brightest) * (1.0 - shadow)
        * (1.0 - smoothstep(1.02, 1.18, greenness)) * place.image.a * (1.0 - open);
    let bare_or_paved = 1.0 - plants;
    // Between houses, hardly any ground is left bare.
    let bare = bare_or_paved * (1.0 - town);

    let low = 1.0 - smoothstep(0.9, 1.9, place.altitude + place.patches);
    let shore = low * smoothstep(0.02, 0.2, place.near_water + place.patches * 0.05);
    let bright = smoothstep(0.17, 0.28, brightest) * place.image.a;
    let cliff = cliff_share(place.steepness, place.patches, place.track_distance);
    let platform =
        1.0 - smoothstep(GRAVEL_REACH - 0.7, GRAVEL_REACH + 0.7, place.track_distance + place.patches);

    var weights: array<f32, CHOSEN_COUNT>;
    weights[DRY_GRASS] = 0.1 + plants * (1.0 - shore) * (1.0 - 0.4 * scrub);
    weights[GARRIGUE_SOIL] = scrub * (0.45 * plants + 0.8 * bare);
    weights[LIMESTONE] = cliff * 3.0 + scrub * bare * bright * 1.2;
    weights[SAND] = shore * bare * bright * 1.6;
    weights[SALT_MARSH] = shore * (plants + bare * (1.0 - bright));
    weights[FIELD_SOIL] = bare * (1.0 - scrub) * (1.0 - shore);
    // Beside the tracks of a station.
    let yard = place.town * (1.0 - smoothstep(0.5, 0.9, place.track_distance / TRACK_REACH));
    let roadside = place.roadside * (1.0 - place.town);
    weights[GRAVEL_PATH] = max(platform * 4.0, max(roadside * 2.0, yard * 1.5));
    // The roads are imported: what else looks paved is a yard, seldom new.
    let yard_paving = max(paved * 1.6, bare_or_paved * town * 1.4);
    weights[OLD_ASPHALT] = max(yard_paving, place.ground.w * 1.6) * (1.0 - cliff);
    return strongest_materials(weights);
}

fn has_rows(material: u32) -> bool {
    return material == PLOUGHED_SOIL || material == CROP_ROWS;
}

// Those that can meet at one place, and those that are drawn there.
const MOST_COVERS: u32 = 12u;
const DRAWN_COVERS: u32 = 4u;

// Every material of a place with its share. They are only put together at the end: with fewer of them
// along the way, one would jump where it takes the place of another.
struct CoverMix {
    // Material and direction of its rows, see `near_cover`.
    covers: array<vec2<u32>, MOST_COVERS>,
    shares: array<f32, MOST_COVERS>,
    count: u32,
}

fn add_cover(cover_mix: ptr<function, CoverMix>, cover: vec2<u32>, share: f32) {
    if share <= 0.0 {
        return;
    }
    var slot = 0u;
    while slot < (*cover_mix).count && any((*cover_mix).covers[slot] != cover) {
        slot++;
    }
    // More than that never meet, or their share is too small to be seen.
    if slot == MOST_COVERS {
        return;
    }
    if slot == (*cover_mix).count {
        (*cover_mix).covers[slot] = cover;
        (*cover_mix).shares[slot] = 0.0;
        (*cover_mix).count++;
    }
    (*cover_mix).shares[slot] += share;
}

// Puts the materials given to the cells around a place where the chosen ones are soft. Gravel, shore,
// rock and paving stay, and so does what was chosen where the cells have no opinion. Limits are about
// 4 m wide: numbers cannot be filtered, so 16 texels are weighed here, like those of a cubic filter.
fn mix_covers(chosen: GroundCover, position: vec2<f32>, cliff: f32) -> CoverMix {
    var result: CoverMix;
    let first_share = 1.0 - chosen.second_share;
    let first_soft = first_share * softness(chosen.first, cliff);
    let second_soft = chosen.second_share * softness(chosen.second, cliff);
    let soft_share = first_soft + second_soft;
    add_cover(&result, vec2<u32>(chosen.first, 0u), first_share - first_soft);
    add_cover(&result, vec2<u32>(chosen.second, 0u), chosen.second_share - second_soft);
    if soft_share <= 0.0 {
        return result;
    }

    let side = vec2<i32>(textureDimensions(ground_material_texture));
    let texel_position = position / TILE_SIZE * vec2<f32>(side) - 0.5;
    let first_texel = floor(texel_position);
    let after = texel_position - first_texel;
    let middle = near_cover(first_texel, 5u, side);
    let worn = mix(
        mix(f32(middle.z), f32(near_cover(first_texel, 6u, side).z), after.x),
        mix(
            f32(near_cover(first_texel, 9u, side).z),
            f32(near_cover(first_texel, 10u, side).z),
            after.x,
        ),
        after.y,
    ) / 255.0;
    var near: CoverMix;
    // Most of the ground is far from any limit.
    if all(near_cover(first_texel, 0u, side).xy == middle.xy)
        && all(near_cover(first_texel, 3u, side).xy == middle.xy)
        && all(near_cover(first_texel, 12u, side).xy == middle.xy)
        && all(near_cover(first_texel, 15u, side).xy == middle.xy)
    {
        add_cover(&near, middle.xy, 1.0);
    } else {
        let before = 1.0 - after;
        let weights = array<vec2<f32>, 4>(
            before * before * before / 6.0,
            2.0 / 3.0 - 0.5 * after * after * (2.0 - after),
            2.0 / 3.0 - 0.5 * before * before * (2.0 - before),
            after * after * after / 6.0,
        );
        for (var index = 0u; index < 16u; index++) {
            let weight = weights[index % 4u].x * weights[index / 4u].y;
            add_cover(&near, near_cover(first_texel, index, side).xy, weight);
        }
    }
    for (var index = 0u; index < near.count; index++) {
        let cover = near.covers[index];
        let share = near.shares[index];
        if cover.x == 0u {
            add_cover(&result, vec2<u32>(chosen.first, 0u), share * first_soft);
            add_cover(&result, vec2<u32>(chosen.second, 0u), share * second_soft);
        } else {
            add_cover(&result, cover, share * soft_share * (1.0 - worn));
            let under = vec2<u32>(material_under(cover.x), 0u);
            add_cover(&result, under, share * soft_share * worn);
        }
    }
    return result;
}

// What shows where a material is worn or overgrown. None has rows.
fn material_under(material: u32) -> u32 {
    switch material {
        case GREEN_GRASS, PLOUGHED_SOIL, STONY_SOIL, GRAVEL_PATH: {
            return MEADOW;
        }
        case MEADOW, PINE_LITTER, GARRIGUE_SOIL: {
            return WITHERED_GRASS;
        }
        case WITHERED_GRASS, CROP_ROWS, LEAF_LITTER: {
            return FIELD_SOIL;
        }
        default: {
            return material;
        }
    }
}

// Material, direction and how worn it is, of one of the 16 texels around a place, row after row.
fn near_cover(first_texel: vec2<f32>, index: u32, side: vec2<i32>) -> vec3<u32> {
    let corner = vec2<i32>(vec2<u32>(index % 4u, index / 4u)) - 1;
    let texel = clamp(vec2<i32>(first_texel) + corner, vec2<i32>(0), side - 1);
    let cell = textureLoad(ground_material_texture, texel, 0).rgb;
    let material = min(cell.x, MATERIAL_COUNT - 1u);
    return vec3<u32>(material, select(0u, cell.y, has_rows(material)), cell.z);
}

fn rows_direction(cell: vec2<u32>) -> vec2<f32> {
    if !has_rows(cell.x) {
        return vec2<f32>(0.0);
    }
    let angle = f32(cell.y) * radians(180.0) / 16.0;
    return vec2<f32>(cos(angle), sin(angle));
}

// Share of a material that the cells replace.
fn softness(material: u32, cliff: f32) -> f32 {
    if material == LIMESTONE {
        return 1.0 - smoothstep(0.0, 0.2, cliff);
    }
    return select(
        0.0,
        1.0,
        material == DRY_GRASS || material == GARRIGUE_SOIL || material == FIELD_SOIL,
    );
}

struct CoverSample {
    soil: MaterialSample,
    average: vec3<f32>,
    // Share of asphalt, concrete and stones.
    hardness: f32,
    // Share of the materials of the fields, which keep more of their own colour.
    field_share: f32,
}

// Grass takes more of the colour of the photo than the other new materials.
fn is_field(material: u32) -> f32 {
    let is_grass = material >= MEADOW && material <= GREEN_GRASS;
    return select(0.0, 1.0, material >= PLOUGHED_SOIL && !is_grass);
}

fn is_hard(material: u32) -> f32 {
    return select(0.0, 1.0, material >= ASPHALT && material <= PAVING_STONES);
}

// The joints must go on from one slab to the next: each slab shows one of the four of the texture at
// random, and each row of stones starts anywhere in one of the eight rows.
fn variation_of(material: u32, position: vec2<f32>, variation: Variation) -> Variation {
    let place = max(position, vec2<f32>(0.0)) / material_sizes[material].x;
    // Moved along the rows only, which would break otherwise.
    if has_rows(material) {
        return Variation(
            vec2<f32>(variation.first_offset.x, 0.0),
            vec2<f32>(variation.second_offset.x, 0.0),
            variation.second_share,
        );
    }
    if material == CONCRETE_SLABS {
        let slab = vec2<u32>(place * 2.0);
        let chosen = vec2<f32>(random_value(slab), random_value(slab + vec2<u32>(7919u, 104729u)));
        return Variation(floor(chosen * 1.999) * 0.5, vec2<f32>(0.0), 0.0);
    }
    if material == PAVING_STONES {
        let row = u32(place.y * 8.0);
        let chosen =
            vec2<f32>(random_value(vec2<u32>(row, 11u)), random_value(vec2<u32>(row, 23u)));
        return Variation(
            vec2<f32>(chosen.x, floor(chosen.y * 7.999) / 8.0),
            vec2<f32>(0.0),
            0.0,
        );
    }
    return variation;
}

// The small relief of the ground, near the camera only: it is drawn on flat triangles. Set once for each
// pixel, before the materials are read.
struct Relief {
    // Metres along the tile for each metre up, towards the camera and towards the sun.
    to_camera: vec2<f32>,
    to_sun: vec2<f32>,
    // From 0 to 1, how much of each effect is left at this distance.
    parallax: f32,
    shadow: f32,
}
var<private> relief: Relief;

// Metres from the camera between which the effects fade away.
const PARALLAX_END = vec2<f32>(9.0, 18.0);
const SMALL_SHADOW_END = vec2<f32>(22.0, 45.0);
const CAVITY_END = vec2<f32>(40.0, 90.0);
const SMALL_SHADOW_STEPS: u32 = 4u;
// Share of the colour that a small shadow takes. The sky still lights it.
const SMALL_SHADOW_STRENGTH: f32 = 0.5;

fn relief_from(camera_relative_position: vec3<f32>, normal: vec3<f32>) -> Relief {
    let view_distance = length(camera_relative_position);
    let to_camera = -camera_relative_position / view_distance;
    let sun = frame.direction_to_sun.xyz;
    let sun_height = dot(sun, normal);
    // Stretched at a grazing angle, both would show their steps.
    return Relief(
        to_camera.xz / max(dot(to_camera, normal), 0.2),
        sun.xz / max(sun_height, 0.2),
        1.0 - smoothstep(PARALLAX_END.x, PARALLAX_END.y, view_distance),
        (1.0 - smoothstep(SMALL_SHADOW_END.x, SMALL_SHADOW_END.y, view_distance))
            * smoothstep(0.02, 0.12, sun_height),
    );
}

// Moves the place to what the camera sees of the relief, and returns how much of the sun is hidden
// from it. `turn` takes a vector of the tile to the axes of the texture.
fn follow_relief(
    material: u32,
    turn: mat2x2<f32>,
    place: ptr<function, SurfacePlace>,
    variation: Variation,
) -> f32 {
    let sizes = material_sizes[material];
    if sizes.y <= 0.0 || relief.shadow <= 0.0 {
        return 0.0;
    }
    // Only the copy of the texture that is seen the most.
    let offset =
        select(variation.first_offset, variation.second_offset, variation.second_share > 0.5);
    let texel_count = f32(textureDimensions(material_colors).x) / sizes.x;
    let texels = max(
        min(length((*place).change_x), length((*place).change_y)) * texel_count,
        1.0,
    );
    let level = log2(texels);
    if relief.parallax > 0.0 {
        let along = turn * relief.to_camera * sizes.y * relief.parallax;
        let step_count = mix(4.0, 10.0, saturate(length(relief.to_camera) / 3.0));
        // From half the relief above the triangles to half of it below.
        var ray_height = 1.0;
        var last_gap = 1.0;
        for (var index = 0u; index < 10u; index++) {
            let next_height = max(ray_height - 1.0 / step_count, 0.0);
            let position = (*place).position + along * (next_height - 0.5);
            let height = height_at(material, position / sizes.x + offset, level);
            let gap = next_height - height;
            if gap <= 0.0 {
                ray_height = mix(next_height, ray_height, -gap / max(last_gap - gap, 0.0001));
                break;
            }
            ray_height = next_height;
            last_gap = gap;
            if ray_height <= 0.0 {
                break;
            }
        }
        (*place).position += along * (ray_height - 0.5);
    }
    let height = height_at(material, (*place).position / sizes.x + offset, level);
    let towards_sun = turn * relief.to_sun * sizes.y;
    var hidden = 0.0;
    for (var index = 1u; index <= SMALL_SHADOW_STEPS; index++) {
        let rise = (1.0 - height) * f32(index) / f32(SMALL_SHADOW_STEPS + 1u);
        let position = (*place).position + towards_sun * rise;
        let higher = height_at(material, position / sizes.x + offset, level) - height - rise;
        hidden = max(hidden, higher);
    }
    // Where both copies of the texture are seen, the shadows of one would stain the other.
    let copy_share = abs(2.0 * saturate(variation.second_share) - 1.0);
    return smoothstep(0.0, 0.18, hidden) * relief.shadow * copy_share;
}

fn height_at(material: u32, uv: vec2<f32>, level: f32) -> f32 {
    return textureSampleLevel(material_colors, material_sampler, uv, material, level).a;
}

// Turns a material with rows so that its +u goes along them.
fn sample_ground(
    material: u32,
    rows: vec2<f32>,
    place: SurfacePlace,
    variation: Variation,
) -> MaterialSample {
    let varied = variation_of(material, place.position, variation);
    if all(rows == vec2<f32>(0.0)) {
        var seen = place;
        let shadow = follow_relief(material, mat2x2<f32>(1.0, 0.0, 0.0, 1.0), &seen, varied);
        var plain = sample_material(material, seen, varied);
        plain.color *= 1.0 - SMALL_SHADOW_STRENGTH * shadow;
        return plain;
    }
    // Takes a vector of the tile to the axes of the texture: along the rows, then across.
    let turn = mat2x2<f32>(rows.x, -rows.y, rows.y, rows.x);
    let period = material_sizes[material].x;
    // Of the corner of the tile, without the whole periods that would cost precision.
    let corner = vec2<f32>(f32(terrain_tile.tile_east), f32(terrain_tile.tile_south)) * TILE_SIZE;
    var turned = SurfacePlace(
        turn * place.position + fract(turn * corner / period) * period,
        turn * place.change_x,
        turn * place.change_y,
    );
    let shadow = follow_relief(material, turn, &turned, varied);
    var sampled = sample_material(material, turned, varied);
    sampled.color *= 1.0 - SMALL_SHADOW_STRENGTH * shadow;
    sampled.slope = sampled.slope * turn;
    return sampled;
}

fn sample_cover(cover: GroundCover, place: SurfacePlace, variation: Variation) -> CoverSample {
    let first = sample_ground(cover.first, vec2<f32>(0.0), place, variation);
    let first_average = average_color(cover.first);
    if cover.second_share <= 0.01 {
        return CoverSample(first, first_average, is_hard(cover.first), is_field(cover.first));
    }
    let second = sample_ground(cover.second, vec2<f32>(0.0), place, variation);
    let share = share_by_height(first.height, second.height, cover.second_share);
    return CoverSample(
        mix_samples(first, second, share),
        mix(first_average, average_color(cover.second), cover.second_share),
        mix(is_hard(cover.first), is_hard(cover.second), cover.second_share),
        mix(is_field(cover.first), is_field(cover.second), cover.second_share),
    );
}

// The strongest materials, of which the highest shows, as in `share_by_height`.
fn sample_mix(
    cover_mix: ptr<function, CoverMix>,
    place: SurfacePlace,
    variation: Variation,
) -> CoverSample {
    // The strongest ones go first.
    let drawn_count = min((*cover_mix).count, DRAWN_COVERS);
    for (var index = 0u; index < drawn_count; index++) {
        var strongest = index;
        for (var other = index + 1u; other < (*cover_mix).count; other++) {
            if (*cover_mix).shares[other] > (*cover_mix).shares[strongest] {
                strongest = other;
            }
        }
        let cover = (*cover_mix).covers[strongest];
        let share = (*cover_mix).shares[strongest];
        (*cover_mix).covers[strongest] = (*cover_mix).covers[index];
        (*cover_mix).shares[strongest] = (*cover_mix).shares[index];
        (*cover_mix).covers[index] = cover;
        (*cover_mix).shares[index] = share;
    }
    // The first one that is left out is taken away from all the others: they do not jump when it comes
    // in.
    var left_out = 0.0;
    for (var index = drawn_count; index < (*cover_mix).count; index++) {
        left_out = max(left_out, (*cover_mix).shares[index]);
    }
    var total = 0.0;
    for (var index = 0u; index < drawn_count; index++) {
        total += (*cover_mix).shares[index] - left_out;
    }

    var samples: array<MaterialSample, DRAWN_COVERS>;
    var shares: array<f32, DRAWN_COVERS>;
    var highest = 0.0;
    var result = CoverSample(
        MaterialSample(vec3<f32>(0.0), 0.0, vec2<f32>(0.0), 0.0),
        vec3<f32>(0.0),
        0.0,
        0.0,
    );
    for (var index = 0u; index < drawn_count; index++) {
        let share = ((*cover_mix).shares[index] - left_out) / max(total, 0.0001);
        shares[index] = share;
        if share <= 0.004 {
            continue;
        }
        let cover = (*cover_mix).covers[index];
        samples[index] = sample_ground(cover.x, rows_direction(cover), place, variation);
        highest = max(highest, samples[index].height + share);
        result.average += average_color(cover.x) * share;
        result.hardness += is_hard(cover.x) * share;
        result.field_share += is_field(cover.x) * share;
    }
    var part_sum = 0.0;
    for (var index = 0u; index < drawn_count; index++) {
        let share = shares[index];
        if share <= 0.004 {
            continue;
        }
        let part = max(samples[index].height + share - highest + 0.25, 0.0) * share;
        result.soil.color += samples[index].color * part;
        result.soil.height += samples[index].height * part;
        result.soil.slope += samples[index].slope * part;
        result.soil.roughness += samples[index].roughness * part;
        part_sum += part;
    }
    let scale = 1.0 / max(part_sum, 0.0001);
    result.soil.color *= scale;
    result.soil.height *= scale;
    result.soil.slope *= scale;
    result.soil.roughness *= scale;
    return result;
}

// `surface` is a `GroundSurface` of terrain/paving.rs.
fn paving_material(surface: u32) -> u32 {
    var material = GRAVEL_PATH;
    if surface == 1u {
        material = ASPHALT;
    } else if surface == 2u {
        material = OLD_ASPHALT;
    } else if surface == 3u {
        material = CONCRETE_SLABS;
    } else if surface == 4u {
        material = PAVING_STONES;
    }
    return material;
}

// The position is in texels. The limit between two surfaces goes between the texels, and not around
// each one.
fn area_cover(texel_position: vec2<f32>) -> GroundCover {
    let last_texel = vec2<i32>(textureDimensions(paving_covers)) - vec2<i32>(1);
    let first_texel = floor(texel_position - 0.5);
    let after = texel_position - 0.5 - first_texel;
    var shares: array<f32, SURFACE_COUNT>;
    for (var index = 0u; index < 4u; index++) {
        let corner = vec2<f32>(f32(index & 1u), f32(index >> 1u));
        let texel = clamp(vec2<i32>(first_texel + corner), vec2<i32>(0), last_texel);
        let surface = textureLoad(paving_covers, texel, 0).r >> ROAD_NUMBER_BITS;
        let weight = mix(1.0 - after, after, corner);
        shares[min(surface, SURFACE_COUNT - 1u)] += weight.x * weight.y;
    }
    var first = GRAVEL_SURFACE;
    var second = GRAVEL_SURFACE;
    var first_share = 0.0;
    var second_share = 0.0;
    // 0 is no surface.
    for (var surface = 1u; surface < SURFACE_COUNT; surface++) {
        let share = shares[surface];
        if share > first_share {
            second = first;
            second_share = first_share;
            first = surface;
            first_share = share;
        } else if share > second_share {
            second = surface;
            second_share = share;
        }
    }
    let share = second_share / max(first_share + second_share, 0.0001);
    return GroundCover(
        paving_material(first),
        paving_material(second),
        smoothstep(0.35, 0.65, share),
    );
}

struct GroundPaint {
    cover: GroundCover,
    strength: f32,
    // Share of the paint that also goes over roads and paved areas.
    covers_roads: f32,
}

// Numbers cannot be filtered: the four texels around the place are weighed here.
fn read_paint(texture_position: vec2<f32>) -> GroundPaint {
    var painting = GroundPaint(GroundCover(DRY_GRASS, DRY_GRASS, 0.0), 0.0, 0.0);
    let side = textureDimensions(paint_texture);
    if side.x == 1u {
        return painting;
    }
    let texel_position = texture_position * vec2<f32>(side);
    let first_texel = floor(texel_position - 0.5);
    let after = texel_position - 0.5 - first_texel;
    let last_texel = vec2<i32>(side) - vec2<i32>(1);
    var strengths: array<f32, CHOSEN_COUNT>;
    for (var index = 0u; index < 4u; index++) {
        let corner = vec2<f32>(f32(index & 1u), f32(index >> 1u));
        let texel = clamp(vec2<i32>(first_texel + corner), vec2<i32>(0), last_texel);
        let value = textureLoad(paint_texture, texel, 0);
        let weight = mix(1.0 - after, after, corner);
        let strength = f32(value.g) / 255.0 * weight.x * weight.y;
        strengths[min(value.r, CHOSEN_COUNT - 1u)] += strength;
        painting.strength += strength;
        painting.covers_roads += strength * f32(value.b) / 255.0;
    }
    if painting.strength <= 0.0 {
        return painting;
    }
    painting.covers_roads /= painting.strength;
    var first = DRY_GRASS;
    var second = DRY_GRASS;
    var first_strength = 0.0;
    var second_strength = 0.0;
    for (var material = DRY_GRASS; material <= PAVING_STONES; material++) {
        let strength = strengths[material];
        if strength > first_strength {
            second = first;
            second_strength = first_strength;
            first = material;
            first_strength = strength;
        } else if strength > second_strength {
            second = material;
            second_strength = strength;
        }
    }
    let share = second_strength / max(first_strength + second_strength, 0.0001);
    painting.cover = GroundCover(first, second, smoothstep(0.35, 0.65, share));
    return painting;
}

// Part of a pixel of `pixel_width` metres that a line covers, from the distance between their middles.
fn line_coverage(from_line: f32, line_width: f32, pixel_width: f32) -> f32 {
    let width = max(pixel_width, 0.005);
    let end = min(from_line + width * 0.5, line_width * 0.5);
    let start = max(from_line - width * 0.5, -line_width * 0.5);
    return saturate((end - start) / width);
}

// Of the lines between the lanes and along the edges.
fn road_paint(road: RoadPiece, place: SurfacePlace) -> f32 {
    let direction = normalize(road.end - road.start);
    let normal = vec2<f32>(-direction.y, direction.x);
    let from_start = place.position - road.start;
    let distance = road.distance + dot(from_start, direction);
    if distance < road.paint_start || distance > road.paint_end {
        return 0.0;
    }
    var paint = 0.0;
    let across = dot(from_start, normal);
    let pixel_width = abs(dot(place.change_x, normal)) + abs(dot(place.change_y, normal));
    if road.lane_count > 1u {
        let lane_width = 2.0 * road.half_width / f32(road.lane_count);
        let from_side = across + road.half_width;
        let line = clamp(round(from_side / lane_width), 1.0, f32(road.lane_count) - 1.0);
        let pixel_length =
            abs(dot(place.change_x, direction)) + abs(dot(place.change_y, direction));
        let from_dash = abs(fract(distance / DASH_PERIOD) - 0.5) * DASH_PERIOD;
        paint = line_coverage(abs(from_side - line * lane_width), LANE_LINE_WIDTH, pixel_width)
            * line_coverage(from_dash, DASH_LENGTH, pixel_length);
    }
    if road.has_edge_lines > 0u {
        let from_edge_line = abs(road.half_width - EDGE_LINE_MARGIN - abs(across));
        paint = max(paint, line_coverage(from_edge_line, EDGE_LINE_WIDTH, pixel_width));
    }
    return paint;
}

fn edge_share(edge_distance: f32, change: f32) -> f32 {
    let softness = max(change * 0.7, 0.03);
    return smoothstep(-softness, softness, edge_distance);
}

fn luminance_of(color: vec3<f32>) -> f32 {
    return dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// Slopes of two layers of waves that move in different directions. After 1000 s, each one moved by a
// whole number of its periods.
fn water_surface(place: SurfacePlace, time: f32) -> MaterialSample {
    let period = material_sizes[WATER_RIPPLES].x;
    let small = sample_copy(WATER_RIPPLES, place, vec2<f32>(0.1, 0.35) * time / period);
    let wide_scale = 0.4;
    let wide_place = SurfacePlace(
        place.position.yx * wide_scale,
        place.change_x.yx * wide_scale,
        place.change_y.yx * wide_scale,
    );
    let wide = sample_copy(WATER_RIPPLES, wide_place, vec2<f32>(0.05, 0.2) * time / period);
    var surface = mix_samples(small, wide, 0.5);
    surface.slope = small.slope * 0.5 + wide.slope.yx * 0.5;
    return surface;
}

// Of lines with the same width on the screen at any distance. Where the ground is almost flat, a line would
// be a wide stain.
fn contour_coverage(altitude: f32, change: f32, pixel_size: vec2<f32>, step: f32) -> f32 {
    if step <= 0.0 {
        return 0.0;
    }
    let slope = change / max(max(pixel_size.x, pixel_size.y), 0.0001);
    let from_line = abs(fract(altitude / step + 0.5) - 0.5) * step;
    let pixels = from_line / max(change, 0.000001);
    // Where lines would touch each other, they fade.
    let room = 1.0 - smoothstep(0.15, 0.4, change / step);
    return saturate(CONTOUR_WIDTH * 0.5 + 0.5 - pixels) * room * smoothstep(0.0005, 0.002, slope);
}

@fragment
fn fragment_terrain(fragment: TerrainFragment) -> GeometryOutput {
    let horizontal_position = fragment.tile_position.xz;
    let texture_position = horizontal_position / TILE_SIZE;
    let bias = texture_level_bias();
    let slope = textureSampleBias(slope_texture, terrain_sampler, texture_position, bias).xy;
    let surroundings =
        textureSampleBias(surroundings_texture, terrain_sampler, texture_position, bias).rg;
    let seen_image = textureSampleBias(aerial_texture, terrain_sampler, texture_position, bias);
    let place = SurfacePlace(
        horizontal_position,
        dpdx(horizontal_position),
        dpdy(horizontal_position),
    );
    let edge_steps = textureSampleBias(paving_edges, terrain_sampler, texture_position, bias).rg;
    // Of the roads, then of the other areas. In metres, positive on the paving.
    let edge_distances = (edge_steps * 255.0 - 128.0) / 127.0 * PAVING_REACH;
    let edge_changes = fwidth(edge_distances);
    let pixel_size = max(abs(place.change_x) + abs(place.change_y), vec2<f32>(0.0001));
    let altitude = fragment.camera_relative_position.y + frame.camera_height_metres;
    let altitude_change = fwidth(altitude);
    if is_in_tunnel_opening(fragment.tile_position, fragment.spacing) {
        discard;
    }

    let normal = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
    let view_distance = length(fragment.camera_relative_position);
    let track_distance = (1.0 - surroundings.g) * TRACK_REACH;
    let image_color = color_from_image(seen_image.rgb, normal);
    let image_share = smoothstep(IMAGE_START, IMAGE_END, view_distance) * seen_image.a;

    var color = image_color;
    var detail_slope = vec2<f32>(0.0);
    var roughness = 0.95;
    // Of the hollows, by the sky.
    var visibility = 1.0;
    relief = relief_from(fragment.camera_relative_position, normal);
    if image_share < 1.0 {
        let fine_noise = tile_noise(horizontal_position, 4.0);
        let patches = tile_noise(horizontal_position, 20.0) * 0.65 + fine_noise * 0.35 - 0.5;
        // Moves the limits drawn from the image by a metre or two, so that they are irregular.
        let shift = vec2<f32>(fine_noise, tile_noise(horizontal_position, 5.0)) * 3.0 - 1.5;
        let blurred_image =
            smooth_image((horizontal_position + shift) / TILE_SIZE, image_level(TINT_TEXEL_SIZE));
        let tint_color = color_from_image(blurred_image.rgb, normal);
        let surroundings_side = f32(textureDimensions(surroundings_texture).x);
        let shore_level = max(log2(SHORE_SIZE * surroundings_side / TILE_SIZE), 0.0);
        let near_water = textureSampleLevel(
            surroundings_texture,
            terrain_sampler,
            texture_position,
            shore_level,
        ).r;
        let town = textureSampleLevel(
            town_texture,
            terrain_sampler,
            (texture_position * (TOWN_SIDE - 1.0) + 0.5) / TOWN_SIDE,
            0.0,
        ).r;
        // Barely moved: the limits between fields are straight.
        let ground = textureSampleLevel(
            ground_share_texture,
            terrain_sampler,
            texture_position + shift / (3.0 * TILE_SIZE),
            0.0,
        );
        // Near the track, the image shows the real track, which is not exactly where ours is.
        let is_away_from_track = smoothstep(0.35, 0.7, track_distance / TRACK_REACH);

        let texel_position = texture_position * vec2<f32>(textureDimensions(paving_covers));
        let texel = min(
            vec2<i32>(max(texel_position, vec2<f32>(0.0))),
            vec2<i32>(textureDimensions(paving_covers)) - vec2<i32>(1),
        );
        // 0 without any road near.
        let road_number = textureLoad(paving_covers, texel, 0).r & ((1u << ROAD_NUMBER_BITS) - 1u);
        var road: RoadPiece;
        var is_hard_road = 0.0;
        if road_number > 0u {
            road = road_pieces[road_number - 1u];
            is_hard_road = select(1.0, 0.0, road.surface == GRAVEL_SURFACE);
        }
        // Edges crumble in the country, and have kerbs between houses.
        let crumbling = (tile_noise(horizontal_position, 0.5) - 0.5) * mix(0.35, 0.05, town)
            * (1.0 - smoothstep(30.0, 90.0, view_distance));
        let is_off_platform =
            smoothstep(GRAVEL_REACH - 0.4, GRAVEL_REACH + 0.4, track_distance);
        let road_share = edge_share(edge_distances.x + crumbling, edge_changes.x)
            * smoothstep(BALLAST_REACH - 0.2, BALLAST_REACH + 0.2, track_distance);
        let area_share =
            edge_share(edge_distances.y + crumbling, edge_changes.y) * is_off_platform
            // Nobody paves an embankment.
            * (1.0 - smoothstep(0.45, 0.65, length(slope)));
        let painting = read_paint(texture_position);
        let paint_share = painting.strength * is_off_platform;
        // What the paint leaves of the roads and paved areas, with their markings and kerbs.
        let road_left = 1.0 - paint_share * painting.covers_roads;
        let paved_share = max(road_share, area_share) * road_left;

        let variation = variation_from(tile_noise(horizontal_position, 7.8125));
        var covered: CoverSample;
        if paved_share < 1.0 {
            // Full paint hides the ground, which is then not read.
            if paint_share < 0.999 {
                let chosen = choose_cover(Surroundings(
                    length(slope),
                    altitude,
                    track_distance,
                    near_water,
                    vec4<f32>(tint_color, blurred_image.a * is_away_from_track),
                    patches,
                    town,
                    is_hard_road * smoothstep(-1.0, -0.2, edge_distances.x + patches * 0.6),
                    ground,
                ));
                // Moved by a metre or so: the limits wander.
                var cover_mix = mix_covers(
                    chosen,
                    horizontal_position + shift * 0.8,
                    cliff_share(length(slope), patches, track_distance),
                );
                covered = sample_mix(&cover_mix, place, variation);
            }
            if paint_share > 0.0 {
                let painted = sample_cover(painting.cover, place, variation);
                if paint_share < 0.999 {
                    let share = share_by_height(covered.soil.height, painted.soil.height, paint_share);
                    covered = CoverSample(
                        mix_samples(covered.soil, painted.soil, share),
                        mix(covered.average, painted.average, paint_share),
                        mix(covered.hardness, painted.hardness, paint_share),
                        mix(covered.field_share, painted.field_share, paint_share),
                    );
                } else {
                    covered = painted;
                }
            }
        }
        if paved_share > 0.0 {
            var cover = area_cover(texel_position);
            let road_material = paving_material(road.surface);
            if area_share <= 0.0 || road_share >= 1.0 {
                cover = GroundCover(road_material, road_material, 0.0);
            } else if road_share > 0.0 {
                cover = GroundCover(cover.first, road_material, road_share);
            }
            var paving = sample_cover(cover, place, variation);
            // Dust and gravel gather along the edges.
            let from_edge = max(edge_distances.x, edge_distances.y) + crumbling;
            let dust = (1.0 - smoothstep(0.0, 0.35, from_edge)) * (0.3 + 0.5 * fine_noise)
                * (1.0 - 0.7 * town);
            paving.soil.color = mix(paving.soil.color, average_color(GRAVEL_PATH), dust);
            paving.soil.roughness = mix(paving.soil.roughness, 0.95, dust);
            if paved_share < 1.0 {
                covered = CoverSample(
                    mix_samples(covered.soil, paving.soil, paved_share),
                    mix(covered.average, paving.average, paved_share),
                    mix(covered.hardness, paving.hardness, paved_share),
                    mix(covered.field_share, paving.field_share, paved_share),
                );
            } else {
                covered = paving;
            }
        }

        // The materials take the average colour of the image, fully before it replaces them. Close
        // by, paving keeps its own colour: the image shows the cars and the shadows on it. It is
        // never blue, unlike the shadows of the image, and nor is any other ground. Paint keeps its
        // own colour like paving: the image shows what was there before.
        let tint_hardness = mix(covered.hardness, 1.0, paint_share * (1.0 - paved_share));
        let nearest_strength =
            mix(mix(0.6, 0.45, covered.field_share), 0.25, tint_hardness);
        let tint_strength =
            mix(nearest_strength, 1.0, smoothstep(40.0, IMAGE_START, view_distance))
            * blurred_image.a * is_away_from_track;
        var tint = clamp(tint_color / covered.average, vec3<f32>(0.4), vec3<f32>(2.0));
        tint.b = min(tint.b, max(tint.r, tint.g));
        let grey_tint =
            clamp(luminance_of(tint_color) / max(luminance_of(covered.average), 0.001), 0.6, 1.6);
        tint = mix(tint, vec3<f32>(grey_tint), tint_hardness);
        var material_color =
            covered.soil.color * mix(vec3<f32>(1.0), tint, tint_strength) * (1.0 + patches * 0.25);

        // Stains and repairs over dozens of metres, which hide the repetition of the textures.
        let wide_stains = tile_noise(horizontal_position, 40.0) - 0.5;
        let stains = tile_noise(horizontal_position, 15.625) - 0.5;
        let dirt_noise = tile_noise(horizontal_position, 25.0) * 0.6 + fine_noise * 0.4;
        let dirt = smoothstep(0.55, 0.85, dirt_noise);
        material_color *=
            1.0 + covered.hardness * (wide_stains * 0.24 + stains * 0.18 - dirt * 0.12);

        let kerb = is_hard_road * is_off_platform * road_left
            * max(area_share, smoothstep(0.5, 0.8, town))
            * line_coverage(
                abs(edge_distances.x + KERB_WIDTH * 0.5),
                KERB_WIDTH,
                edge_changes.x,
            );
        material_color = mix(material_color, KERB_COLOR * (0.8 + 0.4 * fine_noise), kerb);
        if road_share > 0.0 && road_number > 0u {
            // Worn away on the top of the stones, and in patches.
            let wear = mix(0.25, 0.85, tile_noise(horizontal_position, 1.0))
                * mix(1.0, 0.6, covered.soil.height);
            let paint = road_paint(road, place) * wear * road_share * road_left;
            material_color = mix(material_color, PAINT_COLOR, paint);
        }

        color = mix(material_color, image_color, image_share);
        detail_slope = covered.soil.slope * (1.0 - image_share);
        roughness = mix(covered.soil.roughness, 0.95, image_share);
        let cavity = (1.0 - smoothstep(CAVITY_END.x, CAVITY_END.y, view_distance))
            * (1.0 - covered.hardness);
        visibility = 1.0 - 0.6 * cavity * (1.0 - smoothstep(0.0, 0.55, covered.soil.height));
    }

    // Damp sand and mud along the shore, then the water itself: 0.25 is the water line. It comes from
    // the depth, and not from the triangles, which are flat around it.
    let wetness = smoothstep(0.2, 0.3, surroundings.r);
    let dampness = smoothstep(0.02, 0.18, surroundings.r);
    color *= mix(1.0, 0.55, dampness);
    roughness = mix(roughness, 0.55, dampness);
    if wetness > 0.0 {
        let ripples = water_surface(place, fragment.water_time);
        let depth = saturate(surroundings.r * 2.0 - 1.0);
        let clear_color = mix(SHALLOW_WATER_COLOR, DEEP_WATER_COLOR, depth);
        // Algae and mud colour the lagoons. The reflections of the image are left out.
        let blurred_water = textureSampleLevel(
            tint_texture,
            terrain_sampler,
            texture_position,
            f32(image_level(WATER_TINT_SIZE)),
        );
        // Close by, boats and pontoons would look painted on the water.
        let seen_water =
            mix(color_from_image(blurred_water.rgb, normal), image_color, image_share);
        let water_color =
            mix(clear_color, min(seen_water * 0.8, vec3<f32>(0.08)), 0.5 * seen_image.a);
        color = mix(color, water_color, wetness);
        detail_slope = mix(detail_slope, ripples.slope * mix(0.35, 1.0, depth), wetness);
        roughness = mix(roughness, ripples.roughness, wetness);
    }
    let seen_slope = slope * (1.0 - wetness) + detail_slope;

    let lines = max(
        grid_coverage(horizontal_position, pixel_size, 1.0, 0.03) * 0.4,
        grid_coverage(horizontal_position, pixel_size, 10.0, 0.10),
    ) * f32(fragment.is_grid_shown);

    var output: GeometryOutput;
    let contours = contour_coverage(altitude, altitude_change, pixel_size, fragment.contours.x)
        * fragment.contours.y * (1.0 - wetness);
    color = mix(color, CONTOUR_COLOR, contours);
    output.base_color = vec4<f32>(mix(color, GRID_COLOR, lines), 0.0);
    output.normal = encode_normal(normalize(vec3<f32>(-seen_slope.x, 1.0, -seen_slope.y)));
    let flags = occlusion_flags(
        mix(visibility, 1.0, wetness),
        interleaved_gradient_noise(fragment.position.xy),
    );
    output.material = vec4<f32>(roughness, 0.0, 0.0, f32(flags) / 255.0);
    output.motion = motion_from(fragment.position.xy, fragment.previous_position);
    return output;
}
