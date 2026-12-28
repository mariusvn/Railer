// How a surface reflects the sun and the sky. Uses atmosphere.wgsl or uniform_sky.wgsl, and
// cab_light.wgsl.

struct ReflectedLight {
    diffuse: vec3<f32>,
    specular: vec3<f32>,
    // Share of the light coming from the front that is reflected without entering the surface.
    reflectance: vec3<f32>,
}

// Scale and bias of the reflectance at normal incidence, for light coming evenly from everywhere:
// GGX integrated over the hemisphere, as fitted by Karis (2014) after Lazarov (2013).
fn environment_terms(roughness: f32, normal_dot_camera: f32) -> vec2<f32> {
    let fit = roughness * vec4<f32>(-1.0, -0.0275, -0.572, 0.022)
        + vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let grazing = min(fit.x * fit.x, exp2(-9.28 * normal_dot_camera)) * fit.x + fit.y;
    return vec2<f32>(-1.04, 1.04) * grazing + fit.zw;
}

// Light that bounces several times between the microscopic facets is not lost, so that a white
// surface reflects everything it receives (Fdez-Aguera, 2019). `terms` are those above.
fn environment_reflectance(specular_color: vec3<f32>, terms: vec2<f32>) -> vec3<f32> {
    let single_bounce = specular_color * terms.x + terms.y;
    let average_fresnel = specular_color + (1.0 - specular_color) / 21.0;
    let missing = 1.0 - (terms.x + terms.y);
    let more_bounces =
        single_bounce * average_fresnel * missing / (1.0 - missing * average_fresnel);
    return single_bounce + more_bounces;
}

// Occlusion of reflections: Lagarde and de Rousiers, 2014.
fn reflection_visibility(normal_dot_camera: f32, sky_visible: f32, roughness: f32) -> f32 {
    return saturate(
        pow(normal_dot_camera + sky_visible, exp2(-16.0 * roughness - 1.0)) - 1.0 + sky_visible,
    );
}

// Light bounces between close surfaces, more so when they are bright (Jimenez et al., 2016).
fn occlusion_with_bounces(visibility: f32, base_color: vec3<f32>) -> vec3<f32> {
    let a = 2.0404 * base_color - 0.3324;
    let b = -4.7951 * base_color + 0.6417;
    let c = 2.7552 * base_color + 0.6903;
    return clamp(((visibility * a + b) * visibility + c) * visibility, vec3<f32>(visibility), vec3<f32>(1.0));
}

// Share of what is seen in a reflected direction: of the sky above the horizon, of the lit ground
// below.
fn surroundings_towards(direction: vec3<f32>, around: Surroundings) -> f32 {
    return mix(around.ground, around.sky, smoothstep(-0.25, 0.25, direction.y));
}

// Of the sky and of the ground, through the windows of a coach.
const SALOON_LIGHT: f32 = 0.25;

// Those of the outside for what is in the driving cab, whose light is computed from its windows.
fn surroundings_of_surface(
    camera_relative_position: vec3<f32>,
    normal: vec3<f32>,
    is_in_saloon: bool,
) -> Surroundings {
    if is_inside_cab(camera_relative_position) {
        return surroundings_of_cab();
    }
    var around = surroundings(camera_relative_position, normal);
    if is_in_saloon {
        around.sky *= SALOON_LIGHT;
        around.ground *= SALOON_LIGHT;
    }
    return around;
}

// Illuminance from the walls of the driving cab, zero outside of it.
fn walls_light(camera_relative_position: vec3<f32>, around: Surroundings) -> vec3<f32> {
    if is_inside_cab(camera_relative_position) {
        return cab_bounce(around);
    }
    return vec3<f32>(0.0);
}

// Luminance seen in a reflected direction, without the reflections traced in the image. `from_walls`
// is that of `walls_light`.
fn reflected_surroundings(
    camera_relative_position: vec3<f32>,
    direction: vec3<f32>,
    normal_dot_camera: f32,
    roughness: f32,
    ambient_occlusion: f32,
    around: Surroundings,
    from_walls: vec3<f32>,
) -> vec3<f32> {
    if is_inside_cab(camera_relative_position) {
        return cab_reflection(
            camera_relative_position,
            direction,
            roughness,
            around,
            from_walls,
        ) * reflection_visibility(normal_dot_camera, ambient_occlusion, roughness);
    }
    let share = surroundings_towards(direction, around);
    let visible = ambient_occlusion * share;
    return greyed(sky_reflection(direction, roughness), share, GREY_SKY_SHARE)
        * reflection_visibility(normal_dot_camera, visible, roughness);
}

// `around` comes from `surroundings_of_surface`. `sun_visible` and `ambient_occlusion` go from 0 to 1:
// the second one is what the close surfaces leave.
fn reflect_light(
    camera_relative_position: vec3<f32>,
    normal: vec3<f32>,
    base_color: vec3<f32>,
    metallic: f32,
    material_roughness: f32,
    sun_visible: f32,
    ambient_occlusion: f32,
    around: Surroundings,
) -> ReflectedLight {
    let roughness = clamp(material_roughness, 0.05, 1.0);
    let diffuse_color = base_color * (1.0 - metallic);
    let specular_color = mix(vec3<f32>(0.04), base_color, metallic);
    let direction_to_camera = normalize(-camera_relative_position);
    let normal_dot_camera = clamp(dot(normal, direction_to_camera), 0.0001, 1.0);

    let terms = environment_terms(roughness, normal_dot_camera);
    let white_reflectance = terms.x + terms.y;
    let specular_reflectance = environment_reflectance(specular_color, terms);
    let diffuse_reflectance = diffuse_color * (1.0 - specular_reflectance);

    // Sun: GGX, with the height-correlated Smith visibility.
    let direction_to_sun = frame.direction_to_sun.xyz;
    let half_direction = normalize(direction_to_camera + direction_to_sun);
    let normal_dot_sun = max(dot(normal, direction_to_sun), 0.0);
    let normal_dot_half = max(dot(normal, half_direction), 0.0);
    let camera_dot_half = saturate(dot(direction_to_camera, half_direction));
    let alpha = roughness * roughness;
    let alpha_squared = alpha * alpha;
    let distribution_base = normal_dot_half * normal_dot_half * (alpha_squared - 1.0) + 1.0;
    let distribution = alpha_squared / (PI * distribution_base * distribution_base);
    let shadowing = 0.5 / (
        normal_dot_sun * sqrt(normal_dot_camera * normal_dot_camera * (1.0 - alpha_squared) + alpha_squared)
        + normal_dot_camera * sqrt(normal_dot_sun * normal_dot_sun * (1.0 - alpha_squared) + alpha_squared)
    );
    let fresnel = specular_color + (1.0 - specular_color) * pow(1.0 - camera_dot_half, 5.0);
    let sun_bounces = 1.0 + specular_color * (1.0 / white_reflectance - 1.0);
    let sun_light = sun_color() * normal_dot_sun * sun_visible;

    let from_walls = walls_light(camera_relative_position, around);
    let reflected = reflected_surroundings(
        camera_relative_position,
        reflect(-direction_to_camera, normal),
        normal_dot_camera,
        roughness,
        ambient_occlusion,
        around,
        from_walls,
    );
    var ambient_light: vec3<f32>;
    if is_inside_cab(camera_relative_position) {
        ambient_light =
            cab_irradiance(camera_relative_position, normal, around, from_walls);
    } else {
        ambient_light = ambient_irradiance(normal, around.sky, around.ground);
    }

    var light: ReflectedLight;
    light.diffuse = diffuse_reflectance / PI * (
        sun_light + ambient_light * occlusion_with_bounces(ambient_occlusion, base_color)
    );
    light.specular = distribution * shadowing * fresnel * sun_bounces * sun_light
        + specular_reflectance * reflected;
    light.reflectance = specular_reflectance;
    return light;
}
