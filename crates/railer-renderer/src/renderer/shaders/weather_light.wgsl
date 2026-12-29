// The light of the sky and of the haze once the weather has changed it. To be used after
// atmosphere.wgsl, whose results are those of a clear sky, weather_model.wgsl and fog_grid.wgsl.

// Light added by the fog from the camera, and share of what is behind it that remains.
@group(1) @binding(8) var fog_volume: texture_3d<f32>;

// Metres to the end of the fog, for the sky.
const SKY_FOG_DISTANCE: f32 = 100000.0;
// In cd/m2. A part of the moon, and the glow of the towns around: about 0.07 lux on the ground.
const NIGHT_SKY_LUMINANCE = vec3<f32>(0.018, 0.022, 0.03);
// Of the night sky, sent back by the ground.
const NIGHT_GROUND_SHARE: f32 = 0.2;
const EVEN_PHASE: f32 = 0.07957747;

// Illuminance on the ground from the sunlight scattered by the clouds and the fog. Thick clouds
// mix the light of the whole sky: even with a low sun, it comes out grey.
fn diffused_sun_illuminance() -> vec3<f32> {
    let sun = sun_color();
    let grey = dot(sun, vec3<f32>(0.2126, 0.7152, 0.0722)) * vec3<f32>(0.96, 1.0, 1.06);
    return mix(sun, grey, frame.weather.hidden_sky_share) * frame.weather.diffused_sun_share;
}

// Luminance of a sky without any gap, three times brighter overhead than at the horizon, as
// standardised by the CIE.
fn overcast_sky(direction: vec3<f32>) -> vec3<f32> {
    let zenith = sky_irradiance(vec3<f32>(0.0, 1.0, 0.0)) * 9.0 / (7.0 * PI);
    return zenith * (1.0 + 2.0 * max(direction.y, 0.0)) / 3.0;
}

fn night_radiance(height_share: f32) -> vec3<f32> {
    return NIGHT_SKY_LUMINANCE * mix(NIGHT_GROUND_SHARE, 1.0, saturate(height_share))
        * frame.exposure;
}

fn sky_irradiance(normal: vec3<f32>) -> vec3<f32> {
    let ground_or_sky = mix(atmosphere.ground_albedo.rgb, vec3<f32>(1.0), normal.y * 0.5 + 0.5);
    return clear_sky_irradiance(normal) * frame.weather.sky_share
        + diffused_sun_illuminance() * ground_or_sky
        + night_radiance(normal.y * 0.5 + 0.5) * PI;
}

// What hides the sky, such as a roof or leaves, sends back this share of the light of the ground.
const HIDING_REFLECTANCE: f32 = 0.3;
// Where less of the sky is seen, a part of this light came by the walls.
const GREY_SKY_SHARE: f32 = 0.12;

// The same light, where only a share of the sky is seen, and where the ground around only receives a
// share of what lights an open ground.
fn ambient_irradiance(normal: vec3<f32>, sky_seen: f32, ground_light: f32) -> vec3<f32> {
    let down = vec3<f32>(0.0, -1.0, 0.0);
    // Shares of what a level surface facing it receives.
    let above = normal.y * 0.5 + 0.5;
    let open_ground = sky_irradiance(down);
    let from_open_ground = open_ground * (1.0 - above);
    let from_sky = max(sky_irradiance(normal) - from_open_ground, vec3<f32>(0.0));
    let from_ground = greyed(open_ground, ground_light, 0.25) * ground_light
        * (1.0 - above + HIDING_REFLECTANCE * (1.0 - sky_seen) * above);
    return greyed(from_sky, sky_seen, GREY_SKY_SHARE) * sky_seen + from_ground;
}

fn sky_reflection(direction: vec3<f32>, roughness: f32) -> vec3<f32> {
    return mix(
        clear_sky_reflection(direction, roughness) + night_radiance(direction.y * 4.0 + 0.5),
        sky_irradiance(direction) / PI,
        frame.weather.hidden_sky_share,
    );
}

// Share of the light scattered in a direction by the droplets, per steradian. The cosine is 1 when
// looking at the source.
fn fog_phase(cosine: f32) -> f32 {
    return mix(phase_functions(cosine).y, EVEN_PHASE, 0.3);
}

// Luminance of a thick fog. `direction` goes away from the camera, and `sky_share` is that of the sky
// that the fog receives.
fn fog_luminance(direction: vec3<f32>, sun_share: f32, sky_share: f32) -> vec3<f32> {
    let phase = fog_phase(dot(direction, frame.direction_to_sun.xyz));
    let from_everywhere = (sky_irradiance(vec3<f32>(0.0, 1.0, 0.0))
        + sky_irradiance(vec3<f32>(0.0, -1.0, 0.0))) / (2.0 * PI);
    return sun_color() * sun_share * phase + from_everywhere * sky_share;
}

fn fog_height_term(climb: f32) -> f32 {
    return exp(clamp(-climb / FOG_SCALE_HEIGHT, -80.0, 80.0));
}

// Between two distances from the camera, for a density that falls with height.
fn fog_optical_depth(climb_per_metre: f32, start: f32, end: f32) -> f32 {
    let density = frame.weather.fog_extinction
        * fog_height_term(max(frame.camera_height_metres, 0.0));
    let start_term = fog_height_term(climb_per_metre * start);
    if abs(climb_per_metre * (end - start)) < 0.1 {
        return density * start_term * (end - start);
    }
    return density * FOG_SCALE_HEIGHT / climb_per_metre
        * (start_term - fog_height_term(climb_per_metre * end));
}

fn fog_over(color: vec3<f32>, direction: vec3<f32>, metres: f32) -> vec3<f32> {
    if frame.weather.fog_extinction <= 0.0 {
        return color;
    }
    let axis_cosine = max(dot(direction, frame.camera_forward.xyz), 0.01);
    let grid_end = FOG_END / axis_cosine;
    var seen = color;
    if metres > grid_end {
        // Beyond the grid, the fog has no shadows but those of the average weather.
        let remaining = exp(-fog_optical_depth(direction.y, grid_end, metres));
        seen = mix(fog_luminance(direction, frame.weather.direct_sun_share, 1.0), seen, remaining);
    }
    let end = direction * min(metres, grid_end);
    let clip = frame.view_projection * vec4<f32>(end, 1.0);
    let image_place = clip.xy / clip.w * vec2<f32>(0.5, -0.5) + 0.5;
    let slice = fog_slice_share(clip.w) * f32(FOG_GRID_SIZE.z);
    // Each slice holds the fog up to its far side.
    let place = vec3<f32>(image_place, (slice - 0.5) / f32(FOG_GRID_SIZE.z));
    let fog = mix(
        vec4<f32>(0.0, 0.0, 0.0, 1.0),
        textureSampleLevel(fog_volume, table_sampler, place, 0.0),
        saturate(slice),
    );
    return seen * fog.a + fog.rgb;
}

// Also adds the light of the night sky.
fn fog_over_sky(color: vec3<f32>, direction: vec3<f32>) -> vec3<f32> {
    return fog_over(color + night_radiance(1.0), direction, SKY_FOG_DISTANCE);
}

// Adds the haze and the fog between the camera and a surface. `dark_share` is that of `dark_air`. It does
// not matter for a difference between two colours at the same place.
fn aerial_perspective(
    color: vec3<f32>,
    camera_relative_position: vec3<f32>,
    dark_share: f32,
) -> vec3<f32> {
    if frame.has_haze == 0u {
        return color;
    }
    let metres = length(camera_relative_position);
    let hazy_color = haze_over(color, camera_relative_position, dark_share);
    return fog_over(hazy_color, camera_relative_position / max(metres, 1e-6), metres);
}
