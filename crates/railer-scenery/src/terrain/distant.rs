//! The version of a tile that stays in memory for the whole route.

use super::displayed::{DisplayedTile, levels};
use super::source::LoadedTile;
use super::textures::{AerialImage, TileTextures};

/// Metres from the camera beyond which a distant tile has exactly the shape of the detailed one: the
/// range of the levels it lacks, see `FINEST_RANGE` in renderer/terrain_drawer.rs.
pub const DISTANT_RANGE: f64 = 512.0;
/// Along one side.
const DISTANT_INTERVALS: usize = 128;
/// Texels along one side, about 4 m each.
const DISTANT_IMAGE_SIDE: usize = 256;

impl LoadedTile {
    /// Without what is only seen from closer than `DISTANT_RANGE`.
    pub fn distant(&self) -> Self {
        let Self {
            displayed,
            textures,
            ..
        } = self;
        let intervals = displayed.intervals.min(DISTANT_INTERVALS);
        let finest = levels(displayed.intervals)
            .find(|layout| layout.intervals == intervals)
            .expect("every tile has the coarsest levels");
        let ratio = displayed.intervals / intervals;
        let kept_depths = displayed
            .water_depths
            .chunks_exact(displayed.intervals + 1)
            .step_by(ratio)
            .flat_map(|row| row.iter().step_by(ratio))
            .copied()
            .collect();
        Self {
            displayed: DisplayedTile {
                coordinates: displayed.coordinates,
                intervals,
                base: displayed.base,
                heights: displayed.heights[finest.first_sample..].to_vec(),
                block_extents: displayed.block_extents[finest.first_block..].to_vec(),
                water_depths: kept_depths,
                openings: displayed.openings.clone(),
                paving: None,
                land: None,
            },
            textures: TileTextures {
                side: textures.side.min(DISTANT_INTERVALS),
                slopes: smaller_levels(&textures.slopes, textures.side, DISTANT_INTERVALS),
                surroundings: smaller_levels(
                    &textures.surroundings,
                    textures.side,
                    DISTANT_INTERVALS,
                ),
                image: textures.image.as_ref().map(|image| AerialImage {
                    side: image.side.min(DISTANT_IMAGE_SIDE),
                    texels: smaller_levels(&image.texels, image.side, DISTANT_IMAGE_SIDE),
                    blocks: Vec::new(),
                }),
                town_shares: Vec::new(),
                ground_shares: Vec::new(),
                ground_materials: Vec::new(),
            },
            earthworks: Vec::new(),
            paint: None,
            natural: None,
        }
    }
}

/// The levels of a texture from the first one that is small enough. Nothing for an empty texture.
fn smaller_levels<T: Copy>(texels: &[T], mut side: usize, largest_side: usize) -> Vec<T> {
    let mut first = 0;
    while side > largest_side {
        first += side * side;
        side /= 2;
    }
    texels.get(first..).unwrap_or_default().to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::test_support::{displayed_tile, test_route};
    use crate::terrain::{SAMPLE_SPACING, TileCoordinates};
    use glam::DVec2;

    #[test]
    fn a_distant_tile_keeps_the_shape_of_the_levels_it_has() {
        let (_, _, ground_track) = test_route();
        let coordinates = TileCoordinates { east: 0, south: -1 };
        let mut displayed = displayed_tile(coordinates, &ground_track);
        displayed.water_depths = (0..1025 * 1025).map(|index| index as f32).collect();
        let near_runs = ground_track.runs_near(coordinates);
        let image = AerialImage::new(512, vec![[90, 80, 60, 255]; 512 * 512]);
        let tile = LoadedTile {
            textures: TileTextures::new(&displayed, &near_runs, Some(image)),
            displayed,
            earthworks: Vec::new(),
            paint: None,
            natural: None,
        };
        let distant = tile.distant();
        for level in 3..=6 {
            let step = SAMPLE_SPACING * 100.0;
            for index in 0..10 {
                let place = coordinates.corner() + DVec2::new(f64::from(index), 5.5) * step;
                let height = distant.displayed.height_at(level, place);
                assert!(height.is_some());
                assert_eq!(height, tile.displayed.height_at(level, place));
            }
        }
        let depths = &distant.displayed.water_depths;
        assert_eq!(depths.len(), 129 * 129);
        assert_eq!(depths[129 + 2], (8 * 1025 + 16) as f32);
        assert_eq!(distant.textures.slopes.len(), (128 * 128 * 4 - 1) / 3);
        let image = distant.textures.image.unwrap();
        assert_eq!(
            (image.side, image.texels.len()),
            (256, (256 * 256 * 4 - 1) / 3)
        );
    }
}
