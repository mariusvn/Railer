// Ground-truth ambient occlusion, from the paper by Jimenez et al. (2016): in a few vertical slices
// around the direction to the camera, the horizon is searched for on both sides, then the visible
// part of the sky between the horizons is integrated exactly.

@group(1) @binding(0) var depth_image: texture_depth_2d;
@group(1) @binding(1) var normal_image: texture_2d<f32>;

// Metres.
const RADIUS: f32 = 2.0;
// From the radius near the camera to the usual one.
const NEAR_DISTANCE: f32 = 2.5;
const FAR_DISTANCE: f32 = 8.0;
// Of the height of the image.
const LARGEST_RADIUS_SHARE: f32 = 0.22;
// OCCLUSION_SLICE_COUNT and OCCLUSION_STEP_COUNT come from the quality level.
// Fits in 16 bits.
const LARGEST_DISTANCE: f32 = 60000.0;

// Axes: right, up, and towards the back of the camera.
fn to_view_axes(vector: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        dot(vector, frame.camera_right.xyz),
        dot(vector, frame.camera_up.xyz),
        -dot(vector, frame.camera_forward.xyz),
    );
}

fn view_position(pixel: vec2<i32>) -> vec3<f32> {
    let inside_pixel = clamp(pixel, vec2<i32>(0), vec2<i32>(frame.resolution) - 1);
    let pixel_uv = (vec2<f32>(inside_pixel) + 0.5) / frame.resolution;
    let depth = textureLoad(depth_image, inside_pixel, 0);
    return to_view_axes(camera_relative_position(pixel_uv, depth));
}

// For the angle of the slices and the place of the steps. Each square of 4 by 4 pixels holds the same
// values, wherever it starts: the filter, as wide as this square, leaves no grain at all.
fn even_noise(pixel: vec2<i32>) -> vec2<f32> {
    let slice = ((pixel.x + pixel.y) & 3) * 4 + (pixel.x & 3);
    let step = (pixel.y - pixel.x) & 3;
    return vec2<f32>((f32(slice) + 0.5) / 16.0, (f32(step) + 0.5) / 4.0);
}

// Half resolution. Returns the visibility of the sky and the distance along the camera axis.
@fragment
fn fragment_horizons(@builtin(position) position: vec4<f32>) -> @location(0) vec2<f32> {
    let half_pixel = vec2<i32>(position.xy);
    let pixel = min(half_pixel * 2, vec2<i32>(frame.resolution) - 1);
    let depth = textureLoad(depth_image, pixel, 0);
    let distance = min(linear_depth(depth), LARGEST_DISTANCE);
    let pixel_size =
        2.0 * tan(frame.vertical_field_of_view * 0.5) * distance / frame.resolution.y;
    let radius = mix(
        frame.near_occlusion_radius,
        RADIUS,
        smoothstep(NEAR_DISTANCE, FAR_DISTANCE, distance),
    );
    let radius_in_pixels = min(radius / pixel_size, LARGEST_RADIUS_SHARE * frame.resolution.y);
    if depth <= 0.0 || radius_in_pixels < 2.0 {
        return vec2<f32>(1.0, distance);
    }

    let center = view_position(pixel);
    let direction_to_camera = normalize(-center);
    let normal = to_view_axes(decode_normal(textureLoad(normal_image, pixel, 0).xy));
    let noise = even_noise(half_pixel);

    var visibility = 0.0;
    for (var slice = 0u; slice < OCCLUSION_SLICE_COUNT; slice++) {
        let slice_angle = (f32(slice) + noise.x) * PI / f32(OCCLUSION_SLICE_COUNT);
        let screen_direction = vec2<f32>(cos(slice_angle), sin(slice_angle));
        let slice_direction = vec3<f32>(screen_direction, 0.0);
        let sideways = slice_direction
            - direction_to_camera * dot(slice_direction, direction_to_camera);
        let slice_axis = normalize(cross(sideways, direction_to_camera));
        let projected_normal = normal - slice_axis * dot(normal, slice_axis);
        let projected_length = max(length(projected_normal), 0.0001);
        let normal_cosine =
            clamp(dot(projected_normal, direction_to_camera) / projected_length, -1.0, 1.0);
        let normal_angle =
            select(-1.0, 1.0, dot(sideways, projected_normal) >= 0.0) * acos(normal_cosine);
        let normal_sine = sin(normal_angle);

        for (var side_index = 0u; side_index < 2u; side_index++) {
            let side = f32(side_index) * 2.0 - 1.0;
            let open_horizon = cos(normal_angle + side * PI * 0.5);
            var horizon = open_horizon;
            for (var step_index = 0u; step_index < OCCLUSION_STEP_COUNT; step_index++) {
                let progress = (f32(step_index) + noise.y) / f32(OCCLUSION_STEP_COUNT);
                let pixel_distance =
                    max(progress * progress * radius_in_pixels, f32(step_index) + 1.0);
                let offset = screen_direction * vec2<f32>(side, -side) * pixel_distance;
                let to_sample = view_position(pixel + vec2<i32>(round(offset))) - center;
                let sample_distance = max(length(to_sample), 0.0001);
                let sample_cosine = dot(to_sample, direction_to_camera) / sample_distance;
                let relative_distance = sample_distance / radius;
                let weight = saturate(1.0 - relative_distance * relative_distance);
                horizon = max(horizon, mix(open_horizon, sample_cosine, weight));
            }
            let horizon_angle = side * acos(clamp(horizon, -1.0, 1.0));
            visibility += projected_length * 0.25 * (
                normal_cosine
                + 2.0 * horizon_angle * normal_sine
                - cos(2.0 * horizon_angle - normal_angle)
            );
        }
    }
    return vec2<f32>(saturate(visibility / f32(OCCLUSION_SLICE_COUNT)), distance);
}
