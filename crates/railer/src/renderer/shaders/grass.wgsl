// Dry grass near the camera: tufts of blades, built here from the place of each tuft. Must match
// vegetation_drawer.rs and vegetation/grass.rs.
//
// To be used after common.wgsl, geometry_buffer.wgsl and vegetation_air.wgsl.

const VERTICES_PER_BLADE: u32 = 7u;
// Metres from the camera to which there is grass.
const GRASS_RANGE: f32 = 60.0;
// Metres from the camera within which no tuft is left out.
const DENSE_RANGE: f32 = 10.0;
const LARGEST_HEIGHT: f32 = 0.55;
const TUFT_RADIUS: f32 = 0.2;
const BLADE_WIDTH: f32 = 0.0065;
// A blade out of this many is a stem with an ear.
const BLADES_PER_STEM: u32 = 5u;
const GRASS_TRANSMISSION: f32 = 0.45;

const GREEN_BLADE = vec3<f32>(0.085, 0.12, 0.032);
const DRY_BLADE = vec3<f32>(0.36, 0.285, 0.145);
// Average of the dry grass in ground_materials.rs, in linear light: distant grass melts into it.
const DISTANT_GRASS = vec3<f32>(0.165, 0.147, 0.084);

struct GrassTuft {
    // From the origin of the patch.
    @location(0) position: vec3<f32>,
    // Height, rank and dryness, one byte each, then the number of the patch.
    @location(1) details: u32,
}

struct GrassFragment {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) previous_position: vec3<f32>,
}

fn random_share(seed: u32) -> f32 {
    var bits = seed * 747796405u + 2891336453u;
    bits = ((bits >> ((bits >> 28u) + 4u)) ^ bits) * 277803737u;
    bits = (bits >> 22u) ^ bits;
    return f32(bits >> 8u) / 16777216.0;
}

// Same as `grass_share` in vegetation_drawer.rs.
fn grass_share(view_distance: f32) -> f32 {
    return vegetation.grass_share
        * pow(min(DENSE_RANGE / max(view_distance, 0.1), 1.0), 1.2);
}

@vertex
fn vertex_grass(@builtin(vertex_index) vertex_index: u32, tuft: GrassTuft) -> GrassFragment {
    let foot = origins[tuft.details >> 24u].xyz + tuft.position;
    let view_distance = length(foot);
    let rank = f32((tuft.details >> 8u) & 0xffu) / 255.0;
    let dryness = f32((tuft.details >> 16u) & 0xffu) / 255.0;
    // Tufts sink into the ground before they are left out, so that none appears at once.
    let grown = saturate((grass_share(view_distance) * 1.125 - rank) * 8.0)
        * (1.0 - smoothstep(GRASS_RANGE * 0.7, GRASS_RANGE, view_distance));
    let height = f32(tuft.details & 0xffu) / 255.0 * LARGEST_HEIGHT * grown;

    let blade = vertex_index / VERTICES_PER_BLADE;
    let corner = vertex_index % VERTICES_PER_BLADE;
    let seed = (bitcast<u32>(tuft.position.x) ^ (bitcast<u32>(tuft.position.z) << 7u)) + blade * 131u;
    let is_stem = blade % BLADES_PER_STEM == 0u;
    let angle = random_share(seed) * FULL_TURN;
    let outwards = vec2<f32>(cos(angle), sin(angle));
    let root = outwards * sqrt(random_share(seed + 1u)) * TUFT_RADIUS;
    let blade_height = height * select(0.55 + 0.5 * random_share(seed + 2u), 1.25, is_stem);
    let lean = select(0.25 + 0.75 * random_share(seed + 3u), 0.18, is_stem);

    // Three pairs of corners, then the tip.
    let progress = f32(corner / 2u) / 3.0;
    let side = select(f32(corner % 2u) * 2.0 - 1.0, 0.0, corner == 6u);
    let push = air_push(foot, 0.0, vegetation.gust_travel);
    let previous_push = air_push(foot, vegetation.elapsed, vegetation.previous_gust_travel);
    let phase = angle + dot(foot.xz + vegetation.camera_offset, vec2<f32>(1.9, 2.3));
    let bend = push * (0.55 + 0.2 * sin(vegetation.time * 5.0 + phase));
    let previous_bend = previous_push
        * (0.55 + 0.2 * sin((vegetation.time - vegetation.elapsed) * 5.0 + phase));
    let curve = progress * progress * blade_height;
    let steady = vec3<f32>(
        root.x + outwards.x * lean * curve,
        blade_height * progress * (1.0 - 0.3 * lean * progress),
        root.y + outwards.y * lean * curve,
    );
    // Bent blades also go down, and never reach the ground.
    let bent = limited_bend(bend, curve);
    let previous_bent = limited_bend(previous_bend, curve);

    // Never thinner than a pixel, otherwise it would flicker.
    let pixel_size =
        2.0 * tan(frame.vertical_field_of_view * 0.5) * view_distance / frame.resolution.y;
    let ear = select(1.0, select(0.45, 2.1, corner == 4u || corner == 5u), is_stem);
    let width = max(BLADE_WIDTH * (1.0 - 0.6 * progress) * ear, pixel_size * 0.9);
    let across = normalize(vec3<f32>(foot.z, 0.0, -foot.x) + vec3<f32>(0.0001, 0.0, 0.0));
    let widening = across * side * width * 0.5 * saturate(grown * 4.0);
    let position = foot + steady + widening;

    var color = mix(GREEN_BLADE, DRY_BLADE, saturate(dryness + 0.35 * progress - 0.15));
    color = select(color, DRY_BLADE * 1.1, is_stem);
    // Less light reaches the foot of the tuft.
    color *= (0.45 + 0.6 * progress) * (0.85 + 0.3 * random_share(seed + 4u));
    let melting = smoothstep(GRASS_RANGE * 0.25, GRASS_RANGE * 0.85, view_distance);

    var fragment: GrassFragment;
    fragment.position = frame.jittered_view_projection * vec4<f32>(position + bent, 1.0);
    if grown <= 0.0 {
        fragment.position = vec4<f32>(0.0, 0.0, -1.0, 1.0);
    }
    // Close to that of the ground, so that a meadow is lit as a whole and not blade by blade.
    let lying = vec3<f32>(outwards.x, 0.0, outwards.y) * 0.45 * (1.0 - melting);
    fragment.normal = normalize(vec3<f32>(0.0, 1.0, 0.0) + lying);
    fragment.color = mix(color, DISTANT_GRASS, melting);
    fragment.previous_position =
        (frame.previous_view_projection * vec4<f32>(position + previous_bent, 1.0)).xyw;
    return fragment;
}

fn limited_bend(bend: vec2<f32>, curve: f32) -> vec3<f32> {
    let strength = length(bend);
    let limited = bend / max(strength, 0.0001) * (1.0 - exp(-strength));
    return vec3<f32>(limited.x, -0.35 * dot(limited, limited), limited.y) * curve;
}

@fragment
fn fragment_grass(fragment: GrassFragment) -> GeometryOutput {
    var output: GeometryOutput;
    output.base_color = vec4<f32>(fragment.color, GRASS_TRANSMISSION);
    output.normal = encode_normal(normalize(fragment.normal));
    output.material = vec4<f32>(0.9, 0.0, 0.0, 0.0);
    output.motion = motion_from(fragment.position.xy, fragment.previous_position);
    return output;
}
