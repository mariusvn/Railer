// The lines over the map of the route editor: they keep the same width on the screen, wherever they
// are. A line covers the same pixels as one of railer-editor-interface/src/line_mesh.rs. See map_lines.rs.

// Lengths on the screen are in points. Must match map_lines.rs.
struct Stroke {
    camera_right: vec3<f32>,
    // On the screen, for one metre, one metre away.
    focal_length: f32,
    camera_up: vec3<f32>,
    nearest_depth: f32,
    // Towards the viewer.
    camera_back: vec3<f32>,
    // Smaller outlines are left out.
    least_size: f32,
    // The position of the camera, which is the sum of both.
    camera_high: vec3<f32>,
    // Width of the soft edge: one pixel.
    feather: f32,
    camera_low: vec3<f32>,
    // From the middle of the line to the end of its soft edge.
    reach: f32,
    area_minimum: vec2<f32>,
    area_maximum: vec2<f32>,
    screen_centre: vec2<f32>,
    screen_size: vec2<f32>,
    colour: vec4<f32>,
}

const SHORTEST_LINE: f32 = 0.01;
const VERTICES_PER_LINE: u32 = 6u;

@group(0) @binding(0) var<uniform> stroke: Stroke;

struct LineFragment {
    @builtin(position) position: vec4<f32>,
    // From the middle of the line.
    @location(0) offset: f32,
}

// X to the right, Y up, and Z towards the viewer.
fn seen_from_camera(place: vec3<f32>) -> vec3<f32> {
    // In two steps, to stay exact far from the origin.
    let position = (place - stroke.camera_high) - stroke.camera_low;
    return vec3<f32>(
        dot(position, stroke.camera_right),
        dot(position, stroke.camera_up),
        dot(position, stroke.camera_back),
    );
}

fn on_screen(seen: vec3<f32>) -> vec2<f32> {
    let scale = stroke.focal_length / -seen.z;
    return stroke.screen_centre + vec2<f32>(seen.x, -seen.y) * scale;
}

// The part of a line inside the area, from 0 at its start to 1 at its end. The first number is the
// largest one when there is none.
fn visible_share(start: vec2<f32>, along: vec2<f32>) -> vec2<f32> {
    let movement = select(along, vec2<f32>(1e-6), abs(along) < vec2<f32>(1e-6));
    let to_minimum = (stroke.area_minimum - start) / movement;
    let to_maximum = (stroke.area_maximum - start) / movement;
    let enter = min(to_minimum, to_maximum);
    let leave = max(to_minimum, to_maximum);
    return vec2<f32>(max(max(enter.x, enter.y), 0.0), min(min(leave.x, leave.y), 1.0));
}

// The first six vertices draw the line itself, the next ones the edge of the roof above it, and the
// last ones the edge of the wall at its end.
@vertex
fn vertex_line(
    @builtin(vertex_index) vertex_index: u32,
    @location(0) start_and_height: vec4<f32>,
    @location(1) end_and_size: vec4<f32>,
) -> LineFragment {
    var fragment: LineFragment;
    // All the corners at the same point: nothing is drawn.
    fragment.position = vec4<f32>(0.0, 0.0, 0.0, 1.0);

    let height = start_and_height.w;
    let edge = vertex_index / VERTICES_PER_LINE;
    if edge > 0u && height <= 0.0 {
        return fragment;
    }
    let depth = max(-seen_from_camera(start_and_height.xyz).z, stroke.nearest_depth);
    if end_and_size.w <= stroke.least_size * depth / stroke.focal_length {
        return fragment;
    }

    var start_place = start_and_height.xyz;
    var end_place = end_and_size.xyz;
    if edge == 1u {
        start_place.y += height;
        end_place.y += height;
    } else if edge == 2u {
        start_place = end_place;
        end_place.y += height;
    }
    var seen_start = seen_from_camera(start_place);
    var seen_end = seen_from_camera(end_place);
    let start_depth = -seen_start.z;
    let end_depth = -seen_end.z;
    if max(start_depth, end_depth) <= stroke.nearest_depth {
        return fragment;
    }
    if min(start_depth, end_depth) < stroke.nearest_depth {
        let share = (stroke.nearest_depth - start_depth) / (end_depth - start_depth);
        let crossing = mix(seen_start, seen_end, share);
        if start_depth < end_depth {
            seen_start = crossing;
        } else {
            seen_end = crossing;
        }
    }

    let start = on_screen(seen_start);
    let along = on_screen(seen_end) - start;
    let line_length = length(along);
    let shares = visible_share(start, along);
    if line_length < SHORTEST_LINE || shares.x >= shares.y {
        return fragment;
    }
    let corner = vertex_index % VERTICES_PER_LINE;
    let is_last = corner == 1u || corner == 4u || corner == 5u;
    let is_right = corner == 2u || corner == 3u || corner == 5u;
    let across = vec2<f32>(-along.y, along.x) / line_length;
    let offset = select(-stroke.reach, stroke.reach, is_right);
    let place = start + along * select(shares.x, shares.y, is_last) + across * offset;
    let share_of_screen = place / stroke.screen_size;
    fragment.position = vec4<f32>(
        2.0 * share_of_screen.x - 1.0,
        1.0 - 2.0 * share_of_screen.y,
        0.0,
        1.0,
    );
    fragment.offset = offset;
    return fragment;
}

@fragment
fn fragment_line(fragment: LineFragment) -> @location(0) vec4<f32> {
    let coverage = (stroke.reach - abs(fragment.offset)) / stroke.feather;
    return stroke.colour * clamp(coverage, 0.0, 1.0);
}
