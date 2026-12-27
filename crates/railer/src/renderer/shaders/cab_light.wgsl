// Light inside the driving cab: it only comes through the windscreen and the side windows, then from
// one wall to the other. The sun itself has its shadows, like everywhere else. Must match
// renderer/cab_light.rs. To be used after sky_visibility.wgsl and weather_light.wgsl, or uniform_sky.wgsl,
// and with surface_lighting.wgsl.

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
// Average reflectance inside: light walls and ceiling, a dark desk and floor, all a little warm. Then
// the surface of all of it, in square metres.
const CAB_LINING = vec3<f32>(0.62, 0.6, 0.56);
const CAB_SURFACE: f32 = 34.0;
// The rear wall and the ceiling face the windscreen: more of the light comes back from there.
const CAB_REAR_LIGHT: f32 = 0.5;
// Of what is left of this light under the desk.
const CAB_LIGHT_UNDER_DESK: f32 = 0.35;
// The seat and the driver, which the desk and its glass reflect, are darker than the walls.
const CAB_REFLECTED_LINING: f32 = 0.5;
// Metres from the windscreen to the place whose surroundings are those of the cab.
const CAB_OUTSIDE_DISTANCE: f32 = 2.0;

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

fn window_middle(window: CabWindow) -> vec3<f32> {
    return window.corner
        + window.across * window.width * 0.5
        + window.up * window.height * 0.5;
}

// In front of the windscreen: a tunnel or a shed darkens the whole cab.
fn surroundings_of_cab() -> Surroundings {
    let windscreen = cab.windows[0];
    let outward = cross(windscreen.across, windscreen.up);
    return surroundings(
        window_middle(windscreen) + outward * CAB_OUTSIDE_DISTANCE,
        vec3<f32>(0.0),
    );
}

// Average luminances seen through a window.
struct WindowLuminance {
    sky: vec3<f32>,
    ground: vec3<f32>,
}

fn window_luminance(outward: vec3<f32>, outside: Surroundings) -> WindowLuminance {
    let above = clamp(outward.y * 0.5 + 0.5, 0.1, 1.0);
    let ground = sky_irradiance(vec3<f32>(0.0, -1.0, 0.0)) * outside.ground;
    let received = ambient_irradiance(outward, outside.sky, outside.ground);
    let from_sky = max(received - ground * (1.0 - above), vec3<f32>(0.0));
    return WindowLuminance(from_sky / (above * PI), ground / PI);
}

// Illuminance from the walls, once the light of the windows and of the sun has gone from one to the
// other.
fn cab_bounce(outside: Surroundings) -> vec3<f32> {
    let sun = sun_color() * frame.weather.direct_sun_share * outside.ground;
    var entering = vec3<f32>(0.0);
    for (var index = 0u; index < 3u; index++) {
        let window = cab.windows[index];
        let outward = cross(window.across, window.up);
        entering += window.width * window.height * (
            ambient_irradiance(outward, outside.sky, outside.ground)
                + sun * max(dot(outward, frame.direction_to_sun.xyz), 0.0)
        );
    }
    return entering * CAB_GLASS_TRANSMISSION * CAB_LINING / (CAB_SURFACE * (1.0 - CAB_LINING));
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
    return smoothstep(-0.35, 0.35, cab.desk_edge.y - crossing);
}

// Of an edge seen from the origin, between two unit vectors: its angle, along the normal of its plane.
fn edge_vector(first: vec3<f32>, second: vec3<f32>) -> vec3<f32> {
    let normal = cross(first, second);
    let sine = length(normal);
    return normal * (atan2(sine, dot(first, second)) / max(sine, 0.00001));
}

// Share of the light of a surface that comes from a part of a window, between two heights along it. Exact
// for a surface that sees the whole of it (Lambert, 1760), and that of a sphere as large when it is cut by
// the horizon of the surface (Heitz and Hill, 2017).
fn window_share(
    window: CabWindow,
    place: vec3<f32>,
    normal: vec3<f32>,
    bottom: f32,
    top: f32,
) -> f32 {
    if top - bottom < 0.001 {
        return 0.0;
    }
    let start = window.corner - place;
    let across = window.across * window.width;
    let first = normalize(start + window.up * bottom);
    let second = normalize(start + window.up * bottom + across);
    let third = normalize(start + window.up * top + across);
    let fourth = normalize(start + window.up * top);
    let toward_window = (edge_vector(first, second) + edge_vector(second, third)
        + edge_vector(third, fourth) + edge_vector(fourth, first)) / (2.0 * PI);
    let size = length(toward_window);
    return max((size * size + dot(toward_window, normal)) / (size + 1.0), 0.0);
}

fn cab_irradiance(
    place: vec3<f32>,
    normal: vec3<f32>,
    outside: Surroundings,
    bounce: vec3<f32>,
) -> vec3<f32> {
    let start = place_in_cab(place);
    var from_windows = vec3<f32>(0.0);
    for (var index = 0u; index < 3u; index++) {
        let window = cab.windows[index];
        let outward = cross(window.across, window.up);
        let open_share = open_over_desk(start, place_in_cab(window_middle(window)));
        if open_share <= 0.0 || dot(window.corner - place, outward) <= 0.0 {
            continue;
        }
        let luminance = window_luminance(outward, outside);
        // The horizon is as high as the place.
        let horizon =
            clamp((place.y - window.corner.y) / max(window.up.y, 0.01), 0.0, window.height);
        from_windows += open_share * PI * (
            luminance.ground * window_share(window, place, normal, 0.0, horizon)
                + luminance.sky * window_share(window, place, normal, horizon, window.height)
        );
    }
    // Up and to the rear.
    let toward_walls = cab.body_y.xyz * 0.507 - cab.body_z.xyz * 0.862;
    let over_desk = open_over_desk(start, cab.desk_edge + vec2<f32>(1.1, -0.65));
    let from_walls = bounce * (1.0 + CAB_REAR_LIGHT * dot(normal, toward_walls))
        * mix(CAB_LIGHT_UNDER_DESK, 1.0, over_desk);
    return from_windows * CAB_GLASS_TRANSMISSION + from_walls;
}

// Luminance seen in a reflected direction: what is outside if it goes through a window, whose edges are
// as soft as the surface is rough, or else the walls.
fn cab_reflection(
    place: vec3<f32>,
    direction: vec3<f32>,
    roughness: f32,
    outside: Surroundings,
    bounce: vec3<f32>,
) -> vec3<f32> {
    let start = place_in_cab(place);
    var seen = 0.0;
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
        let reach = 0.005 + metres * roughness * roughness;
        let covered = clamp(on_window + reach, vec2<f32>(0.0), size)
            - clamp(on_window - reach, vec2<f32>(0.0), size);
        seen += covered.x * covered.y / (4.0 * reach * reach)
            * open_over_desk(start, place_in_cab(hit));
    }
    let landscape =
        sky_reflection(direction, roughness) * surroundings_towards(direction, outside);
    return mix(
        bounce * (CAB_REFLECTED_LINING / PI),
        landscape * CAB_GLASS_TRANSMISSION,
        min(seen, 1.0),
    );
}
