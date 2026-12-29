// Textures of the ground and of the track, and how they are read without visible repetition. The
// layers must match ground_materials.rs.

const BALLAST: u32 = 0u;
const CONCRETE_SLEEPER: u32 = 1u;
const RAIL: u32 = 2u;
const DRY_GRASS: u32 = 3u;
const GARRIGUE_SOIL: u32 = 4u;
const LIMESTONE: u32 = 5u;
const SAND: u32 = 6u;
const SALT_MARSH: u32 = 7u;
const FIELD_SOIL: u32 = 8u;
const GRAVEL_PATH: u32 = 9u;
const ASPHALT: u32 = 10u;
const OLD_ASPHALT: u32 = 11u;
const CONCRETE_SLABS: u32 = 12u;
const PAVING_STONES: u32 = 13u;
const WATER_RIPPLES: u32 = 14u;
// Only given by the ground of the fields: see `TileTextures::ground_materials`.
const PLOUGHED_SOIL: u32 = 15u;
const CROP_ROWS: u32 = 16u;
const MEADOW: u32 = 17u;
const WITHERED_GRASS: u32 = 18u;
const GREEN_GRASS: u32 = 19u;
const LEAF_LITTER: u32 = 20u;
const PINE_LITTER: u32 = 21u;
const STONY_SOIL: u32 = 22u;
const MATERIAL_COUNT: u32 = 23u;

// Linear colour, and height from 0 to 1 in the alpha.
@group(2) @binding(0) var material_colors: texture_2d_array<f32>;
// Normal towards +u and +v from 0 to 1, then the roughness.
@group(2) @binding(1) var material_surfaces: texture_2d_array<f32>;
@group(2) @binding(2) var material_sampler: sampler;
// Metres that the texture covers, then metres between its lowest and its highest points.
@group(2) @binding(3) var<uniform> material_sizes: array<vec4<f32>, MATERIAL_COUNT>;

struct MaterialSample {
    color: vec3<f32>,
    height: f32,
    // Rise per metre towards +u and +v.
    slope: vec2<f32>,
    roughness: f32,
}

// A place on a surface, in metres, with its change from one pixel to the next.
struct SurfacePlace {
    position: vec2<f32>,
    change_x: vec2<f32>,
    change_y: vec2<f32>,
}

// Two copies of the texture, each moved at random, and the share of the second one.
struct Variation {
    first_offset: vec2<f32>,
    second_offset: vec2<f32>,
    second_share: f32,
}

fn random_value(cell: vec2<u32>) -> f32 {
    var bits = (cell.x * 1597334677u) ^ (cell.y * 3812015801u);
    bits = (bits ^ (bits >> 15u)) * 2246822519u;
    bits = bits ^ (bits >> 13u);
    return f32(bits >> 8u) / 16777215.0;
}

// Smooth noise from 0 to 1, which starts again after `cell_count` cells.
fn repeated_noise(place: vec2<f32>, cell_size: f32, cell_count: u32) -> f32 {
    let position = max(place, vec2<f32>(0.0)) / cell_size;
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

// A slow noise is cut into bands. Each band shows the texture at another place, and two neighbours
// are mixed along their border. Idea: Quilez, 2015.
fn variation_from(noise: f32) -> Variation {
    let band = noise * 10.0;
    let first = u32(band);
    return Variation(
        band_offset(first),
        band_offset(first + 1u),
        smoothstep(0.3, 0.7, fract(band)),
    );
}

fn band_offset(band: u32) -> vec2<f32> {
    return vec2<f32>(random_value(vec2<u32>(band, 7u)), random_value(vec2<u32>(band, 19u)));
}

fn sample_copy(material: u32, place: SurfacePlace, offset: vec2<f32>) -> MaterialSample {
    let scale = 1.0 / material_sizes[material].x;
    let uv = place.position * scale + offset;
    let change_x = place.change_x * scale * frame.resolution_share;
    let change_y = place.change_y * scale * frame.resolution_share;
    let color =
        textureSampleGrad(material_colors, material_sampler, uv, material, change_x, change_y);
    let surface =
        textureSampleGrad(material_surfaces, material_sampler, uv, material, change_x, change_y);
    // The middle of the 256 values is between two of them.
    let tilt = (surface.xy * 255.0 - 128.0) / 127.0;
    let up = sqrt(max(1.0 - dot(tilt, tilt), 0.05));
    return MaterialSample(color.rgb, color.a, -tilt / up, surface.z);
}

fn mix_samples(first: MaterialSample, second: MaterialSample, share: f32) -> MaterialSample {
    return MaterialSample(
        mix(first.color, second.color, share),
        mix(first.height, second.height, share),
        mix(first.slope, second.slope, share),
        mix(first.roughness, second.roughness, share),
    );
}

// The higher of two materials covers the other one, as gravel comes out of the dust.
fn share_by_height(first_height: f32, second_height: f32, second_share: f32) -> f32 {
    let first_top = first_height + 1.0 - second_share;
    let second_top = second_height + second_share;
    let hidden = max(first_top, second_top) - 0.25;
    let first_part = max(first_top - hidden, 0.0) * (1.0 - second_share);
    let second_part = max(second_top - hidden, 0.0) * second_share;
    return second_part / max(first_part + second_part, 0.0001);
}

fn sample_material(material: u32, place: SurfacePlace, variation: Variation) -> MaterialSample {
    if variation.second_share <= 0.0 {
        return sample_copy(material, place, variation.first_offset);
    }
    if variation.second_share >= 1.0 {
        return sample_copy(material, place, variation.second_offset);
    }
    let first = sample_copy(material, place, variation.first_offset);
    let second = sample_copy(material, place, variation.second_offset);
    let share = share_by_height(first.height, second.height, variation.second_share);
    return mix_samples(first, second, share);
}

// From the smallest level, which is a single texel.
fn average_color(material: u32) -> vec3<f32> {
    return textureSampleLevel(material_colors, material_sampler, vec2<f32>(0.5), material, 16.0).rgb;
}
