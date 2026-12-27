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
// Metres of aerial image averaged to colour the materials: hides trees, cars and their shadows.
const TINT_SIZE: f32 = 6.0;
// Metres around a point where water makes a shore of it.
const SHORE_SIZE: f32 = 45.0;
// Must match TRACK_REACH in terrain/textures.rs, in metres.
const TRACK_REACH: f32 = 16.0;
// Metres from the middle of the track to which its platform is covered with gravel.
const GRAVEL_REACH: f32 = 4.6;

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
// See `TileTextures::surroundings`.
@group(1) @binding(3) var surroundings_texture: texture_2d<f32>;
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
    // Seconds, from 0 to 1000.
    @location(5) water_time: f32,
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

struct GroundCover {
    first: u32,
    second: u32,
    second_share: f32,
}

// The two strongest materials. The third one is subtracted from both, so that nothing jumps when it
// takes the place of the second.
fn strongest_materials(weights: array<f32, MATERIAL_COUNT>) -> GroundCover {
    var strengths = weights;
    var first = DRY_GRASS;
    var second = DRY_GRASS;
    var first_weight = -1.0;
    var second_weight = -1.0;
    var third_weight = 0.0;
    for (var material = DRY_GRASS; material <= ASPHALT; material++) {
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
}

fn choose_cover(place: Surroundings) -> GroundCover {
    let brightest = max(place.image.r, max(place.image.g, place.image.b));
    let darkest = min(place.image.r, min(place.image.g, place.image.b));
    let saturation = (brightest - darkest) / max(brightest, 0.001);
    let greenness = place.image.g / max(max(place.image.r, place.image.b), 0.001);
    // Limits measured on the aerial image of the line: grass and trees are above 1.2, dry fields and
    // sand below 0.9, roads at 1.0 and hardly coloured.
    let seen_plants = smoothstep(0.92, 1.12, greenness);
    let plants = mix(0.75 - place.patches * 1.2, seen_plants, place.image.a);
    let paved = (1.0 - smoothstep(0.12, 0.2, saturation)) * smoothstep(0.07, 0.10, brightest)
        * (1.0 - smoothstep(1.05, 1.15, greenness)) * place.image.a;
    let bare = saturate(1.0 - plants);

    let hills = smoothstep(12.0, 28.0, place.altitude + place.patches * 12.0);
    let low = 1.0 - smoothstep(0.9, 1.9, place.altitude + place.patches);
    let shore = low * smoothstep(0.02, 0.2, place.near_water + place.patches * 0.05);
    let bright = smoothstep(0.17, 0.28, brightest) * place.image.a;
    let cliff = smoothstep(0.75, 1.1, place.steepness + place.patches * 0.3)
        * smoothstep(0.7, 1.0, place.track_distance / TRACK_REACH);
    let platform =
        1.0 - smoothstep(GRAVEL_REACH - 0.7, GRAVEL_REACH + 0.7, place.track_distance + place.patches);

    var weights: array<f32, MATERIAL_COUNT>;
    weights[DRY_GRASS] = 0.1 + plants * (1.0 - shore) * (1.0 - 0.4 * hills);
    weights[GARRIGUE_SOIL] = hills * (0.45 * plants + 0.8 * bare);
    weights[LIMESTONE] = cliff * 3.0 + hills * bare * bright * 1.2;
    weights[SAND] = shore * bare * bright * 1.6;
    weights[SALT_MARSH] = shore * (plants + bare * (1.0 - bright));
    weights[FIELD_SOIL] = bare * (1.0 - hills) * (1.0 - shore);
    weights[GRAVEL_PATH] = platform * 4.0;
    weights[ASPHALT] = paved * 1.6 * (1.0 - cliff);
    return strongest_materials(weights);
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
    let pixel_size = max(abs(place.change_x) + abs(place.change_y), vec2<f32>(0.0001));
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
    if image_share < 1.0 {
        let image_side = f32(textureDimensions(aerial_texture).x);
        let tint_level = max(log2(TINT_SIZE * image_side / TILE_SIZE), 0.0);
        let blurred_image =
            textureSampleLevel(aerial_texture, terrain_sampler, texture_position, tint_level);
        let tint_color = color_from_image(blurred_image.rgb, normal);
        let surroundings_side = f32(textureDimensions(surroundings_texture).x);
        let shore_level = max(log2(SHORE_SIZE * surroundings_side / TILE_SIZE), 0.0);
        let near_water = textureSampleLevel(
            surroundings_texture,
            terrain_sampler,
            texture_position,
            shore_level,
        ).r;
        let patches = tile_noise(horizontal_position, 20.0) * 0.65
            + tile_noise(horizontal_position, 4.0) * 0.35 - 0.5;
        // Near the track, the image shows the real track, which is not exactly where ours is.
        let is_away_from_track = smoothstep(0.35, 0.7, track_distance / TRACK_REACH);
        let cover = choose_cover(Surroundings(
            length(slope),
            fragment.camera_relative_position.y + frame.camera_height_metres,
            track_distance,
            near_water,
            vec4<f32>(tint_color, blurred_image.a * is_away_from_track),
            patches,
        ));

        let variation = variation_from(tile_noise(horizontal_position, 7.8125));
        var soil = sample_material(cover.first, place, variation);
        var average = average_color(cover.first);
        if cover.second_share > 0.01 {
            let second = sample_material(cover.second, place, variation);
            let share = share_by_height(soil.height, second.height, cover.second_share);
            soil = mix_samples(soil, second, share);
            average = mix(average, average_color(cover.second), cover.second_share);
        }
        // The materials take the average colour of the image, fully before it replaces them.
        let tint_strength =
            mix(0.6, 1.0, smoothstep(40.0, IMAGE_START, view_distance)) * blurred_image.a
            * is_away_from_track;
        let tint = clamp(tint_color / average, vec3<f32>(0.4), vec3<f32>(2.0));
        let material_color =
            soil.color * mix(vec3<f32>(1.0), tint, tint_strength) * (1.0 + patches * 0.25);
        color = mix(material_color, image_color, image_share);
        detail_slope = soil.slope * (1.0 - image_share);
        roughness = mix(soil.roughness, 0.95, image_share);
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
        let water_color =
            mix(clear_color, min(image_color * 0.8, vec3<f32>(0.08)), 0.5 * seen_image.a);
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
    output.base_color = vec4<f32>(mix(color, GRID_COLOR, lines), 0.0);
    output.normal = encode_normal(normalize(vec3<f32>(-seen_slope.x, 1.0, -seen_slope.y)));
    output.material = vec4<f32>(roughness, 0.0, 0.0, 0.0);
    output.motion = motion_from(fragment.position.xy, fragment.previous_position);
    return output;
}
