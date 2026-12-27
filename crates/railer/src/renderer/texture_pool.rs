//! Textures shared by the passes, kept from one frame to the next.

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct TextureKey {
    pub width: u32,
    pub height: u32,
    pub format: wgpu::TextureFormat,
}

struct PooledTexture {
    key: TextureKey,
    view: wgpu::TextureView,
    holder_count: u32,
}

#[derive(Default)]
pub struct TexturePool {
    textures: Vec<PooledTexture>,
}

impl TexturePool {
    /// Can be drawn to and read by shaders. The texture keeps its old content.
    pub fn acquire(&mut self, device: &wgpu::Device, key: TextureKey) -> wgpu::TextureView {
        if let Some(texture) = self
            .textures
            .iter_mut()
            .find(|texture| texture.holder_count == 0 && texture.key == key)
        {
            texture.holder_count = 1;
            return texture.view.clone();
        }
        let view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("shared by the passes"),
                size: wgpu::Extent3d {
                    width: key.width,
                    height: key.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: key.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.textures.push(PooledTexture {
            key,
            view: view.clone(),
            holder_count: 1,
        });
        view
    }

    /// Keeps a texture in use after its current holder releases it, until one more `release`.
    pub fn retain(&mut self, view: &wgpu::TextureView) {
        for texture in &mut self.textures {
            if texture.view == *view {
                texture.holder_count += 1;
            }
        }
    }

    /// Does nothing for a texture that is no longer in the pool.
    pub fn release(&mut self, view: &wgpu::TextureView) {
        for texture in &mut self.textures {
            if texture.view == *view {
                texture.holder_count -= 1;
            }
        }
    }

    /// The textures still in use stay valid, but will not be used again.
    pub fn clear(&mut self) {
        self.textures.clear();
    }
}
