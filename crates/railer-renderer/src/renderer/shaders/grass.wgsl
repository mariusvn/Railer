// Grass, in four levels: tufts, pairs of tufts, squares of one metre and of two metres. Must match
// grass_drawer.rs, vegetation/grass.rs and vegetation/grass_shapes.rs.
//
// Each tuft has its own distance at which it grows out of the ground, which only depends on its rank.
// The coarser levels go on under the finer ones, so nothing is ever replaced by something else.
//
// To be used after common.wgsl, geometry_buffer.wgsl, detail_focus.wgsl and vegetation_air.wgsl.

const TUFTS_PER_PATCH: u32 = 1225u;
// Metres, on each side, for the finest level.
const FINEST_PATCH_SIZE: f32 = 7.8125;
const SHAPES_PER_LEVEL: u32 = 4u;
const MOST_BLADES: u32 = 28u;
const LARGEST_HEIGHT: f32 = 0.95;
const GRASS_TRANSMISSION: f32 = 0.45;
// Between these distances, given by the detail focus, grass takes the look of the ground seen from far
// away.
const MELTING_START: f32 = 15.0;
const MELTING_END: f32 = 160.0;
// Metres from the camera to which the wake of a train is worth its cost.
const WAKE_RANGE: f32 = 70.0;

const GREEN_BLADE = vec3<f32>(0.075, 0.115, 0.03);
const DRY_BLADE = vec3<f32>(0.34, 0.27, 0.14);
// Spots of a few metres where grass is more russet, or more grey.
const RUSSET_TONE = vec3<f32>(1.16, 0.97, 0.78);
const GREY_TONE = vec3<f32>(0.88, 1.0, 1.1);
// Poppy, mustard, wild carrot and mallow. In the order of `Flower` in vegetation/grass.rs.
const FLOWER_COLORS = array<vec3<f32>, 4>(
    vec3<f32>(0.42, 0.018, 0.008),
    vec3<f32>(0.5, 0.34, 0.015),
    vec3<f32>(0.42, 0.41, 0.34),
    vec3<f32>(0.24, 0.085, 0.27),
);
// Metres: half the height of a flower, and its width.
const FLOWER_REACH: f32 = 0.022;
const FLOWER_WIDTH: f32 = 0.034;

struct GrassBlade {
    root: vec2<f32>,
    // How far its tip goes to the side, as a share of its height.
    lean: vec2<f32>,
    height: f32,
    width: f32,
    threshold: f32,
    // 1 for a stem with an ear.
    stem: f32,
}

@group(1) @binding(2) var<storage, read> blades: array<GrassBlade>;

struct GrassFragment {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    // How much light goes through, in the fourth channel.
    @location(1) color: vec4<f32>,
    @location(2) previous_position: vec3<f32>,
}

// How much of a blade is out of the ground, from 0 to 1.
fn grown_share(detail_metres: f32, rank: f32, threshold: f32, level: vec4<f32>) -> f32 {
    // Same as `level_share` in grass_drawer.rs.
    let thinned = min(level.x / max(detail_metres, 0.1), 1.0);
    let share = thinned * saturate((level.y - detail_metres) / (level.y * 0.35));
    var grown = saturate((share * 1.25 - rank) * 4.0);
    if level.z > 0.0 {
        let start = level.z * (0.6 + 0.4 * rank);
        grown *= saturate((detail_metres - start) / (level.z * 0.3));
    }
    return saturate(grown * 1.6 - 0.6 * threshold);
}

fn grass_push(foot: vec3<f32>, seconds_ago: f32, travel: vec2<f32>, view_distance: f32) -> vec2<f32> {
    let gust = gust_strength(foot.xz + vegetation.camera_offset - travel);
    var push = vegetation.wind * gust;
    if view_distance < WAKE_RANGE {
        push += wake_push(foot, seconds_ago)
            * (1.0 - smoothstep(WAKE_RANGE * 0.6, WAKE_RANGE, view_distance));
    }
    return push;
}

// From -1 to 1, the same at every visit of the place.
fn tone_at(foot: vec2<f32>) -> f32 {
    let place = (foot + vegetation.camera_offset) * (FULL_TURN / GUST_PERIOD);
    return 0.45 * sin(dot(place, vec2<f32>(61.0, 37.0)))
        + 0.3 * sin(dot(place, vec2<f32>(-83.0, 109.0)) + 1.7)
        + 0.25 * sin(dot(place, vec2<f32>(211.0, -157.0)) + 0.6);
}

// Of a place along the blade, from its root. `lean` is already turned.
fn blade_point(
    lean: vec2<f32>,
    height: f32,
    progress: f32,
    push: vec2<f32>,
    time: f32,
    phase: f32,
) -> vec3<f32> {
    let curve = progress * progress * height;
    let bend = push * (0.55 + 0.2 * sin(time * 5.0 + phase));
    let strength = length(bend);
    let limited = bend / max(strength, 0.0001) * (1.0 - exp(-strength));
    let sideways = (lean + limited) * curve;
    // The more it leans, the lower its tip.
    let lowering = 0.4 * dot(lean, lean) / (0.6 + dot(lean, lean)) + 0.35 * dot(limited, limited);
    return vec3<f32>(
        sideways.x,
        height * progress * (1.0 - min(lowering, 0.75) * progress),
        sideways.y,
    );
}

fn luminance_of(color: vec3<f32>) -> f32 {
    return dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
}

@vertex
fn vertex_grass(
    @builtin(vertex_index) vertex_index: u32,
    @builtin(instance_index) instance_index: u32,
    @location(0) instance: vec4<u32>,
) -> GrassFragment {
    let origin = origins[instance_index / TUFTS_PER_PATCH];
    let level_index = u32(origin.w + 0.5);
    let level = vegetation.grass_levels[level_index];
    let patch_size = FINEST_PATCH_SIZE * f32(1u << level_index);
    let steps = vec2<f32>(f32(instance.x & 0xffffu), f32(instance.x >> 16u));
    let horizontal = (steps + 0.5) / 65536.0 * patch_size;
    let foot = origin.xyz
        + vec3<f32>(horizontal.x, f32(instance.y & 0xffffu) / 256.0, horizontal.y);
    let ground_slope = unpack4x8snorm(instance.y).zw * 2.0;
    let tuft = unpack4x8unorm(instance.z);
    let shape = (instance.z >> 24u) & 3u;
    let heading = f32(instance.z >> 26u) / 64.0 * FULL_TURN;
    let tint_root = unpack4x8unorm(instance.w).rgb;
    let tint = tint_root * tint_root;

    let segments = u32(level.w + 0.5);
    let vertices_per_blade = 2u * segments + 1u;
    let corner = vertex_index % vertices_per_blade;
    let blade = blades[(level_index * SHAPES_PER_LEVEL + shape) * MOST_BLADES
        + vertex_index / vertices_per_blade];
    let row = corner / 2u;
    let is_tip = row == segments;
    let is_stem = blade.stem > 0.5;
    let turn = mat2x2<f32>(cos(heading), sin(heading), -sin(heading), cos(heading));
    let root = turn * blade.root;
    let lean = turn * blade.lean;

    let full_height = tuft.x * LARGEST_HEIGHT * blade.height * vegetation.meadow.y;
    let flower = instance.w >> 24u;
    // Each one has its own season.
    let blooming = fract(f32(instance.z >> 26u) * 0.618 + tuft.y * 7.0 + blade.threshold * 3.0);
    let has_flower = is_stem && flower > 0u && blooming < vegetation.meadow.z;

    // The ear of a stem, or its flower, is in its last part.
    var progress = f32(row) / f32(segments);
    // The coarser levels have no point to spare for the stem of a flower: nobody sees it from there.
    let has_stalk = segments > 2u;
    if has_flower && (row > 0u || !has_stalk) {
        progress = 1.0 - min(f32(segments - row) * FLOWER_REACH / max(full_height, 0.05), 0.5);
    } else if is_stem && row > 0u {
        progress = 1.0 - (1.0 - progress) * 0.39;
    }
    var profile = 1.0 - 0.35 * progress;
    if is_stem {
        profile = select(0.5, 2.3, row + 1u == segments && row > 0u);
    }
    let side = select(f32(corner % 2u) * 2.0 - 1.0, 0.0, is_tip);

    // Now, then in the previous image: where it was, and how much it had grown.
    let view_distance = length(foot);
    let detail_metres = detail_distance(foot, vegetation.detail_metric);
    let previous_detail_metres =
        detail_distance(foot + vegetation.camera_movement, vegetation.detail_metric);
    let grown = grown_share(detail_metres, tuft.y, blade.threshold, level);
    let previous_grown = grown_share(previous_detail_metres, tuft.y, blade.threshold, level);
    let push = grass_push(foot, 0.0, vegetation.gust_travel, view_distance);
    let previous_push =
        grass_push(foot, vegetation.elapsed, vegetation.previous_gust_travel, view_distance);
    let phase = blade.threshold * FULL_TURN
        + dot(foot.xz + vegetation.camera_offset, vec2<f32>(1.9, 2.3));
    let point =
        blade_point(lean, full_height * grown, progress, push, vegetation.time, phase);
    let previous_point = blade_point(
        lean,
        full_height * previous_grown,
        progress,
        previous_push,
        vegetation.time - vegetation.elapsed,
        phase,
    );

    // Wider where there are fewer of them, and never thinner than a pixel. They mostly face the
    // camera, but not all in the same way.
    let pixel_size =
        2.0 * tan(frame.vertical_field_of_view * 0.5) * view_distance / frame.resolution.y;
    var own_width = blade.width * profile;
    let is_petal = has_flower && (row + 1u >= segments || !has_stalk);
    if has_flower && row + 1u == segments {
        own_width = FLOWER_WIDTH;
    }
    let width = max(own_width * (1.0 + detail_metres / 18.0), pixel_size * 1.1);
    let towards_side = normalize(vec3<f32>(foot.z + 0.0001, 0.0, -foot.x));
    let own_side = normalize(vec3<f32>(-lean.y + 0.0001, 0.0, lean.x));
    let across = normalize(
        towards_side + own_side * select(-0.7, 0.7, dot(own_side, towards_side) >= 0.0),
    );
    // Distant ground is drawn with fewer samples: the roots go down to it.
    let buried = select(0.0, 0.02 + 0.13 * smoothstep(60.0, 220.0, view_distance), row == 0u);
    let steady = foot
        + vec3<f32>(root.x, dot(root, ground_slope) - buried, root.y)
        + across * (side * width * 0.5 * saturate(grown * 4.0));

    let melting = smoothstep(MELTING_START, MELTING_END, detail_metres);
    let hue = saturate(tuft.z + vegetation.meadow.x + 0.3 * progress - 0.12 + (blade.threshold - 0.5) * 0.35);
    // Ears are the first to dry.
    var own_color = mix(GREEN_BLADE, DRY_BLADE, saturate(hue + 0.3 * blade.stem));
    // As bright as the ground around, then of the same colour.
    let brightness = clamp(luminance_of(tint) / luminance_of(own_color), 0.5, 1.8);
    own_color *= mix(1.0, brightness, 0.6);
    var color = mix(own_color, tint, mix(0.25, 1.0, melting));
    let tone = tone_at(foot.xz);
    color *= mix(vec3<f32>(1.0), select(GREY_TONE, RUSSET_TONE, tone > 0.0), abs(tone));
    // Bent blades show their paler side: the gusts run over the meadow.
    color *= 1.0 + 0.3 * saturate(length(push)) * progress;
    // Less light reaches the foot of the tuft.
    let shade = (0.45 + 0.65 * progress) * (0.85 + 0.3 * blade.threshold);
    color *= mix(shade, 1.0, melting);
    if is_petal {
        // From afar, the meadow keeps some of it.
        let petals = FLOWER_COLORS[min(flower, 4u) - 1u] * (0.8 + 0.4 * blade.threshold);
        color = mix(petals, color, 0.6 * melting);
    }

    var fragment: GrassFragment;
    fragment.position = frame.jittered_view_projection * vec4<f32>(steady + point, 1.0);
    if grown <= 0.0 {
        fragment.position = vec4<f32>(0.0, 0.0, -1.0, 1.0);
    }
    // Close to that of the ground, so that a meadow is lit as a whole and not blade by blade.
    let ground_normal = vec3<f32>(-ground_slope.x, 1.0, -ground_slope.y);
    let tilt = lean * 0.45 * (1.0 - melting);
    // Each blade is round.
    let roundness = across * (side * 0.4 * (1.0 - melting));
    fragment.normal = normalize(ground_normal + vec3<f32>(tilt.x, 0.0, tilt.y) + roundness);
    fragment.color = vec4<f32>(color, GRASS_TRANSMISSION * (1.0 - melting));
    fragment.previous_position =
        (frame.previous_view_projection * vec4<f32>(steady + previous_point, 1.0)).xyw;
    return fragment;
}

@fragment
fn fragment_grass(fragment: GrassFragment) -> GeometryOutput {
    var output: GeometryOutput;
    output.base_color = fragment.color;
    output.normal = encode_normal(normalize(fragment.normal));
    output.material = vec4<f32>(0.95, 0.0, 0.0, 0.0);
    output.motion = motion_from(fragment.position.xy, fragment.previous_position);
    return output;
}
