// The opaque surface of a pixel, for the passes that light it again after lighting.wgsl. The images
// are in the same order.

@group(2) @binding(0) var base_color_image: texture_2d<f32>;
@group(2) @binding(1) var normal_image: texture_2d<f32>;
@group(2) @binding(2) var material_image: texture_2d<f32>;
@group(2) @binding(3) var depth_image: texture_depth_2d;
@group(2) @binding(4) var ambient_occlusion_image: texture_2d<f32>;

struct LitSurface {
    position: vec3<f32>,
    normal: vec3<f32>,
    // Black for a surface that emits light, which reflects like black glass.
    base_color: vec3<f32>,
    // Of leaves.
    transmission: f32,
    metallic: f32,
    roughness: f32,
    ambient_occlusion: f32,
<<<<<<< HEAD
    is_in_saloon: bool,
=======
    // With the occlusion painted on the material, which only dims the light coming from everywhere.
    ambient_visibility: f32,
>>>>>>> look_surfaces
}

// Not for the sky, whose depth is zero.
fn read_surface(pixel: vec2<i32>, depth: f32) -> LitSurface {
    let base_color = textureLoad(base_color_image, pixel, 0);
    let material = textureLoad(material_image, pixel, 0);
    let flags = u32(material.w * 255.0 + 0.5);
    let is_emissive = (flags & FLAG_EMISSIVE) != 0u;
    var surface: LitSurface;
    surface.position =
        camera_relative_position((vec2<f32>(pixel) + 0.5) / frame.resolution, depth);
    surface.normal = decode_normal(textureLoad(normal_image, pixel, 0).xy);
    surface.base_color = select(base_color.rgb, vec3<f32>(0.0), is_emissive);
    surface.transmission = base_color.a;
    // For leaves, this holds how deep they are in the crown.
    surface.metallic = select(material.y, 0.0, base_color.a > 0.0);
    surface.roughness = material.x;
    surface.ambient_occlusion = textureLoad(ambient_occlusion_image, pixel, 0).r;
<<<<<<< HEAD
    surface.is_in_saloon = (flags & FLAG_IN_SALOON) != 0u;
=======
    surface.ambient_visibility = min(surface.ambient_occlusion, painted_visibility(flags));
>>>>>>> look_surfaces
    return surface;
}

// Share of the light of a surface that the haze and the fog let through.
fn air_transmittance(camera_relative_position: vec3<f32>) -> vec3<f32> {
    return max(
        aerial_perspective(vec3<f32>(1.0), camera_relative_position)
            - aerial_perspective(vec3<f32>(0.0), camera_relative_position),
        vec3<f32>(0.0),
    );
}
