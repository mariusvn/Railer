// Where the driving cab and its windows are, in the cab view. Must match renderer/cab_light.rs. To be
// used after common.wgsl.

// All the directions are in axes parallel to the world.
struct CabWindow {
    // From the camera.
    corner: vec3<f32>,
    // Metres.
    width: f32,
    // Unit vectors. Their cross product points outside.
    across: vec3<f32>,
    height: f32,
    up: vec3<f32>,
    padding: f32,
}

struct CabUniforms {
    // From positions relative to the camera to the axes of the leading body: X left, Y up, Z forward.
    body_x: vec4<f32>,
    body_y: vec4<f32>,
    body_z: vec4<f32>,
    // The windscreen, then the side windows.
    windows: array<CabWindow, 3>,
    // Height and distance to the front of the edge of the desk, which hides the windows from below. In
    // the axes of the body.
    desk_edge: vec2<f32>,
    // Zero in the other views.
    is_shown: u32,
    padding: u32,
}

@group(1) @binding(11) var<uniform> cab: CabUniforms;

// Metres. Must match `is_in_cab` in rain_common.wgsl.
const CAB_LIGHT_HALF_WIDTH: f32 = 1.5;
const CAB_LIGHT_FLOOR: f32 = 1.0;
const CAB_LIGHT_CEILING: f32 = 4.1;

const CAB_GLASS_TRANSMISSION: f32 = 0.8;
// Metres under the edge of the desk over which its shade comes.
const DESK_EDGE_FADE: f32 = 0.04;

fn is_inside_cab(camera_relative_position: vec3<f32>) -> bool {
    if cab.is_shown == 0u {
        return false;
    }
    let position = vec4<f32>(camera_relative_position, 1.0);
    let height = dot(cab.body_y, position);
    let windscreen = cab.windows[0];
    let outward = cross(windscreen.across, windscreen.up);
    return abs(dot(cab.body_x, position)) < CAB_LIGHT_HALF_WIDTH
        && height > CAB_LIGHT_FLOOR
        && height < CAB_LIGHT_CEILING
        && dot(cab.body_z, position) > 0.0
        && dot(camera_relative_position - windscreen.corner, outward) < 0.0;
}

// Height, then distance to the front, in the axes of the body.
fn place_in_cab(camera_relative_position: vec3<f32>) -> vec2<f32> {
    let position = vec4<f32>(camera_relative_position, 1.0);
    return vec2<f32>(dot(cab.body_y, position), dot(cab.body_z, position));
}

// Whether the desk leaves the way free between two places, from 0 to 1. It goes from its edge to the
// front of the cab.
fn open_over_desk(start: vec2<f32>, end: vec2<f32>) -> f32 {
    let height_to_desk = cab.desk_edge.x - start.x;
    if height_to_desk <= 0.0 {
        return 1.0;
    }
    let crossing =
        mix(start.y, end.y, saturate(height_to_desk / max(end.x - start.x, 0.001)));
    let open = smoothstep(-0.35, 0.35, cab.desk_edge.y - crossing);
    // The top of the desk may be as high as its edge: a sharp limit would make it flicker.
    return mix(1.0, open, smoothstep(0.005, DESK_EDGE_FADE, height_to_desk));
}

// Share of a beam of light that goes through the windows, from 0 to 1. It starts from a place in the cab
// and grows by `spread` metres on each side for each metre.
fn share_through_windows(place: vec3<f32>, direction: vec3<f32>, spread: f32) -> f32 {
    let start = place_in_cab(place);
    var share = 0.0;
    for (var index = 0u; index < 3u; index++) {
        let window = cab.windows[index];
        let outward = cross(window.across, window.up);
        let facing = dot(direction, outward);
        let distance_to_plane = dot(window.corner - place, outward);
        if facing <= 0.01 || distance_to_plane <= 0.0 {
            continue;
        }
        let metres = distance_to_plane / facing;
        let hit = place + direction * metres;
        let from_corner = hit - window.corner;
        let on_window = vec2<f32>(dot(from_corner, window.across), dot(from_corner, window.up));
        let size = vec2<f32>(window.width, window.height);
        let reach = 0.005 + metres * spread;
        let covered = clamp(on_window + reach, vec2<f32>(0.0), size)
            - clamp(on_window - reach, vec2<f32>(0.0), size);
        share += covered.x * covered.y / (4.0 * reach * reach)
            * open_over_desk(start, place_in_cab(hit));
    }
    return min(share, 1.0);
}
