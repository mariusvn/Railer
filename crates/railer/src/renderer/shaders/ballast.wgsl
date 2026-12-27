// The ballast bed, the sleepers with their fastenings, and the stones near the camera. Must match
// ballast_drawer.rs. Lengths are in metres, in track axes: x to the left, y up from the top of the
// rails, z forward.
//
// The bed also draws the sleepers, exactly under the real ones: these can sink into it once they are
// too small to be told apart.
//
// To be used after common.wgsl, geometry_buffer.wgsl and ground_materials.wgsl.

const SLEEPER_SPACING: f32 = 0.6;
// Of the top of a sleeper, along the track.
const SLEEPER_WIDTH: f32 = 0.24;
const BLOCK_END: f32 = 1.2;
const RAIL_OFFSET: f32 = 0.7535;
// After this distance, all the patterns along the track start again.
const PATTERN_PERIOD: f32 = 60.0;

// Pixels between two sleepers, across the image, between which the real ones rise out of the bed.
const SLEEPER_FADE_START: f32 = 3.0;
const SLEEPER_FADE_END: f32 = 1.5;
// Metres from the camera beyond which there are none, whatever their size. Same for the next ones.
const SLEEPER_RANGE: f32 = 250.0;
const FASTENING_RANGE: f32 = 35.0;
const STONE_RANGE: f32 = 14.0;
// Between the highest and the lowest point of the ballast texture.
const BALLAST_RELIEF: f32 = 0.07;
const RELIEF_START: f32 = 14.0;
const RELIEF_END: f32 = 32.0;
const RELIEF_STEPS: u32 = 8u;
// No stone this close to the middle of a rail of a switch, which can have a check rail or a blade
// beside it.
const SWITCH_CLEARANCE: f32 = 0.2;

const SURFACE_CONCRETE: u32 = 0u;
const SURFACE_STEEL: u32 = 1u;
const FASTENING_COLOR = vec3<f32>(0.15, 0.085, 0.05);
const PAD_COLOR = vec3<f32>(0.03, 0.03, 0.03);
const RUST_COLOR = vec3<f32>(0.17, 0.10, 0.06);
const DIRT_COLOR = vec3<f32>(0.17, 0.14, 0.105);

// Shares its place with `frame`, which the shadow maps do not use.
@group(0) @binding(0) var<uniform> bed_shadow_projection: mat4x4<f32>;
// Origin of each chunk of track, relative to the camera. w: share of the stones that are shown.
@group(1) @binding(0) var<storage, read> chunk_origins: array<vec4<f32>>;

struct BedVertex {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // To the left of the track, and along it.
    @location(2) track_position: vec2<f32>,
    // Right and left ends of the sleepers, and half of the gap between their two blocks.
    @location(3) sleeper: vec3<f32>,
}

struct BedFragment {
    @builtin(position) position: vec4<f32>,
    @location(0) camera_relative_position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) track_position: vec2<f32>,
    @location(3) sleeper: vec3<f32>,
    @location(4) previous_position: vec3<f32>,
}

// A sleeper, and the slice of ballast around it.
struct Sleeper {
    // From the origin of the chunk.
    @location(5) position: vec3<f32>,
    @location(6) chunk: u32,
    // Quaternion, from track axes to the world.
    @location(7) orientation: vec4<f32>,
    // Right and left ends, middle of the other track of the switch, and distance along the track.
    @location(8) ends: vec4<f32>,
}

struct SleeperVertex {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) surface: u32,
}

struct SleeperFragment {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) track_position: vec2<f32>,
    @location(2) previous_position: vec3<f32>,
    @location(3) @interpolate(flat) surface: u32,
}

struct StoneVertex {
    @location(0) position: vec3<f32>,
    // Of the middle of the stone, x and z, in units of 4 m.
    @location(1) center: vec2<f32>,
    // Order in which the stones disappear, brightness, warmth.
    @location(2) look: vec4<f32>,
}

struct StoneFragment {
    @builtin(position) position: vec4<f32>,
    @location(0) camera_relative_position: vec3<f32>,
    @location(1) previous_position: vec3<f32>,
    @location(2) @interpolate(flat) color: vec3<f32>,
}

fn rotate(orientation: vec4<f32>, vector: vec3<f32>) -> vec3<f32> {
    let twice = 2.0 * cross(orientation.xyz, vector);
    return vector + orientation.w * twice + cross(orientation.xyz, twice);
}

fn place_on_track(sleeper: Sleeper, track_axes_position: vec3<f32>) -> vec3<f32> {
    return chunk_origins[sleeper.chunk].xyz + sleeper.position
        + rotate(sleeper.orientation, track_axes_position);
}

fn previous_position_of(camera_relative_position: vec3<f32>) -> vec3<f32> {
    return (frame.previous_view_projection * vec4<f32>(camera_relative_position, 1.0)).xyw;
}

// Rust from the rails, grease dropped by the trains, and dirt.
fn stained(color: vec3<f32>, track_position: vec2<f32>) -> vec3<f32> {
    let place = vec2<f32>(track_position.x + 4.0, track_position.y);
    let patches = repeated_noise(place, 1.5, u32(PATTERN_PERIOD / 1.5));
    let slow_patches = repeated_noise(place, 6.0, u32(PATTERN_PERIOD / 6.0));
    let from_rail = (abs(track_position.x) - RAIL_OFFSET) / 0.17;
    let rust = exp(-from_rail * from_rail) * (0.25 + 0.35 * patches);
    let from_middle = track_position.x / 0.30;
    let grease = exp(-from_middle * from_middle) * slow_patches * (0.2 + 0.4 * patches);
    let dirt = 0.35 * smoothstep(0.45, 0.8, patches)
        * (1.0 - smoothstep(1.2, 1.7, abs(track_position.x)));
    return mix(mix(color, DIRT_COLOR, dirt), RUST_COLOR, rust) * (1.0 - grease);
}

@vertex
fn vertex_bed(vertex: BedVertex, @builtin(instance_index) chunk: u32) -> BedFragment {
    let position = chunk_origins[chunk].xyz + vertex.position;
    var fragment: BedFragment;
    fragment.position = frame.jittered_view_projection * vec4<f32>(position, 1.0);
    fragment.camera_relative_position = position;
    fragment.normal = vertex.normal;
    fragment.track_position = vertex.track_position;
    fragment.sleeper = vertex.sleeper;
    fragment.previous_position = previous_position_of(position);
    return fragment;
}

@vertex
fn vertex_bed_shadow(
    @location(0) position: vec3<f32>,
    @builtin(instance_index) chunk: u32,
) -> @builtin(position) vec4<f32> {
    let clip_position =
        bed_shadow_projection * vec4<f32>(chunk_origins[chunk].xyz + position, 1.0);
    // Same as in shadows_depth.wgsl.
    return vec4<f32>(clip_position.xy, min(clip_position.z, 1.0), 1.0);
}

// Length covered by the sleepers from 0 to `distance`.
fn covered_length(distance: f32) -> f32 {
    let index = floor(distance / SLEEPER_SPACING);
    let start = 0.5 * (SLEEPER_SPACING - SLEEPER_WIDTH);
    return index * SLEEPER_WIDTH
        + clamp(distance - index * SLEEPER_SPACING - start, 0.0, SLEEPER_WIDTH);
}

// Share of the pixel between `low` and `high`.
fn range_share(position: f32, pixel_size: f32, low: f32, high: f32) -> f32 {
    let half_pixel = 0.5 * pixel_size;
    return saturate(
        (min(high, position + half_pixel) - max(low, position - half_pixel)) / pixel_size,
    );
}

// Exact average over the pixel, so that sleepers fade into an even colour instead of flickering.
fn sleeper_share(track_position: vec2<f32>, pixel_size: vec2<f32>, sleeper: vec3<f32>) -> f32 {
    let half_pixel = 0.5 * pixel_size.y;
    let along = (covered_length(track_position.y + half_pixel)
        - covered_length(track_position.y - half_pixel)) / pixel_size.y;
    let across = range_share(track_position.x, pixel_size.x, sleeper.x, sleeper.y)
        - range_share(track_position.x, pixel_size.x, -sleeper.z, sleeper.z);
    return saturate(along * across);
}

// Where the view meets the relief of the ballast, from the place where it meets the bed. The bed is
// at half of the relief. `to_camera` is towards x, along the track and up.
fn relief_offset(place: SurfacePlace, variation: Variation, to_camera: vec3<f32>) -> vec2<f32> {
    let scale = 1.0 / material_sizes[BALLAST].x;
    let copy_offset =
        select(variation.first_offset, variation.second_offset, variation.second_share > 0.5);
    let shift = to_camera.xy / max(to_camera.z, 0.3) * BALLAST_RELIEF;
    var above = 0.0;
    var level = 1.0;
    for (var step = 0u; step < RELIEF_STEPS; step++) {
        let next_level = 1.0 - f32(step) / f32(RELIEF_STEPS);
        let uv = (place.position + shift * (next_level - 0.5)) * scale + copy_offset;
        let height = textureSampleGrad(
            material_colors,
            material_sampler,
            uv,
            BALLAST,
            place.change_x * scale * frame.resolution_share,
            place.change_y * scale * frame.resolution_share,
        ).a;
        let below = height - next_level;
        if below >= 0.0 {
            level = mix(level, next_level, above / max(above + below, 0.0001));
            return shift * (level - 0.5);
        }
        above = -below;
        level = next_level;
    }
    return shift * (level - 0.5);
}

@fragment
fn fragment_bed(fragment: BedFragment) -> GeometryOutput {
    let position_change_x = dpdx(fragment.camera_relative_position);
    let position_change_y = dpdy(fragment.camera_relative_position);
    var place = SurfacePlace(
        fragment.track_position,
        dpdx(fragment.track_position),
        dpdy(fragment.track_position),
    );
    let pixel_size = max(abs(place.change_x) + abs(place.change_y), vec2<f32>(0.001));
    let normal = normalize(fragment.normal);
    // Directions in which the track position grows.
    let area = place.change_x.x * place.change_y.y - place.change_x.y * place.change_y.x;
    let turn = select(-1.0, 1.0, area >= 0.0);
    let leftward = normalize(turn
        * (position_change_x * place.change_y.y - position_change_y * place.change_x.y));
    let forward = normalize(turn
        * (position_change_y * place.change_x.x - position_change_x * place.change_y.x));

    let noise = repeated_noise(
        vec2<f32>(place.position.x + 4.0, place.position.y),
        3.0,
        u32(PATTERN_PERIOD / 3.0),
    );
    let variation = variation_from(noise);
    let view_distance = length(fragment.camera_relative_position);
    let relief_share = 1.0 - smoothstep(RELIEF_START, RELIEF_END, view_distance);
    if relief_share > 0.0 {
        let to_camera = -fragment.camera_relative_position / max(view_distance, 0.001);
        let tangent_to_camera =
            vec3<f32>(dot(to_camera, leftward), dot(to_camera, forward), dot(to_camera, normal));
        place.position += relief_share * relief_offset(place, variation, tangent_to_camera);
    }
    var surface = sample_material(BALLAST, place, variation);
    let sleepers = sleeper_share(fragment.track_position, pixel_size, fragment.sleeper);
    if sleepers > 0.0 {
        let concrete = sample_copy(CONCRETE_SLEEPER, place, vec2<f32>(0.0));
        surface = mix_samples(surface, concrete, sleepers);
    }

    var output: GeometryOutput;
    output.base_color = vec4<f32>(stained(surface.color, fragment.track_position), 0.0);
    output.normal = encode_normal(
        normalize(normal - leftward * surface.slope.x - forward * surface.slope.y),
    );
    output.material = vec4<f32>(surface.roughness, 0.0, 0.0, f32(FLAG_NO_PUDDLE) / 255.0);
    output.motion = motion_from(fragment.position.xy, fragment.previous_position);
    return output;
}

@vertex
fn vertex_sleeper(vertex: SleeperVertex, sleeper: Sleeper) -> SleeperFragment {
    let middle = place_on_track(sleeper, vec3<f32>(0.0));
    let distance = max(length(middle), 0.01);
    var position = vertex.position;
    var sinking = 0.0;
    if vertex.surface == SURFACE_CONCRETE {
        // In a switch, the two blocks become a single long one.
        let growth = vec2<f32>(sleeper.ends.x + BLOCK_END, sleeper.ends.y - BLOCK_END);
        if any(abs(growth) > vec2<f32>(0.01)) {
            if abs(position.x) > 0.9 {
                position.x += select(growth.x, growth.y, position.x > 0.0);
            } else if abs(position.x) < 0.4 {
                position.x = 0.0;
            }
        }
        let forward = rotate(sleeper.orientation, vec3<f32>(0.0, 0.0, 1.0));
        let seen_from_ahead = dot(forward, middle) / distance;
        let pixels_per_metre =
            frame.resolution.y / (2.0 * tan(frame.vertical_field_of_view * 0.5) * distance);
        let spacing_in_pixels = SLEEPER_SPACING * pixels_per_metre
            * sqrt(max(1.0 - seen_from_ahead * seen_from_ahead, 0.0));
        sinking = max(
            1.0 - smoothstep(SLEEPER_FADE_END, SLEEPER_FADE_START, spacing_in_pixels),
            smoothstep(SLEEPER_RANGE * 0.7, SLEEPER_RANGE, distance),
        ) * 0.05;
    } else {
        sinking = smoothstep(FASTENING_RANGE * 0.6, FASTENING_RANGE, distance) * 0.09;
    }
    position.y -= sinking;

    let camera_relative_position = place_on_track(sleeper, position);
    var fragment: SleeperFragment;
    fragment.position = frame.jittered_view_projection * vec4<f32>(camera_relative_position, 1.0);
    fragment.normal = rotate(sleeper.orientation, vertex.normal);
    // The sides of a sleeper continue the texture of its top.
    fragment.track_position =
        vec2<f32>(position.x, sleeper.ends.w + position.z + position.y * vertex.normal.z);
    fragment.previous_position = previous_position_of(camera_relative_position);
    fragment.surface = vertex.surface;
    return fragment;
}

@fragment
fn fragment_sleeper(fragment: SleeperFragment) -> GeometryOutput {
    let place = SurfacePlace(
        fragment.track_position,
        dpdx(fragment.track_position),
        dpdy(fragment.track_position),
    );
    var color = select(PAD_COLOR, FASTENING_COLOR, fragment.surface == SURFACE_STEEL);
    var roughness = 0.8;
    if fragment.surface == SURFACE_CONCRETE {
        let concrete = sample_copy(CONCRETE_SLEEPER, place, vec2<f32>(0.0));
        color = concrete.color;
        roughness = concrete.roughness;
    }

    var output: GeometryOutput;
    output.base_color = vec4<f32>(stained(color, fragment.track_position), 0.0);
    output.normal = encode_normal(normalize(fragment.normal));
    output.material = vec4<f32>(roughness, 0.0, 0.0, f32(FLAG_NO_PUDDLE) / 255.0);
    output.motion = motion_from(fragment.position.xy, fragment.previous_position);
    return output;
}

// In a switch, a stone must also avoid the long sleepers and the other track, whose own stones cover
// the other side of the line halfway between both.
fn is_stone_kept(center: vec2<f32>, sleeper: Sleeper) -> bool {
    let other_offset = sleeper.ends.z;
    if abs(other_offset) > 4.0 {
        return true;
    }
    let from_other = center.x - other_offset;
    let is_on_long_sleeper = abs(center.y) < 0.18
        && center.x > sleeper.ends.x - 0.03
        && center.x < sleeper.ends.y + 0.03;
    let from_rails = min(abs(abs(center.x) - RAIL_OFFSET), abs(abs(from_other) - RAIL_OFFSET));
    return !is_on_long_sleeper
        && from_rails > SWITCH_CLEARANCE
        && abs(center.x) < abs(from_other);
}

@vertex
fn vertex_stone(vertex: StoneVertex, sleeper: Sleeper) -> StoneFragment {
    let center = vertex.center * 4.0;
    let center_place = place_on_track(sleeper, vec3<f32>(center.x, -0.2, center.y));
    let distance = length(center_place);
    let shown_share = chunk_origins[sleeper.chunk].w
        * (1.0 - smoothstep(STONE_RANGE * 0.45, STONE_RANGE, distance));
    // A stone sinks into the bed, whose texture shows the same ones, rather than vanishing at once.
    let visibility = saturate((shown_share * 1.15 - vertex.look.x) * 8.0);

    var fragment: StoneFragment;
    // All the corners at the same point: nothing is drawn.
    fragment.position = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    if visibility <= 0.0 || !is_stone_kept(center, sleeper) {
        return fragment;
    }
    let sunk_position = vertex.position - vec3<f32>(0.0, (1.0 - visibility) * 0.07, 0.0);
    let position = place_on_track(sleeper, sunk_position);
    fragment.position = frame.jittered_view_projection * vec4<f32>(position, 1.0);
    fragment.camera_relative_position = position;
    fragment.previous_position = previous_position_of(position);
    let tone = mix(vec3<f32>(0.94, 1.0, 1.07), vec3<f32>(1.12, 1.0, 0.86), vertex.look.z);
    // Brighter than the average of the texture, which includes the hollows between the stones.
    let color = average_color(BALLAST) * tone * (0.75 + 0.95 * vertex.look.y * vertex.look.y);
    fragment.color = stained(color, vec2<f32>(center.x, sleeper.ends.w + center.y));
    return fragment;
}

@fragment
fn fragment_stone(fragment: StoneFragment) -> GeometryOutput {
    // Broken rock has flat sides.
    let side = cross(
        dpdx(fragment.camera_relative_position),
        dpdy(fragment.camera_relative_position),
    );
    let faces_away = dot(side, fragment.camera_relative_position) > 0.0;
    let normal = normalize(select(side, -side, faces_away) + vec3<f32>(0.0, 1e-9, 0.0));

    var output: GeometryOutput;
    output.base_color = vec4<f32>(fragment.color, 0.0);
    output.normal = encode_normal(normal);
    output.material = vec4<f32>(0.9, 0.0, 0.0, f32(FLAG_NO_PUDDLE) / 255.0);
    output.motion = motion_from(fragment.position.xy, fragment.previous_position);
    return output;
}
