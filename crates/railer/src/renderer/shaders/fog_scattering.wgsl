// First step of the fog: how much light each cell of the grid sends to the camera per metre, and how
// much it dims what is behind. One point per cell and per image, averaged over the last images.

struct FogUniforms {
    // Share of the new image in the result.
    current_weight: f32,
    // Brings the old light to the exposure of the new image.
    history_scale: f32,
}

@group(3) @binding(0) var<uniform> fog: FogUniforms;
@group(3) @binding(1) var previous_scattering: texture_3d<f32>;
@group(3) @binding(2) var scattering_output: texture_storage_3d<rgba16float, write>;

// A point of the air has no surface, so a single comparison is enough.
fn shadow_in_air(camera_relative_position: vec3<f32>) -> f32 {
    if shadows.is_enabled == 0u {
        return 1.0;
    }
    for (var index = 0u; index < CASCADE_COUNT; index++) {
        let shadow_position =
            (shadows.cascades[index].to_shadow * vec4<f32>(camera_relative_position, 1.0)).xyz;
        let distance_to_center = abs(shadow_position.xy - 0.5) * 2.0;
        if max(distance_to_center.x, distance_to_center.y) < CASCADE_LIMIT
            && shadow_position.z > 0.0 {
            return compare_shadow_depth(index, shadow_position, vec2<f32>(0.0), vec2<f32>(0.0));
        }
    }
    return 1.0;
}

@compute @workgroup_size(4, 4, 4)
fn compute_scattering(@builtin(global_invocation_id) cell: vec3<u32>) {
    if any(cell >= FOG_GRID_SIZE) {
        return;
    }
    let grid_size = vec3<f32>(FOG_GRID_SIZE);
    let noise_place = vec2<f32>(cell.xy) + f32(cell.z) * vec2<f32>(17.0, 59.0);
    let noise = vec3<f32>(
        interleaved_gradient_noise(noise_place),
        interleaved_gradient_noise(noise_place + vec2<f32>(47.0, 13.0)),
        interleaved_gradient_noise(noise_place + vec2<f32>(29.0, 83.0)),
    );
    let place = (vec3<f32>(cell) + noise) / grid_size;
    let ray = fog_ray(place.xy);
    let position = ray * fog_axis_distance(place.z);

    let height = frame.camera_height_metres + position.y;
    let extinction = frame.weather.fog_extinction * fog_height_term(max(height, 0.0));
    let sun_share = shadow_in_air(position) * weather_sun_share(position);
    let direction = normalize(ray);
    let luminance = fog_luminance(direction, sun_share, light_in_air(position))
        + fog_light_from_lamps(position, direction, place.xy);
    var result = vec4<f32>(luminance * extinction, extinction);

    let center_place = (vec3<f32>(cell) + 0.5) / grid_size;
    let center = fog_ray(center_place.xy) * fog_axis_distance(center_place.z);
    let previous_clip = frame.previous_view_projection * vec4<f32>(center, 1.0);
    if fog.current_weight < 1.0 && previous_clip.w > FOG_START {
        let previous_place = vec3<f32>(
            previous_clip.xy / previous_clip.w * vec2<f32>(0.5, -0.5) + 0.5,
            fog_slice_share(previous_clip.w),
        );
        if all(previous_place >= vec3<f32>(0.0)) && all(previous_place <= vec3<f32>(1.0)) {
            var previous =
                textureSampleLevel(previous_scattering, table_sampler, previous_place, 0.0);
            previous = vec4<f32>(previous.rgb * fog.history_scale, previous.a);
            result = mix(previous, result, fog.current_weight);
        }
    }
    textureStore(scattering_output, cell, result);
}
