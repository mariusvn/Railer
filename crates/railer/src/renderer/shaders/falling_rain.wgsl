// Falling drops around the camera, each one drawn as the streak it leaves while the shutter is open.
// They come after temporal anti-aliasing and motion blur, which would both smear them.

// Metres, must match RAIN_BOX in rain.rs. The same drops come back in the next box.
const RAIN_BOX = vec3<f32>(30.0, 20.0, 30.0);
// How far the box is moved to where the camera looks.
const RAIN_AHEAD: f32 = 11.0;
// Larger than real ones, which hardly show further than a few metres.
const DROP_HALF_WIDTH: f32 = 0.002;
const DROP_OPACITY: f32 = 0.4;
// Metres. Longer streaks are fainter.
const FULL_STREAK: f32 = 0.12;
const NEAREST_DROP: f32 = 0.3;

// Smaller than the shown image with upscaling, so it cannot be tested by the pipeline.
@group(2) @binding(1) var depth_image: texture_depth_2d;

struct StreakFragment {
    @builtin(position) position: vec4<f32>,
    // From -1 to 1 across the streak, and from 0 to 1 along it.
    @location(0) place: vec2<f32>,
    // Premultiplied by the opacity.
    @location(1) @interpolate(flat) color: vec4<f32>,
}

@vertex
fn vertex_streak(
    @builtin(vertex_index) vertex_index: u32,
    @builtin(instance_index) drop_index: u32,
) -> StreakFragment {
    var fragment: StreakFragment;
    // All the corners at the same point: nothing is drawn.
    fragment.position = vec4<f32>(0.0, 0.0, 0.0, 1.0);

    let forward = frame.camera_forward.xyz;
    let random = rain_random(vec4<u32>(drop_index, 11u, 23u, 47u));
    let box_center = forward * RAIN_AHEAD;
    let box_place = fract(random.xyz + rain.drop_offset - box_center / RAIN_BOX) - 0.5;
    let head = box_center + box_place * RAIN_BOX;
    let wobble = (rain_random(vec4<u32>(drop_index, 5u, 3u, 1u)).xyz - 0.5) * 0.12;
    let streak = rain.streak + wobble * length(rain.streak);
    let tail = head - streak;
    let nearest = min(dot(head, forward), dot(tail, forward));
    if nearest < NEAREST_DROP || is_in_cab(head) || is_in_cab(tail)
        || rain_exposure(head, vec3<f32>(0.0)) < 0.5
    {
        return fragment;
    }

    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    let corner = corners[vertex_index];
    let middle = mix(tail, head, corner.y);
    // Never thinner than a pixel or so, but then more transparent.
    let half_width = max(DROP_HALF_WIDTH, 0.75 * pixel_angle() * dot(middle, forward));
    let sideways = normalize(cross(streak, middle) + vec3<f32>(1e-6, 0.0, 0.0));
    fragment.position =
        frame.view_projection * vec4<f32>(middle + sideways * half_width * corner.x, 1.0);
    fragment.place = corner;

    let from_center = abs(box_place) * 2.0;
    let edge = max(from_center.x, max(from_center.y, from_center.z));
    // Its width at the tail stands for the whole streak.
    let tail_width = max(DROP_HALF_WIDTH, 0.75 * pixel_angle() * dot(tail, forward));
    let opacity = DROP_OPACITY * DROP_HALF_WIDTH / tail_width
        * (1.0 - smoothstep(0.75, 1.0, edge))
        * smoothstep(NEAREST_DROP, 1.5, nearest)
        * min(sqrt(FULL_STREAK / max(length(streak), 0.001)), 1.0);
    // A drop shows nearly the whole sky, upside down.
    let color = sky_irradiance(vec3<f32>(0.0, 1.0, 0.0)) / PI;
    fragment.color = vec4<f32>(color * opacity, opacity);
    return fragment;
}

@fragment
fn fragment_streak(fragment: StreakFragment) -> @location(0) vec4<f32> {
    let depth_pixel = vec2<i32>(fragment.position.xy * frame.resolution_share);
    let last_pixel = vec2<i32>(frame.resolution) - 1;
    if textureLoad(depth_image, min(depth_pixel, last_pixel), 0) > fragment.position.z {
        discard;
    }
    let across = 1.0 - fragment.place.x * fragment.place.x;
    let along = 4.0 * fragment.place.y * (1.0 - fragment.place.y);
    return fragment.color * across * sqrt(saturate(along));
}
