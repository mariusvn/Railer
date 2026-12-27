// The sun seen through leaves. To be used after shadows.wgsl and the sky.

// `transmission` is the fourth channel of the base colour in the geometry buffer: the share of the
// light that goes through the leaves, zero for everything else.
fn light_through_leaves(
    camera_relative_position: vec3<f32>,
    normal: vec3<f32>,
    base_color: vec3<f32>,
    transmission: f32,
    pixel: vec2<u32>,
) -> vec3<f32> {
    let direction_to_sun = frame.direction_to_sun.xyz;
    let normal_dot_sun = dot(normal, direction_to_sun);
    // The normal is that of the crown: some of its leaves show their back even on its lit side.
    let share = saturate((0.35 - normal_dot_sun) / 1.35);
    if share <= 0.0 {
        return vec3<f32>(0.0);
    }
    // The shadows need a normal on the side of the sun.
    let lit_normal =
        normalize(normal + direction_to_sun * max(0.3 - normal_dot_sun, 0.0) + vec3<f32>(0.0, 0.0001, 0.0));
    let sun_visible = sun_visibility(camera_relative_position, lit_normal, pixel);
    // Leaves absorb more blue than they reflect: seen against the sun, they are yellower.
    let transmitted_color = base_color * vec3<f32>(1.25, 1.35, 0.5);
    return transmitted_color / PI * sun_color() * share * transmission * sun_visible;
}
