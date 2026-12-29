//! What covers the ground of a tile and the trees that stand on it, from the maps of the import. Which
//! map says it, and in which words, is only known by the source file of the country. Without any map,
//! the photo is used instead.

use anyhow::{Context, ensure};
use glam::{DVec2, Vec2};

use super::TILE_SIZE;

/// Texels along one side of a tile, about 2 m each.
pub const LAND_SIDE: usize = 512;
/// Metres from the edge of what a map covers over which the photo takes over.
pub const LAND_FADE: f64 = 40.0;

/// Its numbers are in the files: only add at the end.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(u8)]
pub enum LandKind {
    /// No map covers the place, or its word means nothing to the game.
    #[default]
    Unknown,
    Crop,
    PloughedField,
    Grass,
    Vineyard,
    Scrub,
    Broadleaved,
    Conifer,
    BareGround,
    /// Roads, yards and buildings.
    Sealed,
    Water,
}

impl LandKind {
    const ALL: [Self; 11] = [
        Self::Unknown,
        Self::Crop,
        Self::PloughedField,
        Self::Grass,
        Self::Vineyard,
        Self::Scrub,
        Self::Broadleaved,
        Self::Conifer,
        Self::BareGround,
        Self::Sealed,
        Self::Water,
    ];
}

/// Seen from above by a height map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KnownTree {
    /// Metres to the east and the south of the corner of the tile.
    pub position: Vec2,
    /// Metres.
    pub height: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TileLand {
    /// `LAND_SIDE` rows from north to south. Empty without a land cover map.
    pub kinds: Vec<LandKind>,
    /// Nothing without a height map, empty when it shows no tree.
    pub trees: Option<Vec<KnownTree>>,
    /// Whether the tiles to the north, south, west and east have a land cover map too. Not in the
    /// file.
    pub has_neighbours: [bool; 4],
}

impl TileLand {
    /// `position` is from the corner of the tile.
    pub fn kind_at(&self, position: DVec2) -> LandKind {
        let [column, row] = (position / TILE_SIZE * LAND_SIDE as f64)
            .to_array()
            .map(|texel| (texel.max(0.0) as usize).min(LAND_SIDE - 1));
        self.kinds
            .get(row * LAND_SIDE + column)
            .copied()
            .unwrap_or_default()
    }

    /// The number of trees on 4 bytes, or `u32::MAX` without a height map, then each one as 3 floats,
    /// then one byte per texel.
    pub(super) fn encode(&self) -> Vec<u8> {
        let count = self
            .trees
            .as_ref()
            .map_or(u32::MAX, |trees| trees.len() as u32);
        let mut bytes = count.to_le_bytes().to_vec();
        for tree in self.trees.iter().flatten() {
            for value in [tree.position.x, tree.position.y, tree.height] {
                bytes.extend(value.to_le_bytes());
            }
        }
        bytes.extend(self.kinds.iter().map(|&kind| kind as u8));
        bytes
    }

    pub(super) fn decode(bytes: &[u8]) -> anyhow::Result<Self> {
        const TREE_SIZE: usize = 12;
        let (count, content) = bytes.split_first_chunk().context("the file is cut")?;
        let count = u32::from_le_bytes(*count);
        let tree_count = if count == u32::MAX { 0 } else { count as usize };
        let (trees, kinds) = tree_count
            .checked_mul(TREE_SIZE)
            .and_then(|size| content.split_at_checked(size))
            .context("the file is cut")?;
        ensure!(
            kinds.is_empty() || kinds.len() == LAND_SIDE * LAND_SIDE,
            "land cover: expected {LAND_SIDE}x{LAND_SIDE} texels, got {}",
            kinds.len()
        );
        let trees = trees
            .as_chunks::<TREE_SIZE>()
            .0
            .iter()
            .map(|tree| {
                let value = |first: usize| {
                    f32::from_le_bytes([
                        tree[first],
                        tree[first + 1],
                        tree[first + 2],
                        tree[first + 3],
                    ])
                };
                let tree = KnownTree {
                    position: Vec2::new(value(0), value(4)),
                    height: value(8),
                };
                ensure!(
                    tree.position.is_finite() && tree.height.is_finite(),
                    "trees: expected finite numbers"
                );
                Ok(tree)
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        Ok(Self {
            // A newer game may know more kinds.
            kinds: kinds
                .iter()
                .map(|&kind| {
                    LandKind::ALL
                        .get(usize::from(kind))
                        .copied()
                        .unwrap_or_default()
                })
                .collect(),
            trees: (count != u32::MAX).then_some(trees),
            has_neighbours: [false; 4],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn land_is_read_as_it_was_written() {
        let mut kinds = vec![LandKind::Crop; LAND_SIDE * LAND_SIDE];
        kinds[LAND_SIDE + 2] = LandKind::Water;
        let tree = KnownTree {
            position: Vec2::new(12.5, 990.0),
            height: 7.25,
        };
        for (kinds, trees) in [
            (kinds, Some(vec![tree])),
            (Vec::new(), Some(Vec::new())),
            (Vec::new(), None),
        ] {
            let land = TileLand {
                kinds,
                trees,
                has_neighbours: [false; 4],
            };
            assert_eq!(TileLand::decode(&land.encode()).unwrap(), land);
        }
    }
}
