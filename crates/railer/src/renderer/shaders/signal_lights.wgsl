// The lit lenses of the signals, and the halo that they leave in the eye. They come after temporal
// anti-aliasing, which would make a light of one pixel flicker. A lens that is not lit is only the
// dark glass of its model.

// Must match signal_lights.rs.
struct SignalLight {
    // Middle of the lens, relative to the camera.
    position: vec3<f32>,
    radius: f32,
    // Of the beam.
    direction: vec3<f32>,
    // From 0 to 1, while the filament warms up.
    level: f32,
    color: vec3<f32>,
    // 0 for a narrow beam, 1 for a light seen from its sides too.
    wideness: f32,
}

// Pixels of an image of 1080 lines. A lens never gets smaller.
const LEAST_RADIUS: f32 = 0.85;
// In cd/m2, on the axis of the beam: about 4700 candelas for a lens of 20 cm.
const LENS_LUMINANCE: f32 = 150000.0;
// Share of it that is seen from the side, and radians from the axis where a third is left.
const SIDE_SHARE: f32 = 0.04;
const BEAM_WIDTH: f32 = 0.14;
// The same share for a wide light, from everywhere in front, and sine of the angle behind the lens from
// which it still shows.
const WIDE_SHARE: f32 = 0.3;
const SEEN_BEHIND: f32 = 0.3;
// Of the exposed image. Brighter, tone mapping would turn the colours white.
const BRIGHTEST_LENS: f32 = 6.0;
const BRIGHTEST_HALO: f32 = 0.5;
// Degrees around the lens.
const HALO_WIDTH: f32 = 2.0;
const HALO_MIDDLE: f32 = 0.2;
// A halo fainter than this is not drawn, as by day.
const LEAST_HALO: f32 = 0.003;
// Radii in pixels between which a point becomes a disc, seen at an angle and hidden bit by bit.
const POINT_RADIUS: f32 = 2.0;
const DISC_RADIUS: f32 = 5.0;

@group(2) @binding(0) var<uniform> signal_lights: array<SignalLight, 64>;
// Smaller than the shown image with upscaling, so it cannot be tested by the pipeline.
@group(2) @binding(1) var depth_image: texture_depth_2d;

struct SignalFragment {
    @builtin(position) position: vec4<f32>,
    // Metres from the middle of the lens, to the right and up in the image.
    @location(0) offset: vec2<f32>,
    @location(1) @interpolate(flat) light_index: u32,
    // Of the drawn disc, in metres.
    @location(2) @interpolate(flat) radius: f32,
    @location(3) @interpolate(flat) pixel_size: f32,
    // From 0 for a point to 1 for a disc.
    @location(4) @interpolate(flat) disc_share: f32,
    @location(5) @interpolate(flat) lens: f32,
    // At one degree from the lens.
    @location(6) @interpolate(flat) halo: f32,
    // Of the light, through the haze and the fog.
    @location(7) @interpolate(flat) transmittance: f32,
    // Share of the lens that nothing hides.
    @location(8) @interpolate(flat) visibility: f32,
}

// Below the limit in proportion, above it hardly brighter.
fn limited(value: f32, limit: f32) -> f32 {
    return limit * (1.0 - exp(-value / limit));
}

// Whether nothing is in front of a light at this distance along the camera axis. `place` is in the
// pixels of the depth image. The hood and the target around a distant lens do not count.
fn is_seen(place: vec2<f32>, distance: f32) -> f32 {
    let last_pixel = vec2<i32>(frame.resolution) - 1;
    let pixel = clamp(vec2<i32>(floor(place)), vec2<i32>(0), last_pixel);
    let tolerance = clamp(distance * 0.01, 0.03, 1.0);
    return select(0.0, 1.0,
        linear_depth(textureLoad(depth_image, pixel, 0)) > distance - tolerance);
}

@vertex
fn vertex_signal_light(
    @builtin(vertex_index) vertex_index: u32,
    @builtin(instance_index) light_index: u32,
) -> SignalFragment {
    var fragment: SignalFragment;
    // All the corners at the same point: nothing is drawn.
    fragment.position = vec4<f32>(0.0, 0.0, 0.0, 1.0);

    let light = signal_lights[light_index];
    let axis_distance = dot(light.position, frame.camera_forward.xyz);
    if axis_distance < 0.1 {
        return fragment;
    }
    let distance = length(light.position);
    let facing = -dot(light.position, light.direction) / distance;
    let angle = acos(clamp(facing, -1.0, 1.0));
    let narrow_beam = smoothstep(0.0, 0.3, facing)
        * mix(SIDE_SHARE, 1.0, exp(-angle * angle / (BEAM_WIDTH * BEAM_WIDTH)));
    let wide_beam = WIDE_SHARE * smoothstep(-SEEN_BEHIND, SEEN_BEHIND, facing);
    let beam = mix(narrow_beam, wide_beam, light.wideness);

    let shown_lines = frame.resolution.y / frame.resolution_share;
    let pixel_size =
        2.0 * tan(frame.vertical_field_of_view * 0.5) * axis_distance / shown_lines;
    let least_radius = LEAST_RADIUS * max(shown_lines / 1080.0, 1.0) * pixel_size;
    let radius = max(light.radius, least_radius);
    let radius_in_pixels = light.radius / pixel_size;

    let lit = aerial_perspective(vec3<f32>(1.0), light.position, 0.0);
    let unlit = aerial_perspective(vec3<f32>(0.0), light.position, 0.0);
    let transmittance = saturate(lit.g - unlit.g);
    // The veil in the eye: 10 cd/m2 per lux at one degree, by the square of the angle (CIE).
    let intensity = LENS_LUMINANCE * beam * light.level * PI * light.radius * light.radius;
    let halo = 10.0 * intensity / (distance * distance) * transmittance * frame.exposure;
    var half_size = radius + 2.0 * pixel_size;
    if halo / (HALO_MIDDLE * HALO_MIDDLE) > LEAST_HALO {
        half_size += axis_distance * tan(radians(HALO_WIDTH));
    }

    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    let offset = corners[vertex_index] * half_size;
    let corner = light.position
        + frame.camera_right.xyz * offset.x
        + frame.camera_up.xyz * offset.y;

    let center = frame.view_projection * vec4<f32>(light.position, 1.0);
    let center_place = drawn_position(center.xy / center.w * vec2<f32>(0.5, -0.5) + 0.5);
    // The jitter moves the edge in front of a light by up to a pixel: with fewer samples, or too
    // near one another, the whole halo would come and go.
    let spacing = 0.7 * max(radius_in_pixels * frame.resolution_share, 1.0);
    var seen_share = 0.0;
    var total_weight = 0.0;
    for (var row = -3; row <= 3; row++) {
        for (var column = -3; column <= 3; column++) {
            let offset = vec2<f32>(f32(column), f32(row));
            let weight = exp(-0.25 * dot(offset, offset));
            seen_share += weight * is_seen(center_place + offset * spacing, axis_distance);
            total_weight += weight;
        }
    }
    seen_share /= total_weight;

    fragment.position = frame.view_projection * vec4<f32>(corner, 1.0);
    fragment.offset = offset;
    fragment.light_index = light_index;
    fragment.radius = radius;
    fragment.pixel_size = pixel_size;
    fragment.disc_share = smoothstep(POINT_RADIUS, DISC_RADIUS, radius_in_pixels);
    fragment.lens = LENS_LUMINANCE * beam * light.level * frame.exposure;
    fragment.halo = halo;
    fragment.transmittance = transmittance;
    // A wire one pixel wide in front of a distant light does not hide it.
    fragment.visibility = smoothstep(0.0, 0.8, seen_share);
    return fragment;
}

// Premultiplied by the opacity. The halo is only added.
@fragment
fn fragment_signal_light(fragment: SignalFragment) -> @location(0) vec4<f32> {
    let light = signal_lights[fragment.light_index];
    let offset = frame.camera_right.xyz * fragment.offset.x
        + frame.camera_up.xyz * fragment.offset.y;
    let from_middle = length(offset);

    // Where the ray of the pixel meets the plane of the lens.
    let ray = light.position + offset;
    let slope = dot(ray, light.direction);
    let on_lens = ray * dot(light.position, light.direction) / min(slope, -0.001) - light.position;
    let from_axis = mix(from_middle, length(on_lens), fragment.disc_share);
    let coverage = saturate((fragment.radius - from_axis) / fragment.pixel_size + 0.5);

    let axis_distance = dot(light.position, frame.camera_forward.xyz);
    let drawn_place = fragment.position.xy * frame.resolution_share + frame.jitter;
    let seen = mix(
        fragment.visibility,
        is_seen(drawn_place, axis_distance),
        fragment.disc_share,
    );
    // Past the edge, the shade would be negative and the brightness infinite.
    let edge = min(from_axis / fragment.radius, 1.0);
    let shade = 1.0 - 0.6 * fragment.disc_share * edge * edge;
    let lens = limited(fragment.lens * shade, BRIGHTEST_LENS);
    let opacity = coverage * seen * fragment.transmittance;

    let distance = length(light.position);
    let angle = degrees(max(from_middle - light.radius, 0.0) / distance);
    let window = saturate(1.0 - angle * angle / (HALO_WIDTH * HALO_WIDTH));
    // Limited in its middle only: limited everywhere, it would be a flat disc.
    let brightest = limited(fragment.halo / (HALO_MIDDLE * HALO_MIDDLE), BRIGHTEST_HALO);
    let fading = HALO_MIDDLE / (angle + HALO_MIDDLE);
    let halo = brightest * fading * fading * window * window * fragment.visibility;

    return vec4<f32>(
        light.color * (lens * opacity + halo),
        opacity * saturate(lens * 3.0),
    );
}
