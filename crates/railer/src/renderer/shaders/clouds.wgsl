// One layer of clouds, drawn over the sky. They have no real thickness: it is only guessed from
// their optical depth, here and towards the sun.

// CLOUD_OCTAVE_COUNT and CLOUD_SUN_STEP_COUNT come from the quality level.
// Metres between the places where the thickness towards the sun is read.
const SUN_STEP: f32 = 450.0 / f32(CLOUD_SUN_STEP_COUNT);

@fragment
fn fragment_clouds(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let direction = normalize(view_ray(position.xy / frame.resolution));
    let climb = CLOUD_HEIGHT - frame.camera_height_metres;
    let above_horizon = asin(clamp(direction.y, -1.0, 1.0)) + atmosphere.horizon_dip;
    if climb <= 0.0 || above_horizon <= 0.0 {
        discard;
    }

    // Where the ray meets the layer, which is round like the planet.
    let radius = PLANET_RADIUS * 1000.0 + frame.camera_height_metres;
    let along = radius * direction.y;
    let reach = climb * (2.0 * radius + climb);
    let root = sqrt(along * along + reach);
    let metres = select(root - along, reach / (along + root), along > 0.0);
    let layer_sine = max((along + metres) / (radius + climb), 0.02);

    let map_place = frame.weather.cloud_position + direction.xz * metres / CLOUD_CELL_SIZE;
    let pixel_angle = frame.vertical_field_of_view / frame.resolution.y;
    let footprint = metres * pixel_angle / layer_sine / CLOUD_CELL_SIZE;
    let depth = cloud_depth(map_place, CLOUD_OCTAVE_COUNT, footprint);
    if depth <= 0.0 {
        discard;
    }

    let direction_to_sun = frame.direction_to_sun.xyz;
    let sun_step = direction_to_sun.xz / max(direction_to_sun.y, 0.15) * SUN_STEP / CLOUD_CELL_SIZE;
    var depth_to_sun = depth * 0.5;
    for (var index = 1u; index <= CLOUD_SUN_STEP_COUNT; index++) {
        depth_to_sun += cloud_depth(map_place + sun_step * f32(index), 4u, footprint);
    }
    depth_to_sun /= f32(CLOUD_SUN_STEP_COUNT) + 0.5;

    // Thin edges shine around the sun, thick parts let a grey light through, and the sides seen near
    // the horizon are white when the sun is behind the camera.
    let sun_cosine = dot(direction, direction_to_sun);
    let straight_share = exp(-depth_to_sun);
    let phase = fog_phase(sun_cosine);
    let from_below = diffuse_transmission(depth_to_sun) * max(direction_to_sun.y, 0.1);
    let from_side = 0.5 - 0.5 * sun_cosine;
    let diffused = mix(from_below, from_side, 0.6 * (1.0 - direction.y));
    let sun_light = sun_color() * (phase * straight_share + diffused * (1.0 - straight_share) / PI);
    let sky_light = mix(
        clear_sky_irradiance(vec3<f32>(0.0, -1.0, 0.0)),
        clear_sky_irradiance(vec3<f32>(0.0, 1.0, 0.0)),
        diffuse_transmission(depth),
    ) / PI + night_radiance(0.8);

    let overcast_share = frame.weather.hidden_sky_share * frame.weather.hidden_sky_share;
    let horizon_fade = mix(smoothstep(0.0, 0.01, above_horizon), 1.0, overcast_share);
    let opacity = (1.0 - exp(-depth / max(layer_sine, 0.2))) * horizon_fade;
    // The shapes stay visible under a grey sky, but faint.
    let relief = 0.85 + 0.3 * diffuse_transmission(depth);
    let color = mix(
        aerial_perspective(sun_light + sky_light, direction * metres, 0.0),
        fog_over_sky(overcast_sky(direction) * relief, direction),
        overcast_share,
    );
    return vec4<f32>(color * opacity, opacity);
}
