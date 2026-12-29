// Drops on the windows of the cab. They are fixed to the glass, so they are drawn after temporal
// anti-aliasing and motion blur, which would follow the landscape behind them.

@group(2) @binding(1) var color_image: texture_2d<f32>;
@group(2) @binding(2) var depth_image: texture_depth_2d;

// Seconds, for a place where the wiper never goes.
const NEVER_WIPED: f32 = 1000000.0;
const WIPER_PLACES: f32 = 64.0;

// Drops that stay where they land, until others take their place.
const RESTING_SECONDS: f32 = 9.0;
// Metres. Drops that run follow columns, one after the other.
const COLUMN_WIDTH: f32 = 0.045;
const RUNNING_SPACING: f32 = 0.4;
const LONGEST_TRAIL: f32 = 0.12;
// Speed from which the trail is that long.
const FULL_TRAIL_SPEED: f32 = 0.1;
// How far the drops spread sideways while they climb, per metre and for each metre per second.
const FANNING: f32 = 0.9;

// Radians by which the edge of a drop bends the view.
const LENS_BEND: f32 = 0.22;

struct Drop {
    // From the middle of the drop, whose edge is at 1.
    place: vec2<f32>,
    // Share of the pixel that it covers.
    coverage: f32,
}

fn no_drop() -> Drop {
    return Drop(vec2<f32>(0.0), 0.0);
}

fn drop_at(place: vec2<f32>, radius: f32, pixel_size: f32) -> Drop {
    let distance = length(place);
    let softness = min(pixel_size / max(radius, 0.0001), 1.0);
    let visible_share = min(radius * radius / (pixel_size * pixel_size), 1.0);
    let coverage = visible_share * (1.0 - smoothstep(1.0 - softness, 1.0 + 0.5 * softness, distance));
    return Drop(place, coverage);
}

fn larger_drop(first: Drop, second: Drop) -> Drop {
    if second.coverage > first.coverage {
        return second;
    }
    return first;
}

// `place` is in metres from the corner of the windscreen. The blade turns around its pivot: it goes
// over this place when the point of the blade as far from the pivot does.
fn seconds_since_wiped(place: vec2<f32>) -> f32 {
    let from_pivot = rain.wiper_corner + rain.wiper_across * place.x + rain.wiper_up * place.y;
    let blade = rain.blade_end - rain.blade_start;
    let a = dot(blade, blade);
    let b = dot(rain.blade_start, blade);
    let c = dot(rain.blade_start, rain.blade_start) - dot(from_pivot, from_pivot);
    let discriminant = b * b - a * c;
    if discriminant < 0.0 {
        return NEVER_WIPED;
    }
    let along = (sqrt(discriminant) - b) / a;
    if along < 0.0 || along > 1.0 {
        return NEVER_WIPED;
    }
    let parked = rain.blade_start + blade * along;
    let turn = atan2(
        parked.x * from_pivot.y - parked.y * from_pivot.x,
        dot(parked, from_pivot),
    );
    let share = turn / rain.wiper_sweep;
    if share < 0.0 || share > 1.0 {
        return NEVER_WIPED;
    }
    let slice = min(u32(share * WIPER_PLACES), 63u);
    return rain.seconds_since_wiped[slice / 4u][slice % 4u];
}

fn resting_drop(place: vec2<f32>, cell_size: f32, pane: u32, pixel_size: f32) -> Drop {
    let position = place / cell_size;
    let cell = vec2<u32>(position);
    let seed = pane * 8u + u32(cell_size * 1000.0) * 64u;
    let phase = rain_random(vec4<u32>(cell, seed, 1u)).x;
    let life = rain.seconds / RESTING_SECONDS + phase;
    let random = rain_random(vec4<u32>(cell, seed, 2u + u32(life)));
    let age = fract(life);
    // Once the rain is over, what is left dries with everything else.
    let share = 0.8 * max(rain.amount, 0.5 * rain.wetness);
    if random.x > share {
        return no_drop();
    }
    let size = random.y * random.y;
    // Lands in a tenth of a second, and shrinks at the end.
    let growth = smoothstep(0.0, 0.012, age) * (1.0 - smoothstep(0.85, 1.0, age));
    let radius = cell_size * mix(0.1, 0.3, size) * growth;
    if radius <= 0.0 {
        return no_drop();
    }
    let center = (vec2<f32>(cell) + 0.3 + 0.4 * random.zw) * cell_size;
    if pane == 0u && age * RESTING_SECONDS > seconds_since_wiped(center) {
        return no_drop();
    }
    return drop_at((place - center) / radius, radius, pixel_size);
}

// `place` is across, then along the way the drops go when `speed` is positive.
fn running_drop(
    place: vec2<f32>,
    travel: f32,
    speed: f32,
    wiped_seconds: f32,
    pane: u32,
    pixel_size: f32,
) -> Drop {
    let column = floor(place.x / COLUMN_WIDTH);
    let column_seed = bitcast<u32>(i32(column));
    let column_random = rain_random(vec4<u32>(column_seed, pane, 3u, 5u));
    let steps = (place.y - travel * (0.6 + 0.8 * column_random.w)) / RUNNING_SPACING
        + column_random.y;
    let random =
        rain_random(vec4<u32>(column_seed, bitcast<u32>(i32(floor(steps))), pane, 7u));
    // After the wiper, they take a moment to gather again.
    let growth = saturate(wiped_seconds / 0.7 - random.z * 2.0);
    if random.x > 0.75 * rain.amount || growth <= 0.0 {
        return no_drop();
    }
    let radius = mix(0.0025, 0.0045, random.w) * growth;
    let turns = place.y * vec2<f32>(23.0, 61.0) + column_random.yz * 2.0 * PI;
    let line = (column + 0.5 + (column_random.x - 0.5) * 0.4) * COLUMN_WIDTH
        + dot(sin(turns), vec2<f32>(0.004, 0.002));
    let offset = vec2<f32>(
        place.x - line,
        (fract(steps) - 0.35 - 0.3 * random.y) * RUNNING_SPACING,
    );
    let head = drop_at(offset / vec2<f32>(radius, radius * 1.3), radius, pixel_size);

    let trail_length = LONGEST_TRAIL * saturate(abs(speed) / FULL_TRAIL_SPEED);
    let behind = select(offset.y, -offset.y, speed >= 0.0);
    if behind <= 0.0 || behind >= trail_length {
        return head;
    }
    let trail_radius = 0.5 * radius * (1.0 - behind / trail_length);
    var trail = drop_at(vec2<f32>(offset.x / max(trail_radius, 0.0001), 0.0), trail_radius, pixel_size);
    trail.coverage *= 0.7;
    return larger_drop(head, trail);
}

fn largest_drop(pane_index: u32, pane: WindowPane, place: vec2<f32>, pixel_size: f32) -> Drop {
    let drop = larger_drop(
        resting_drop(place, 0.011, pane_index, pixel_size),
        resting_drop(place, 0.021, pane_index, pixel_size),
    );
    if pane_index == 0u {
        // Away from the middle while they climb.
        let spread = 1.0 + FANNING * max(rain.climb_speed, 0.0) * place.y;
        let across = (place.x - 0.5 * pane.width) / spread;
        return larger_drop(drop, running_drop(
            vec2<f32>(across, place.y),
            rain.climb_distance,
            rain.climb_speed,
            seconds_since_wiped(place),
            pane_index,
            pixel_size,
        ));
    }
    let along = select(rain.side_directions.zw, rain.side_directions.xy, pane_index == 1u);
    let sideways = vec2<f32>(-along.y, along.x);
    let from_middle = place - 0.5 * vec2<f32>(pane.width, pane.height);
    let streak = running_drop(
        vec2<f32>(dot(from_middle, sideways), dot(from_middle, along)),
        rain.side_distance,
        FULL_TRAIL_SPEED,
        NEVER_WIPED,
        pane_index,
        pixel_size,
    );
    let streak_place = sideways * streak.place.x + along * streak.place.y;
    return larger_drop(drop, Drop(streak_place, streak.coverage));
}

// What is seen outside in a direction, or `fallback` where the cab hides it.
fn view_through(direction: vec3<f32>, pane_distance: f32, fallback: vec3<f32>) -> vec3<f32> {
    let clip = frame.view_projection * vec4<f32>(direction, 0.0);
    if clip.w <= 0.01 {
        return fallback;
    }
    let uv = clip.xy / clip.w * vec2<f32>(0.5, -0.5) + 0.5;
    let inside_uv = clamp(uv, vec2<f32>(0.0), vec2<f32>(0.9999));
    let depth_pixel = vec2<i32>(inside_uv * frame.resolution);
    if linear_depth(textureLoad(depth_image, depth_pixel, 0)) < pane_distance {
        return fallback;
    }
    let size = vec2<f32>(textureDimensions(color_image));
    return textureLoad(color_image, vec2<i32>(inside_uv * size), 0).rgb;
}

@fragment
fn fragment_windscreen(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(position.xy);
    let color = textureLoad(color_image, pixel, 0).rgb;
    // The jitter is no longer in the image.
    let uv = position.xy / vec2<f32>(textureDimensions(color_image));
    let ray = view_ray(uv + frame.jitter / frame.resolution);

    var pane_index = 3u;
    var pane_distance = 0.0;
    var place = vec2<f32>(0.0);
    var facing = 0.0;
    for (var index = 0u; index < 3u; index++) {
        let candidate = rain.panes[index];
        let outward = cross(candidate.across, candidate.up);
        let candidate_facing = dot(ray, outward);
        // Along the axis of the camera.
        let candidate_distance = dot(candidate.corner, outward) / max(candidate_facing, 0.0001);
        let from_corner = ray * candidate_distance - candidate.corner;
        let candidate_place =
            vec2<f32>(dot(from_corner, candidate.across), dot(from_corner, candidate.up));
        if candidate_facing > 0.0 && candidate_distance > 0.0
            && all(candidate_place > vec2<f32>(0.0))
            && all(candidate_place < vec2<f32>(candidate.width, candidate.height))
        {
            pane_index = index;
            pane_distance = candidate_distance;
            place = candidate_place;
            facing = candidate_facing;
        }
    }
    if pane_index == 3u {
        return vec4<f32>(color, 1.0);
    }

    // The desk and the frame hide the glass. Several pixels are read, since the depth still moves
    // with the jitter.
    let depth_pixel = vec2<i32>(uv * frame.resolution);
    var visible_share = 0.0;
    var neighbours = array<vec2<i32>, 5>(
        vec2<i32>(0, 0),
        vec2<i32>(1, 0),
        vec2<i32>(-1, 0),
        vec2<i32>(0, 1),
        vec2<i32>(0, -1),
    );
    for (var index = 0; index < 5; index++) {
        let neighbour = clamp(depth_pixel + neighbours[index], vec2<i32>(0), vec2<i32>(frame.resolution) - 1);
        if linear_depth(textureLoad(depth_image, neighbour, 0)) > pane_distance {
            visible_share += 0.2;
        }
    }
    if visible_share <= 0.0 {
        return vec4<f32>(color, 1.0);
    }

    let pane = rain.panes[pane_index];
    let pixel_size = pane_distance * pixel_angle() / max(facing / length(ray), 0.3);
    let drop = largest_drop(pane_index, pane, place, pixel_size);
    if drop.coverage <= 0.0 {
        return vec4<f32>(color, 1.0);
    }
    // A drop shows the view upside down. Four directions, since it holds much of the view in a few
    // pixels.
    var seen = vec3<f32>(0.0);
    for (var index = 0u; index < 4u; index++) {
        let spread = vec2<f32>(f32(index & 1u), f32(index >> 1u)) - 0.5;
        let bend = (spread * 0.5 - drop.place) * LENS_BEND * length(ray);
        seen += 0.25 * view_through(ray + pane.across * bend.x + pane.up * bend.y, pane_distance, color);
    }
    let squared_distance = dot(drop.place, drop.place);
    let edge_shade = 1.0 - 0.35 * min(squared_distance * squared_distance, 1.0);
    return vec4<f32>(mix(color, seen * edge_shade, drop.coverage * visible_share), 1.0);
}
