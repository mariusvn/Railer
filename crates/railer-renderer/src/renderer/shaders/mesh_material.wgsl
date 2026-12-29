// What a mesh is made of at a pixel: the numbers of its material, its images, the painted ones if it
// has some, then the tiling relief of its surface. Comes after model_surfaces.wgsl.

// Of a colour towards white.
const HIGHLIGHT_STRENGTH: f32 = 0.12;
// Between these two, the tiling relief appears. It is stored in steps of half a degree, which cut what a
// polished thing reflects into stairs.
const POLISHED_ROUGHNESS: f32 = 0.12;
const GRAINED_ROUGHNESS: f32 = 0.32;

struct MeshMaterial {
    // With the opacity.
    base_color: vec4<f32>,
    // Outwards.
    normal: vec3<f32>,
    metallic: f32,
    roughness: f32,
    // Share of the light coming from everywhere that the painted occlusion leaves.
    visibility: f32,
}

// To be called before any branch.
fn mesh_material(fragment: MeshFragment) -> MeshMaterial {
    let outward_normal = normalize(fragment.normal);
    let axes = surface_axes(fragment, outward_normal);
    let surface = apply_surface(fragment, axes);
    let uv = fragment.texture_coordinates;
    let uv_change_x = dpdx(uv);
    let uv_change_y = dpdy(uv);
    let color_index = fragment.texture_index & TEXTURE_PLACE_MASK;
    let texture_color = sample_base_color(color_index, uv);

    var material: MeshMaterial;
    material.base_color = fragment.base_color * texture_color;
    material.metallic = fragment.material.x;
    material.visibility = 1.0;
    var roughness = fragment.material.y;
    var gradient = vec3<f32>(0.0);
    let details_index = (fragment.texture_index >> TEXTURE_PLACE_BITS) & TEXTURE_PLACE_MASK;
    if details_index != 0u {
        // Another image can replace the painted colour, but not the occlusion that comes with it.
        let occlusion_index = fragment.texture_index >> (2u * TEXTURE_PLACE_BITS);
        material.visibility = texture_color.a;
        if occlusion_index != color_index {
            material.visibility = sample_painted(occlusion_index, uv, uv_change_x, uv_change_y).a;
        }
        let details = sample_painted(details_index, uv, uv_change_x, uv_change_y);
        material.base_color.a = fragment.base_color.a;
        roughness *= details.z;
        material.metallic *= details.w;
        // The normal turns towards +u and towards the top of the image, where v decreases.
        let tilt = (details.xy * 255.0 - 128.0) / 127.0;
        let up = sqrt(max(1.0 - dot(tilt, tilt), 0.05));
        gradient -= direction_of(gradient_of(axes, uv_change_x.x, uv_change_y.x)) * tilt.x / up;
        gradient += direction_of(gradient_of(axes, uv_change_x.y, uv_change_y.y)) * tilt.y / up;
    }
    gradient += surface.gradient * smoothstep(POLISHED_ROUGHNESS, GRAINED_ROUGHNESS, roughness);
    var color = material.base_color.rgb * surface.color_factor;
    if (fragment.surface.x & SURFACE_IS_HIGHLIGHTED) != 0u {
        color = mix(color, vec3<f32>(1.0), HIGHLIGHT_STRENGTH);
    }
    material.base_color = vec4<f32>(color, material.base_color.a);
    material.normal = normalize(outward_normal - gradient);
    material.roughness = filtered_roughness(roughness * surface.roughness_factor, material.normal);
    return material;
}

// Zero where the texture coordinates do not change.
fn direction_of(vector: vec3<f32>) -> vec3<f32> {
    return vector / max(length(vector), 1e-20);
}
