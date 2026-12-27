const GROUND_TILE_SIZE: f32 = 1000.0;
const GROUND_COLOR = vec3<f32>(0.20, 0.19, 0.165);
const GRID_COLOR = vec3<f32>(0.62, 0.62, 0.58);

// Colours of the light, with a luminance of 1.
const SUN_TINT = vec3<f32>(1.072, 0.992, 0.870);
const SKY_TINT = vec3<f32>(0.799, 1.027, 1.331);
const PI: f32 = 3.14159265;

struct FrameUniforms {
    view_projection: mat4x4<f32>,
    direction_to_sun: vec4<f32>,
    // Already exposed.
    sky_color: vec4<f32>,
    // From cd/m2 to the values of the HDR image, where 1 is the brightest white of a camera.
    exposure: f32,
    // Lux, facing the sun.
    sun_illuminance: f32,
    // Lux, on the ground.
    sky_illuminance: f32,
    grid_strength: f32,
    // Tile corners relative to the camera.
    ground_tile_offsets: array<vec4<f32>, 25>,
}

@group(0) @binding(0) var<uniform> frame: FrameUniforms;

// Luminance coming from the sky and from the lit ground, in cd/m2.
fn hemisphere_light(direction: vec3<f32>) -> vec3<f32> {
    let sky_light = SKY_TINT * frame.sky_illuminance / PI;
    let sun_light = SUN_TINT * frame.sun_illuminance / PI * max(frame.direction_to_sun.y, 0.0);
    let ground_light = GROUND_COLOR * (sky_light + sun_light);
    return mix(ground_light, sky_light, direction.y * 0.5 + 0.5);
}

// Exposed luminance of a surface: diffuse, plus GGX specular. The usual 1/pi of both is in the
// light of the sun.
fn shade(
    camera_relative_position: vec3<f32>,
    normal: vec3<f32>,
    base_color: vec3<f32>,
    metallic: f32,
    material_roughness: f32,
) -> vec3<f32> {
    let direction_to_camera = normalize(-camera_relative_position);
    let direction_to_sun = frame.direction_to_sun.xyz;
    let half_direction = normalize(direction_to_camera + direction_to_sun);

    let normal_dot_sun = max(dot(normal, direction_to_sun), 0.0);
    let normal_dot_camera = max(dot(normal, direction_to_camera), 0.0001);
    let normal_dot_half = max(dot(normal, half_direction), 0.0);
    let camera_dot_half = saturate(dot(direction_to_camera, half_direction));

    let roughness = clamp(material_roughness, 0.08, 1.0);
    let alpha = roughness * roughness;
    let alpha_squared = alpha * alpha;
    let diffuse_color = base_color * (1.0 - metallic);
    let specular_color = mix(vec3<f32>(0.04), base_color, metallic);

    let distribution_base = normal_dot_half * normal_dot_half * (alpha_squared - 1.0) + 1.0;
    let distribution = alpha_squared / (distribution_base * distribution_base);
    let visibility = 0.5 / (
        normal_dot_sun * sqrt(normal_dot_camera * normal_dot_camera * (1.0 - alpha_squared) + alpha_squared)
        + normal_dot_camera * sqrt(normal_dot_sun * normal_dot_sun * (1.0 - alpha_squared) + alpha_squared)
    );
    let sun_fresnel = specular_color + (1.0 - specular_color) * pow(1.0 - camera_dot_half, 5.0);
    let sun = (diffuse_color * (1.0 - sun_fresnel) + distribution * visibility * sun_fresnel)
        * SUN_TINT * frame.sun_illuminance / PI * normal_dot_sun;

    let grazing_color = max(vec3<f32>(1.0 - roughness), specular_color);
    let sky_fresnel = specular_color
        + (grazing_color - specular_color) * pow(1.0 - min(normal_dot_camera, 1.0), 5.0);
    let reflected_direction = reflect(-direction_to_camera, normal);
    let sky = diffuse_color * hemisphere_light(normal)
        + sky_fresnel * hemisphere_light(reflected_direction);

    return (sun + sky) * frame.exposure;
}

struct MeshVertex {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) transform_x: vec4<f32>,
    @location(3) transform_y: vec4<f32>,
    @location(4) transform_z: vec4<f32>,
    @location(5) transform_translation: vec4<f32>,
    @location(6) base_color: vec3<f32>,
    @location(7) metallic_roughness: vec2<f32>,
}

struct MeshFragment {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) camera_relative_position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) @interpolate(flat) base_color: vec3<f32>,
    @location(3) @interpolate(flat) metallic_roughness: vec2<f32>,
}

@vertex
fn vertex_mesh(vertex: MeshVertex) -> MeshFragment {
    let transform = mat4x4<f32>(
        vertex.transform_x,
        vertex.transform_y,
        vertex.transform_z,
        vertex.transform_translation,
    );
    let camera_relative_position = transform * vec4<f32>(vertex.position, 1.0);

    // The cofactor matrix is the inverse transpose, up to a scale whose sign is the determinant's.
    let axis_x = vertex.transform_x.xyz;
    let axis_y = vertex.transform_y.xyz;
    let axis_z = vertex.transform_z.xyz;
    let cofactors = mat3x3<f32>(cross(axis_y, axis_z), cross(axis_z, axis_x), cross(axis_x, axis_y));
    let determinant_sign = sign(dot(axis_x, cofactors[0]));

    var fragment: MeshFragment;
    fragment.clip_position = frame.view_projection * camera_relative_position;
    fragment.camera_relative_position = camera_relative_position.xyz;
    fragment.normal = normalize(cofactors * vertex.normal) * determinant_sign;
    fragment.base_color = vertex.base_color;
    fragment.metallic_roughness = vertex.metallic_roughness;
    return fragment;
}

@fragment
fn fragment_mesh(
    fragment: MeshFragment,
    @builtin(front_facing) front_facing: bool,
) -> @location(0) vec4<f32> {
    let outward_normal = normalize(fragment.normal);
    let normal = select(-outward_normal, outward_normal, front_facing);
    let light = shade(
        fragment.camera_relative_position,
        normal,
        fragment.base_color,
        fragment.metallic_roughness.x,
        fragment.metallic_roughness.y,
    );
    return vec4<f32>(light, 1.0);
}

struct GroundFragment {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) camera_relative_position: vec3<f32>,
    @location(1) tile_position: vec2<f32>,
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
    let tile_position = corners[vertex_index] * GROUND_TILE_SIZE;

    var fragment: GroundFragment;
    fragment.camera_relative_position = frame.ground_tile_offsets[tile_index].xyz
        + vec3<f32>(tile_position.x, 0.0, tile_position.y);
    fragment.clip_position =
        frame.view_projection * vec4<f32>(fragment.camera_relative_position, 1.0);
    fragment.tile_position = tile_position;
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
fn fragment_ground(fragment: GroundFragment) -> @location(0) vec4<f32> {
    let pixel_size = max(fwidth(fragment.tile_position), vec2<f32>(0.0001));
    let one_metre_lines = grid_coverage(fragment.tile_position, pixel_size, 1.0, 0.03) * 0.4;
    let ten_metre_lines = grid_coverage(fragment.tile_position, pixel_size, 10.0, 0.10);
    let base_color = mix(
        GROUND_COLOR,
        GRID_COLOR,
        max(one_metre_lines, ten_metre_lines) * frame.grid_strength,
    );

    let light = shade(
        fragment.camera_relative_position,
        vec3<f32>(0.0, 1.0, 0.0),
        base_color,
        0.0,
        0.95,
    );
    // The nearest tile edge is at least 2 km away.
    let sky_fade = smoothstep(300.0, 1800.0, length(fragment.camera_relative_position));
    return vec4<f32>(mix(light, frame.sky_color.rgb, sky_fade), 1.0);
}
