// Lights each pixel of the geometry buffer once, and draws the sky behind it.

@group(3) @binding(0) var base_color_image: texture_2d<f32>;
@group(3) @binding(1) var normal_image: texture_2d<f32>;
@group(3) @binding(2) var material_image: texture_2d<f32>;
@group(3) @binding(3) var depth_image: texture_depth_2d;
@group(3) @binding(4) var ambient_occlusion_image: texture_2d<f32>;
@group(3) @binding(5) var contact_shadow_image: texture_2d<f32>;

// Leaves point everywhere and hide one another: they do not shine together like the smooth crown or
// meadow whose normal they have, which would be white against the sun.
const LEAF_SHINE: f32 = 0.3;

// Of the lamps of the trains and of the rooms, with a luminance near 1.
const LAMP_TINT = vec3<f32>(1.1, 0.99, 0.8);

// Lamps on a ceiling, which light the floor more than what faces down.
fn room_light(flags: u32, normal: vec3<f32>, ambient_occlusion: f32) -> vec3<f32> {
    if (flags & FLAG_LIT_BY_LAMPS) == 0u {
        return vec3<f32>(1.0);
    }
    return LAMP_TINT * (0.8 + 0.2 * normal.y) * ambient_occlusion;
}

@fragment
fn fragment_lighting(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(position.xy);
    let pixel_uv = position.xy / frame.resolution;
    let depth = textureLoad(depth_image, pixel, 0);
    if depth <= 0.0 {
        let direction = normalize(view_ray(pixel_uv));
        let sky = sky_radiance(direction) + sun_disc(direction);
        return vec4<f32>(fog_over_sky(sky, direction), 1.0);
    }

    let surface_position = camera_relative_position(pixel_uv, depth);
    let normal = decode_normal(textureLoad(normal_image, pixel, 0).xy);
    let surface = textureLoad(base_color_image, pixel, 0);
    let base_color = surface.rgb;
    let material = textureLoad(material_image, pixel, 0);
    let flags = u32(material.w * 255.0 + 0.5);
    let is_emissive = (flags & FLAG_EMISSIVE) != 0u;

    let sun_visible = sun_visibility(surface_position, normal, vec2<u32>(position.xy))
        * textureLoad(contact_shadow_image, pixel, 0).r;
    let is_leaf = surface.a > 0.0;
    // Distant grass turns little by little into plain ground.
    let leaf_share = saturate(surface.a * 4.0);
    // The darkest of the two: they mostly see the same corners.
    var ambient_occlusion =
        min(textureLoad(ambient_occlusion_image, pixel, 0).r, painted_visibility(flags));
    var metallic = material.y;
    if is_leaf {
        // Their colour already holds the shade of the closest leaves, and `material.y` that of the crown.
        ambient_occlusion = mix(ambient_occlusion, 1.0, 0.5 * leaf_share) * (1.0 - material.y);
        metallic = 0.0;
    }
    let light = reflect_light(
        surface_position,
        normal,
        select(base_color, vec3<f32>(0.0), is_emissive),
        metallic,
        material.x,
        sun_visible,
        ambient_occlusion,
        surroundings_of_surface(surface_position, normal, (flags & FLAG_IN_SALOON) != 0u),
    );
    var color = light.diffuse + light.specular * mix(1.0, LEAF_SHINE, leaf_share);
    if is_leaf {
        color += (1.0 - material.y)
            * light_through_leaves(surface_position, normal, base_color, surface.a, vec2<u32>(position.xy));
    }
    if flags != 0u {
        color += base_color * decode_luminance(material.z) * frame.exposure
            * room_light(flags, normal, ambient_occlusion);
    }
    let dark_share = dark_air(surface_position, position.xy);
    return vec4<f32>(aerial_perspective(color, surface_position, dark_share), 1.0);
}
