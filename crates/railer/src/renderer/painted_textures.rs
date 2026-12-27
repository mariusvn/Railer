//! Textures painted for a single material of a model, in a file `<material>.painted` beside it, made by
//! assets/materials/pack_painted.py. They need every texture to be bound at once.

use std::fs;
use std::path::Path;

use anyhow::{Context, ensure};

use super::ground_materials::{create_compressed_texture, read_compressed_pair};

const SIGNATURE: [u8; 4] = *b"RLMP";

/// Two BC7 textures of the same size, with all their levels.
pub struct PaintedTextures {
    width: u32,
    height: u32,
    /// In sRGB, with the ambient occlusion in the alpha.
    colors: Vec<u8>,
    /// Normal towards the right and the top, roughness and metallic.
    details: Vec<u8>,
}

impl PaintedTextures {
    pub fn read(path: &Path) -> anyhow::Result<Self> {
        fs::read(path)
            .map_err(anyhow::Error::from)
            .and_then(|bytes| Self::parse(&bytes))
            .with_context(|| format!("invalid file {}", path.display()))
    }

    fn parse(bytes: &[u8]) -> anyhow::Result<Self> {
        let ([width, height], [colors, details]) = read_compressed_pair(bytes, SIGNATURE)?;
        Ok(Self {
            width,
            height,
            colors: colors.to_vec(),
            details: details.to_vec(),
        })
    }

    /// The colours, then the details.
    pub fn upload(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> anyhow::Result<[wgpu::Texture; 2]> {
        let limit = device.limits().max_texture_dimension_2d;
        ensure!(
            device
                .features()
                .contains(wgpu::Features::TEXTURE_COMPRESSION_BC),
            "this graphics card cannot read BC7"
        );
        ensure!(
            self.width.max(self.height) <= limit,
            "the texture is too large: {}x{}, at most {limit} on each side",
            self.width,
            self.height
        );
        let size = wgpu::Extent3d {
            width: self.width,
            height: self.height,
            depth_or_array_layers: 1,
        };
        Ok([
            (wgpu::TextureFormat::Bc7RgbaUnormSrgb, &self.colors),
            (wgpu::TextureFormat::Bc7RgbaUnorm, &self.details),
        ]
        .map(|(format, blocks)| {
            create_compressed_texture(device, queue, "painted material", size, format, blocks)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_painted_texture_can_be_wider_than_high() {
        let header = |width: u32, height: u32| {
            [
                SIGNATURE,
                1_u32.to_le_bytes(),
                width.to_le_bytes(),
                height.to_le_bytes(),
            ]
            .concat()
        };
        // 16x4, 8x2, 4x1, 2x1 and 1x1 texels: 4, 2, 1, 1 and 1 blocks of 16 bytes.
        let mut bytes = header(16, 4);
        bytes.extend([1; 9 * 16]);
        bytes.extend([2; 9 * 16]);
        let painted = PaintedTextures::parse(&bytes).unwrap();
        assert_eq!((painted.width, painted.height), (16, 4));
        assert!(painted.colors.iter().all(|byte| *byte == 1));
        assert!(painted.details.iter().all(|byte| *byte == 2));

        assert!(PaintedTextures::parse(&bytes[..bytes.len() - 1]).is_err());
        assert!(PaintedTextures::parse(&header(12, 4)).is_err());
    }
}
