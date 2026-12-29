// Flat ground, until the terrain exists.

const GROUND_COLOR = vec3<f32>(0.20, 0.19, 0.165);
const GRID_COLOR = vec3<f32>(0.62, 0.62, 0.58);

struct GroundUniforms {
    // Corner of the first tile, relative to the camera.
    first_corner: vec3<f32>,
    grid_strength: f32,
    // Metres.
    tile_size: f32,
    tiles_per_side: u32,
}

@group(1) @binding(0) var<uniform> ground: GroundUniforms;

struct GroundFragment {
    @builtin(position) position: vec4<f32>,
    @location(0) tile_position: vec2<f32>,
    @location(1) previous_position: vec3<f32>,
}

@vertex
fn vertex_ground(
    @builtin(vertex_index) vertex_index: u32,
    @builtin(instance_index) tile_index: u32,
) -> GroundFragment {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(1.0, 0.0),
    );
    let tile = vec2<f32>(
        f32(tile_index % ground.tiles_per_side),
        f32(tile_index / ground.tiles_per_side),
    );
    let horizontal_position = (tile + corners[vertex_index]) * ground.tile_size;
    let position = vec4<f32>(
        ground.first_corner + vec3<f32>(horizontal_position.x, 0.0, horizontal_position.y),
        1.0,
    );

    var fragment: GroundFragment;
    fragment.position = frame.jittered_view_projection * position;
    fragment.tile_position = corners[vertex_index] * ground.tile_size;
    fragment.previous_position = (frame.previous_view_projection * position).xyw;
    return fragment;
}

// All lengths in metres. A line thinner than a pixel is drawn one pixel wide but fainter, and
// disappears before two lines fall in the same pixel.
fn grid_coverage(
    tile_position: vec2<f32>,
    pixel_size: vec2<f32>,
    period: f32,
    line_width: f32,
) -> f32 {
    let distance_to_line = (0.5 - abs(fract(tile_position / period) - 0.5)) * period;
    let drawn_width = max(vec2<f32>(line_width), pixel_size);
    let coverage = 1.0 - smoothstep(
        (drawn_width - pixel_size) * 0.5,
        (drawn_width + pixel_size) * 0.5,
        distance_to_line,
    );
    let strength = line_width / drawn_width
        * (1.0 - smoothstep(vec2<f32>(0.25), vec2<f32>(0.5), pixel_size / period));
    let lines = coverage * strength;
    return max(lines.x, lines.y);
}

@fragment
fn fragment_ground(fragment: GroundFragment) -> GeometryOutput {
    let pixel_size = max(fwidth(fragment.tile_position), vec2<f32>(0.0001));
    let one_metre_lines = grid_coverage(fragment.tile_position, pixel_size, 1.0, 0.03) * 0.4;
    let ten_metre_lines = grid_coverage(fragment.tile_position, pixel_size, 10.0, 0.10);
    let lines = max(one_metre_lines, ten_metre_lines) * ground.grid_strength;

    var output: GeometryOutput;
    output.base_color = vec4<f32>(mix(GROUND_COLOR, GRID_COLOR, lines), 0.0);
    output.normal = encode_normal(vec3<f32>(0.0, 1.0, 0.0));
    output.material = vec4<f32>(0.95, 0.0, 0.0, 0.0);
    output.motion = motion_from(fragment.position.xy, fragment.previous_position);
    return output;
}
