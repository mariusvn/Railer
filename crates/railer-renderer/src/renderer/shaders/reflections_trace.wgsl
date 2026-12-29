// First step of the reflections: follows a ray in the depth image. The result is the reflected
// colour, multiplied by how sure it is, and this certainty in the fourth channel.

@group(1) @binding(0) var color_image: texture_2d<f32>;
@group(1) @binding(1) var depth_image: texture_depth_2d;
@group(1) @binding(2) var normal_image: texture_2d<f32>;
@group(1) @binding(3) var material_image: texture_2d<f32>;

// REFLECTION_STEP_COUNT comes from the quality level.
const REFINEMENT_COUNT: u32 = 5u;
// Metres.
const LONGEST_RAY: f32 = 5000.0;
const NEAREST_DISTANCE: f32 = 0.1;
// Things are taken to be this thick, plus a share of their distance: thin levers in the cab, masts and
// walls farther.
const LEAST_THICKNESS: f32 = 0.02;
const THICKNESS_SHARE: f32 = 0.055;
// Share of the image, from its edges, over which the reflections fade.
const EDGE_FADE: f32 = 0.08;
// Already exposed. A lamp seen in a ripple would leave sparks.
const BRIGHTEST_REFLECTION: f32 = 100.0;

// A ray in the image: along it, the place and the inverse of the distance change evenly.
struct ImageRay {
    start: vec3<f32>,
    change: vec3<f32>,
}

fn pixel_at(place: vec2<f32>) -> vec2<i32> {
    let uv = place * vec2<f32>(0.5, -0.5) + 0.5;
    let last_pixel = vec2<i32>(frame.resolution) - 1;
    return clamp(vec2<i32>(uv * frame.resolution), vec2<i32>(0), last_pixel);
}

// How far the ray is behind what is seen there, in metres. Negative in front of it.
fn distance_behind(ray: ImageRay, progress: f32) -> f32 {
    let point = ray.start + ray.change * progress;
    let depth = textureLoad(depth_image, pixel_at(point.xy), 0);
    if depth <= 0.0 {
        return -1.0;
    }
    return 1.0 / max(point.z, 1e-6) - linear_depth(depth);
}

fn project_ray(origin: vec3<f32>, direction: vec3<f32>) -> ImageRay {
    let start = frame.jittered_view_projection * vec4<f32>(origin, 1.0);
    let change = frame.jittered_view_projection * vec4<f32>(direction, 0.0);
    var metres = LONGEST_RAY;
    if change.w < 0.0 {
        metres = clamp((start.w - NEAREST_DISTANCE) / -change.w, 0.0, LONGEST_RAY);
    }
    let end = start + change * metres;
    let start_place = vec3<f32>(start.xy, 1.0) / start.w;
    let end_place = vec3<f32>(end.xy, 1.0) / end.w;
    // Stops at the edge of the image.
    let whole_change = end_place - start_place;
    let is_still = abs(whole_change.xy) < vec2<f32>(1e-6);
    let to_edges = (sign(whole_change.xy) - start_place.xy)
        / select(whole_change.xy, vec2<f32>(1.0), is_still);
    let reaches = select(to_edges, vec2<f32>(1.0), is_still);
    let reach = saturate(min(reaches.x, reaches.y));
    return ImageRay(start_place, whole_change * reach);
}

@fragment
fn fragment_reflection_trace(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = traced_pixel(vec2<i32>(position.xy));
    let depth = textureLoad(depth_image, pixel, 0);
    let roughness = textureLoad(material_image, pixel, 0).x;
    if depth <= 0.0 || roughness >= LARGEST_ROUGHNESS {
        return vec4<f32>(0.0);
    }
    let surface_position =
        camera_relative_position((vec2<f32>(pixel) + 0.5) / frame.resolution, depth);
    let normal = decode_normal(textureLoad(normal_image, pixel, 0).xy);
    let direction = normalize(surface_position);
    let reflected = reflected_ray(direction, normal);
    let surface_distance = linear_depth(depth);
    // Away from the surface, which would otherwise reflect itself.
    let origin = surface_position + normal * max(0.003, surface_distance * 0.002);
    let ray = project_ray(origin, reflected);

    let noise = interleaved_gradient_noise(vec2<f32>(pixel));
    // Out of the pixel of the surface itself, whose depth is only known in its middle.
    let pixel_length = length(ray.change.xy * 0.5 * frame.resolution);
    let first_progress = min(2.0 / max(pixel_length, 0.001), 1.0);
    var last_progress = first_progress;
    var hit_progress = -1.0;
    for (var index = 0u; index < REFLECTION_STEP_COUNT; index++) {
        // Shorter steps near the surface, where contacts must be exact.
        let share = (f32(index) + noise + 0.05) / f32(REFLECTION_STEP_COUNT);
        let progress = mix(first_progress, 1.0, min(share * (0.3 + 0.7 * share), 1.0));
        if distance_behind(ray, progress) > 0.0 {
            var front = last_progress;
            var behind = progress;
            for (var refinement = 0u; refinement < REFINEMENT_COUNT; refinement++) {
                let middle = (front + behind) * 0.5;
                if distance_behind(ray, middle) > 0.0 {
                    behind = middle;
                } else {
                    front = middle;
                }
            }
            // Otherwise the ray passes behind something, such as a mast, and goes on.
            let hit_distance = 1.0 / max(ray.start.z + ray.change.z * behind, 1e-6);
            if distance_behind(ray, behind) < LEAST_THICKNESS + hit_distance * THICKNESS_SHARE {
                hit_progress = behind;
                break;
            }
        }
        last_progress = progress;
    }
    if hit_progress < 0.0 {
        return vec4<f32>(0.0);
    }

    let hit_place = ray.start.xy + ray.change.xy * hit_progress;
    let from_edges = (1.0 - abs(hit_place)) * 0.5;
    let edge_share = smoothstep(0.0, EDGE_FADE, min(from_edges.x, from_edges.y));
    // Towards the camera, only the hidden side of things would be right.
    let facing_share = 1.0 - smoothstep(0.3, 0.8, dot(reflected, -direction));
    let smooth_share = 1.0 - smoothstep(SMOOTH_ROUGHNESS, LARGEST_ROUGHNESS, roughness);
    let certainty = edge_share * facing_share * smooth_share;
    let color = min(
        textureLoad(color_image, pixel_at(hit_place), 0).rgb,
        vec3<f32>(BRIGHTEST_REFLECTION),
    );
    return vec4<f32>(color * certainty, certainty);
}
