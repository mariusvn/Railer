//! The plants that exist, and the kinds that vegetation areas can ask for.

use crate::terrain::LandKind;

/// In the order of `SPECIES` in `assets/plants/species.py`.
pub struct Species {
    /// Folder of `content-packs/plants`.
    pub name: &'static str,
    pub variant_count: usize,
    /// Metres, of the model of each variant.
    pub heights: &'static [f64],
    /// Metres, from the trunk, for the widest variant.
    pub crown_radius: f64,
    pub smallest_scale: f64,
    pub largest_scale: f64,
    /// Metres of water in which it still grows.
    pub deepest_water: f64,
    /// Seen from far away. The others disappear little by little with distance.
    pub is_tall: bool,
    /// Metres from the camera to which each level of detail is used, without a detail focus and with a
    /// field of view of 60 degrees: detailed model, light model, impostor. At 160 km/h, 44 m go by
    /// each second: changes must happen far enough not to be seen from the cab.
    pub ranges: [f32; 3],
    /// Metres that its top moves in a strong wind.
    pub flexibility: f32,
    /// Changes the colours of its textures.
    pub brightness: f32,
    /// Golden in autumn, bare in winter.
    pub is_deciduous: bool,
}

/// Metres. No low plant is seen from farther away.
pub const LOW_PLANT_RANGE: f64 = 900.0;

impl Species {
    const fn tree(name: &'static str, heights: &'static [f64], crown_radius: f64) -> Self {
        Self {
            name,
            variant_count: heights.len(),
            heights,
            crown_radius,
            smallest_scale: 0.75,
            largest_scale: 1.2,
            deepest_water: 0.0,
            is_tall: true,
            ranges: [70.0, 260.0, 5000.0],
            flexibility: 0.3,
            brightness: 1.0,
            is_deciduous: false,
        }
    }

    const fn shrub(
        name: &'static str,
        heights: &'static [f64],
        crown_radius: f64,
        visible_range: f32,
    ) -> Self {
        Self {
            name,
            variant_count: heights.len(),
            heights,
            crown_radius,
            smallest_scale: 0.7,
            largest_scale: 1.3,
            deepest_water: 0.0,
            is_tall: false,
            ranges: [24.0, 110.0, visible_range],
            flexibility: 0.05,
            brightness: 1.0,
            is_deciduous: false,
        }
    }
}

pub static SPECIES: [Species; 11] = [
    Species::tree("stone_pine", &[7.8, 8.8, 12.5], 5.8),
    Species::tree("aleppo_pine", &[9.2, 12.0, 8.4], 4.3),
    Species {
        flexibility: 0.35,
        // Its leaves are so dark that the shade would be black.
        brightness: 1.35,
        ..Species::tree("cypress", &[11.0, 9.0], 2.2)
    },
    Species {
        is_deciduous: true,
        ..Species::tree("plane", &[15.0, 12.5], 5.8)
    },
    Species {
        ranges: [50.0, 190.0, 2500.0],
        ..Species::tree("tamarisk", &[3.8, 3.0], 2.3)
    },
    Species {
        ranges: [50.0, 190.0, 2500.0],
        flexibility: 0.12,
        ..Species::tree("olive", &[4.6, 4.0], 2.7)
    },
    Species::shrub("kermes_oak", &[0.85, 1.25], 1.0, 600.0),
    Species {
        ranges: [32.0, 130.0, 800.0],
        ..Species::shrub("mastic", &[1.4, 2.0], 1.6, 800.0)
    },
    Species {
        smallest_scale: 0.95,
        largest_scale: 1.05,
        is_deciduous: true,
        ..Species::shrub("vine", &[1.55, 1.4], 1.0, 900.0)
    },
    Species {
        smallest_scale: 0.8,
        largest_scale: 1.15,
        deepest_water: 0.6,
        ranges: [36.0, 120.0, 900.0],
        flexibility: 0.45,
        ..Species::shrub("reed", &[2.7, 2.2], 1.2, 900.0)
    },
    Species {
        deepest_water: 0.05,
        ranges: [16.0, 65.0, 350.0],
        flexibility: 0.03,
        ..Species::shrub("glasswort", &[0.38, 0.5], 0.65, 350.0)
    },
];

/// What an area can ask for, in addition to the names of the species.
pub struct PlantKind {
    pub name: &'static str,
    /// Species, and their share of the plants.
    pub mix: &'static [(&'static str, f64)],
    /// Metres between two rows, for what is planted by people.
    pub row_spacing: Option<f64>,
    /// Share of the ground that grass covers between the plants.
    pub grass_share: f64,
}

pub static KINDS: [PlantKind; 7] = [
    PlantKind {
        name: "pine_wood",
        mix: &[("aleppo_pine", 0.6), ("stone_pine", 0.22), ("mastic", 0.18)],
        row_spacing: None,
        grass_share: 0.35,
    },
    PlantKind {
        name: "garrigue",
        mix: &[
            ("kermes_oak", 0.62),
            ("mastic", 0.35),
            ("aleppo_pine", 0.03),
        ],
        row_spacing: None,
        grass_share: 0.6,
    },
    PlantKind {
        name: "salt_marsh",
        mix: &[("glasswort", 0.95), ("reed", 0.045), ("tamarisk", 0.005)],
        row_spacing: None,
        grass_share: 0.0,
    },
    PlantKind {
        name: "reed_bed",
        mix: &[("reed", 1.0)],
        row_spacing: None,
        grass_share: 0.0,
    },
    PlantKind {
        name: "vineyard",
        mix: &[("vine", 1.0)],
        row_spacing: Some(2.5),
        grass_share: 0.12,
    },
    PlantKind {
        name: "olive_grove",
        mix: &[("olive", 1.0)],
        row_spacing: Some(6.0),
        grass_share: 0.7,
    },
    // A single line of trees in a narrow area.
    PlantKind {
        name: "plane_avenue",
        mix: &[("plane", 1.0)],
        row_spacing: Some(10.0),
        grass_share: 0.7,
    },
];

/// Species that a height map does not see.
pub static UNSEEN_BY_HEIGHT_MAPS: [&str; 2] = ["reed", "glasswort"];

const BROADLEAVED_TREES: &[(&str, f64)] = &[("plane", 0.4), ("olive", 0.35), ("tamarisk", 0.25)];

/// Species, and their share, of a tree that a height map found on this cover. `Unknown` is for
/// covers without their own list, out of any area. Another climate takes another table.
pub static TREES_BY_LAND: [(LandKind, &[(&str, f64)]); 6] = [
    (
        LandKind::Conifer,
        &[
            ("aleppo_pine", 0.6),
            ("stone_pine", 0.25),
            ("cypress", 0.15),
        ],
    ),
    (LandKind::Broadleaved, BROADLEAVED_TREES),
    (
        LandKind::Scrub,
        &[("mastic", 0.5), ("kermes_oak", 0.35), ("olive", 0.15)],
    ),
    (LandKind::Sealed, BROADLEAVED_TREES),
    (LandKind::Vineyard, BROADLEAVED_TREES),
    (
        LandKind::Unknown,
        &[
            ("mastic", 0.3),
            ("olive", 0.25),
            ("plane", 0.15),
            ("aleppo_pine", 0.3),
        ],
    ),
];

pub fn species_index(name: &str) -> Option<usize> {
    SPECIES.iter().position(|species| species.name == name)
}

/// Place of the first variant of a species in the list of all the variants.
pub fn first_variant(species_index: usize) -> usize {
    SPECIES[..species_index]
        .iter()
        .map(|species| species.variant_count)
        .sum()
}
