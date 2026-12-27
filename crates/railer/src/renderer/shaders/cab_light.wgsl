// Light inside the driving cab: it only comes through the windscreen and the side windows, then from
// one wall to the other. The sun itself has its shadows, like everywhere else. To be used with
// cab_space.wgsl, surface_lighting.wgsl, and sky_visibility.wgsl and weather_light.wgsl or
// uniform_sky.wgsl.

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
    // The rougher the surface, the wider the part of the window that it reflects.
    let seen = share_through_windows(place, direction, roughness * roughness);
    let landscape =
        sky_reflection(direction, roughness) * surroundings_towards(direction, outside);
    return mix(
        bounce * (CAB_REFLECTED_LINING / PI),
        landscape * CAB_GLASS_TRANSMISSION,
        seen,
    );
}
