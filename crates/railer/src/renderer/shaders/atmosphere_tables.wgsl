// Computes the tables read by atmosphere.wgsl, one entry point per table, in the order below.

@group(0) @binding(0) var<uniform> atmosphere: AtmosphereUniforms;
@group(0) @binding(1) var table_sampler: sampler;
@group(0) @binding(2) var transmittance_table: texture_2d<f32>;
@group(0) @binding(3) var multiple_scattering_table: texture_2d<f32>;
@group(0) @binding(4) var sky_view_table: texture_2d<f32>;
@group(0) @binding(5) var transmittance_output: texture_storage_2d<rgba16float, write>;
@group(0) @binding(6) var multiple_scattering_output: texture_storage_2d<rgba16float, write>;
@group(0) @binding(7) var sky_view_output: texture_storage_2d<rgba16float, write>;
@group(0) @binding(8) var reflection_output: texture_storage_3d<rgba16float, write>;
@group(0) @binding(9) var<storage, read_write> light_output: AtmosphereLight;

const MULTIPLE_SCATTERING_TABLE_SIZE = vec2<f32>(32.0, 32.0);

const TRANSMITTANCE_STEPS: u32 = 40u;
const MULTIPLE_SCATTERING_STEPS: u32 = 20u;
const MULTIPLE_SCATTERING_DIRECTIONS_PER_SIDE: u32 = 8u;
const SKY_VIEW_STEPS: u32 = 32u;
const REFLECTION_SAMPLES: u32 = 128u;
const LIGHT_ROWS: u32 = 64u;
const LIGHT_COLUMNS: u32 = 64u;

// Share of the light that a ray still gains over a step, for a medium that does not change along it.
fn absorbed_step(step_transmittance: vec3<f32>, extinction: vec3<f32>) -> vec3<f32> {
    return (1.0 - step_transmittance) / max(extinction, vec3<f32>(1e-7));
}

@compute @workgroup_size(8, 8)
fn compute_transmittance(@builtin(global_invocation_id) texel: vec3<u32>) {
    let position = vec2<f32>(texel.xy) / (TRANSMITTANCE_TABLE_SIZE - 1.0);
    let longest_horizon_squared = squared_horizon_distance(ATMOSPHERE_HEIGHT);
    let horizon = position.y * sqrt(longest_horizon_squared);
    let radius = sqrt(horizon * horizon + PLANET_RADIUS * PLANET_RADIUS);
    let height = horizon * horizon / (radius + PLANET_RADIUS);
    let shortest = ATMOSPHERE_HEIGHT - height;
    let longest = horizon + sqrt(longest_horizon_squared);
    let distance = shortest + position.x * (longest - shortest);
    var zenith_cosine = 1.0;
    if distance > 0.0 {
        zenith_cosine = clamp(
            (longest_horizon_squared - horizon * horizon - distance * distance)
                / (2.0 * radius * distance),
            -1.0,
            1.0,
        );
    }

    let step_length = distance / f32(TRANSMITTANCE_STEPS);
    var optical_depth = vec3<f32>(0.0);
    for (var step_index = 0u; step_index < TRANSMITTANCE_STEPS; step_index++) {
        let step_distance = (f32(step_index) + 0.5) * step_length;
        let step_height = height_along_ray(height, zenith_cosine, step_distance);
        optical_depth += medium_at(step_height).extinction * step_length;
    }
    textureStore(transmittance_output, texel.xy, vec4<f32>(exp(-optical_depth), 1.0));
}

// Light scattered at least twice, per unit of sunlight above the atmosphere. Higher orders are the
// terms of a geometric series.
@compute @workgroup_size(8, 8)
fn compute_multiple_scattering(@builtin(global_invocation_id) texel: vec3<u32>) {
    let position = vec2<f32>(texel.xy) / (MULTIPLE_SCATTERING_TABLE_SIZE - 1.0);
    let sun_cosine = position.x * 2.0 - 1.0;
    let sun_sine = sqrt(max(1.0 - sun_cosine * sun_cosine, 0.0));
    // The limits of the atmosphere themselves have no ray to follow.
    let height = clamp(position.y * position.y * ATMOSPHERE_HEIGHT, 0.001, ATMOSPHERE_HEIGHT - 0.01);
    let start_radius = PLANET_RADIUS + height;

    var second_order = vec3<f32>(0.0);
    var next_order_share = vec3<f32>(0.0);
    let directions_per_side = MULTIPLE_SCATTERING_DIRECTIONS_PER_SIDE;
    for (var index = 0u; index < directions_per_side * directions_per_side; index++) {
        let row = f32(index / directions_per_side) + 0.5;
        let column = f32(index % directions_per_side) + 0.5;
        let zenith_cosine = 1.0 - 2.0 * row / f32(directions_per_side);
        let zenith_sine = sqrt(1.0 - zenith_cosine * zenith_cosine);
        let azimuth = 2.0 * PI * column / f32(directions_per_side);
        let ray_sun_cosine = zenith_cosine * sun_cosine + zenith_sine * cos(azimuth) * sun_sine;

        let horizon_cosine = -sqrt(squared_horizon_distance(height)) / start_radius;
        let hits_ground = zenith_cosine < horizon_cosine;
        let ray_length = select(
            distance_to_space(height, zenith_cosine),
            distance_to_ground(height, zenith_cosine),
            hits_ground,
        );
        let step_length = ray_length / f32(MULTIPLE_SCATTERING_STEPS);
        var transmittance = vec3<f32>(1.0);
        for (var step_index = 0u; step_index < MULTIPLE_SCATTERING_STEPS; step_index++) {
            let distance = (f32(step_index) + 0.5) * step_length;
            let step_height = height_along_ray(height, zenith_cosine, distance);
            let step_sun_cosine = (start_radius * sun_cosine + distance * ray_sun_cosine)
                / (PLANET_RADIUS + step_height);
            let medium = medium_at(step_height);
            let scattering = medium.air_scattering + medium.aerosol_scattering;
            let step_transmittance = exp(-medium.extinction * step_length);
            let gain = transmittance * scattering
                * absorbed_step(step_transmittance, medium.extinction);
            second_order += gain * transmittance_to_sun(step_height, step_sun_cosine) / (4.0 * PI);
            next_order_share += gain;
            transmittance *= step_transmittance;
        }
        if hits_ground {
            let ground_sun_cosine = (start_radius * sun_cosine + ray_length * ray_sun_cosine)
                / PLANET_RADIUS;
            second_order += transmittance * transmittance_to_sun(0.0, ground_sun_cosine)
                * max(ground_sun_cosine, 0.0) * atmosphere.ground_albedo.rgb / PI;
        }
    }
    let direction_count = f32(directions_per_side * directions_per_side);
    let scattered = second_order / direction_count
        / (1.0 - min(next_order_share / direction_count, vec3<f32>(0.99)));
    textureStore(
        multiple_scattering_output,
        texel.xy,
        vec4<f32>(scattered * TABLE_SUN_ILLUMINANCE, 1.0),
    );
}

// Per unit of sunlight above the atmosphere, and per steradian.
fn multiple_scattering(height: f32, sun_cosine: f32) -> vec3<f32> {
    let position = saturate(vec2<f32>(sun_cosine * 0.5 + 0.5, sqrt(max(height, 0.0) / ATMOSPHERE_HEIGHT)));
    let coordinates = to_texel_centers(position, MULTIPLE_SCATTERING_TABLE_SIZE);
    return textureSampleLevel(multiple_scattering_table, table_sampler, coordinates, 0.0).rgb
        / TABLE_SUN_ILLUMINANCE;
}

// Per unit of sunlight above the atmosphere.
fn march_sky(direction: vec3<f32>, hits_ground: bool) -> vec3<f32> {
    let start_height = atmosphere.camera_height;
    let start_radius = PLANET_RADIUS + start_height;
    let direction_to_sun = atmosphere.direction_to_sun.xyz;
    let ray_sun_cosine = dot(direction, direction_to_sun);
    let phases = phase_functions(ray_sun_cosine);
    let ray_length = select(
        distance_to_space(start_height, direction.y),
        distance_to_ground(start_height, direction.y),
        hits_ground,
    );

    var luminance = vec3<f32>(0.0);
    var transmittance = vec3<f32>(1.0);
    var step_start = 0.0;
    for (var step_index = 1u; step_index <= SKY_VIEW_STEPS; step_index++) {
        // Shorter steps near the camera, where the air is denser.
        let step_share = f32(step_index) / f32(SKY_VIEW_STEPS);
        let step_end = ray_length * step_share * step_share;
        let step_length = step_end - step_start;
        let distance = (step_start + step_end) * 0.5;
        step_start = step_end;

        let height = height_along_ray(start_height, direction.y, distance);
        let sun_cosine = (start_radius * direction_to_sun.y + distance * ray_sun_cosine)
            / (PLANET_RADIUS + height);
        let medium = medium_at(height);
        let scattered = transmittance_to_sun(height, sun_cosine)
                * (medium.air_scattering * phases.x + medium.aerosol_scattering * phases.y)
            + multiple_scattering(height, sun_cosine)
                * (medium.air_scattering + medium.aerosol_scattering);
        let step_transmittance = exp(-medium.extinction * step_length);
        luminance += transmittance * scattered
            * absorbed_step(step_transmittance, medium.extinction);
        transmittance *= step_transmittance;
    }
    if hits_ground {
        let sun_cosine = (start_radius * direction_to_sun.y + ray_length * ray_sun_cosine)
            / PLANET_RADIUS;
        // The light of the sky on that ground is left out: it is a small part of what the sun gives.
        luminance += transmittance * transmittance_to_sun(0.0, sun_cosine) * max(sun_cosine, 0.0)
            * atmosphere.ground_albedo.rgb / PI;
    }
    return luminance;
}

// The inverse of `sky_table_coordinates`.
fn sky_table_direction(texel: vec2<u32>, table_size: vec2<f32>) -> vec3<f32> {
    let across = f32(texel.x) / (table_size.x - 1.0);
    let azimuth_cosine = 1.0 - 2.0 * across * across;
    let azimuth_sine = sqrt(max(1.0 - azimuth_cosine * azimuth_cosine, 0.0));
    let half_height = table_size.y * 0.5;
    var elevation = -atmosphere.horizon_dip;
    if f32(texel.y) < half_height {
        let share = 1.0 - f32(texel.y) / (half_height - 1.0);
        elevation += share * share * (PI * 0.5 + atmosphere.horizon_dip);
    } else {
        let share = (f32(texel.y) - half_height) / (half_height - 1.0);
        elevation -= share * share * (PI * 0.5 - atmosphere.horizon_dip);
    }
    let toward_sun = atmosphere.sun_azimuth;
    let sideways = vec2<f32>(-toward_sun.y, toward_sun.x);
    let horizontal = (toward_sun * azimuth_cosine + sideways * azimuth_sine) * cos(elevation);
    return vec3<f32>(horizontal.x, sin(elevation), horizontal.y);
}

@compute @workgroup_size(8, 8)
fn compute_sky_view(@builtin(global_invocation_id) texel: vec3<u32>) {
    let direction = sky_table_direction(texel.xy, SKY_VIEW_TABLE_SIZE);
    let hits_ground = f32(texel.y) >= SKY_VIEW_TABLE_SIZE.y * 0.5;
    let luminance = march_sky(direction, hits_ground) * TABLE_SUN_ILLUMINANCE;
    textureStore(sky_view_output, texel.xy, vec4<f32>(luminance, 1.0));
}

fn read_sky_view(direction: vec3<f32>) -> vec3<f32> {
    let coordinates = sky_table_coordinates(direction, SKY_VIEW_TABLE_SIZE);
    return textureSampleLevel(sky_view_table, table_sampler, coordinates, 0.0).rgb;
}

// Average over the GGX lobe of a surface seen from the front, as in Karis, 2013.
@compute @workgroup_size(8, 8, 4)
fn compute_reflection(@builtin(global_invocation_id) texel: vec3<u32>) {
    let normal = sky_table_direction(texel.xy, REFLECTION_TABLE_SIZE.xy);
    let roughness = f32(texel.z + 1u) / REFLECTION_TABLE_SIZE.z;
    let alpha = roughness * roughness;
    let reference_axis = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(normal.y) > 0.9);
    let tangent = normalize(cross(reference_axis, normal));
    let bitangent = cross(normal, tangent);

    var luminance = vec3<f32>(0.0);
    var total_weight = 0.0;
    for (var index = 0u; index < REFLECTION_SAMPLES; index++) {
        // Hammersley points.
        let share = (f32(index) + 0.5) / f32(REFLECTION_SAMPLES);
        let azimuth = 2.0 * PI * f32(reverseBits(index)) * 2.3283064365386963e-10;
        let half_cosine = sqrt((1.0 - share) / (1.0 + (alpha * alpha - 1.0) * share));
        let half_sine = sqrt(max(1.0 - half_cosine * half_cosine, 0.0));
        let half_direction = tangent * cos(azimuth) * half_sine
            + bitangent * sin(azimuth) * half_sine
            + normal * half_cosine;
        let direction = 2.0 * half_cosine * half_direction - normal;
        let weight = dot(normal, direction);
        if weight > 0.0 {
            luminance += read_sky_view(normalize(direction)) * weight;
            total_weight += weight;
        }
    }
    textureStore(reflection_output, texel, vec4<f32>(luminance / max(total_weight, 1e-6), 1.0));
}

var<workgroup> row_harmonics: array<array<vec3<f32>, 9>, LIGHT_ROWS>;

// Projects the sky on spherical harmonics, then blurs them into illuminances (Ramamoorthi and
// Hanrahan, 2001). One invocation per row of directions, and the first one adds the rows.
@compute @workgroup_size(LIGHT_ROWS)
fn compute_light(@builtin(local_invocation_index) row: u32) {
    let direction_y = 1.0 - (f32(row) + 0.5) * 2.0 / f32(LIGHT_ROWS);
    let horizontal = sqrt(1.0 - direction_y * direction_y);
    var harmonics = array<vec3<f32>, 9>();
    for (var column = 0u; column < LIGHT_COLUMNS; column++) {
        let azimuth = (f32(column) + 0.5) * 2.0 * PI / f32(LIGHT_COLUMNS);
        let direction = vec3<f32>(horizontal * cos(azimuth), direction_y, horizontal * sin(azimuth));
        let luminance = read_sky_view(direction);
        var basis = spherical_harmonics(direction);
        for (var index = 0u; index < 9u; index++) {
            harmonics[index] += luminance * basis[index];
        }
    }
    row_harmonics[row] = harmonics;
    workgroupBarrier();
    if row != 0u {
        return;
    }

    let direction_weight = 4.0 * PI / f32(LIGHT_ROWS * LIGHT_COLUMNS);
    let table_scale = SUN_ILLUMINANCE_ABOVE_ATMOSPHERE / TABLE_SUN_ILLUMINANCE;
    for (var index = 0u; index < 9u; index++) {
        var sum = vec3<f32>(0.0);
        for (var added_row = 0u; added_row < LIGHT_ROWS; added_row++) {
            sum += row_harmonics[added_row][index];
        }
        var blur = PI;
        if index >= 4u {
            blur = PI * 0.25;
        } else if index >= 1u {
            blur = PI * 2.0 / 3.0;
        }
        light_output.sky_irradiance[index] = vec4<f32>(sum * direction_weight * table_scale * blur, 0.0);
    }
    let height = atmosphere.camera_height;
    let sun_cosine = atmosphere.direction_to_sun.y;
    light_output.sun_illuminance = vec4<f32>(
        transmittance_to_sun(height, sun_cosine) * SUN_ILLUMINANCE_ABOVE_ATMOSPHERE,
        0.0,
    );
    light_output.scattered_luminance = vec4<f32>(
        multiple_scattering(height, sun_cosine) * SUN_ILLUMINANCE_ABOVE_ATMOSPHERE,
        0.0,
    );
}
