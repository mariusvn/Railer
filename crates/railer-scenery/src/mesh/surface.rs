//! Fine relief of the materials: which tiling texture, and how it is put on them.

/// Names of the files of the textures. The place of roof_tiles must match shaders/model_surfaces.wgsl.
pub const SURFACE_NAMES: [&str; 37] = [
    "grained_plastic",
    "smooth_plastic",
    "rubber",
    "leather",
    "seat_fabric",
    "floor_vinyl",
    "floor_plate",
    "painted_metal",
    "brushed_metal",
    "cast_metal",
    "dirty_steel",
    "galvanised_steel",
    "perforated_sheet",
    "ribbed_sheet",
    "composite_panel",
    "limestone_blocks",
    "render_wall",
    "concrete_wall",
    "roof_tiles",
    "wood_planks",
    "brick_wall",
    "painted_wood",
    "carved_stone",
    "terracotta",
    "old_paint",
    "dirty_skylight",
    "patterned_velour",
    "speckled_laminate",
    "grooved_aluminium",
    "textured_paint",
    "coated_fabric",
    "bristles",
    "anodised_aluminium",
    "smudged_glass",
    "dusty_paint",
    "worn_steel",
    "wire_braid",
];

pub const LARGEST_RELIEF: f32 = 2.0;
/// In the first number of `Surface::record`: the mesh gives the place of each vertex on the texture.
/// Must match shaders/mesh.wgsl.
const IS_MAPPED: u32 = 1 << 8;
/// The material only gets the light that comes through the windows of a coach.
const IS_IN_SALOON: u32 = 1 << 9;
/// A texture and how it is put on a material.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub layer: u32,
    pub size_metres: f32,
    pub relief: f32,
    pub color: f32,
    pub is_in_saloon: bool,
}

impl Surface {
    /// For the materials made in the code, which do not compile with an unknown name. The numbers are
    /// those of content/surfaces.ron.
    pub const fn new(name: &str, size_metres: f32, relief: f32, color: f32) -> Self {
        match surface_index(name) {
            Some(layer) => Self {
                layer,
                size_metres,
                relief,
                color,
                is_in_saloon: false,
            },
            None => panic!("no surface has this name"),
        }
    }

    /// For the shader. `is_mapped` when the texture coordinates of the mesh are metres on the surface,
    /// to the right and upwards. Otherwise, the position in the node gives the place.
    pub fn record(self, is_mapped: bool) -> [u32; 3] {
        let share = |value: f32| (value.clamp(0.0, 1.0) * f32::from(u16::MAX)).round() as u32;
        let flag = |is_set: bool, bit: u32| if is_set { bit } else { 0 };
        [
            (self.layer + 1) | flag(is_mapped, IS_MAPPED) | flag(self.is_in_saloon, IS_IN_SALOON),
            self.size_metres.recip().to_bits(),
            share(self.relief / LARGEST_RELIEF) | (share(self.color) << 16),
        ]
    }
}

pub const fn surface_index(name: &str) -> Option<u32> {
    let name = name.as_bytes();
    let mut layer = 0;
    while layer < SURFACE_NAMES.len() {
        let known = SURFACE_NAMES[layer].as_bytes();
        let mut equal_bytes = 0;
        while equal_bytes < name.len()
            && equal_bytes < known.len()
            && name[equal_bytes] == known[equal_bytes]
        {
            equal_bytes += 1;
        }
        if equal_bytes == name.len() && equal_bytes == known.len() {
            return Some(layer as u32);
        }
        layer += 1;
    }
    None
}
