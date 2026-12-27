//! Textures shared by the passes, kept from one frame to the next.

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct TextureKey {
    pub width: u32,
    pub height: u32,
    pub format: wgpu::TextureFormat,
    pub usage: wgpu::TextureUsages,
}

struct PooledTexture {
    key: TextureKey,
    view: wgpu::TextureView,
    is_used: bool,
}

#[derive(Default)]
pub struct TexturePool {
    textures: Vec<PooledTexture>,
}

impl TexturePool {
    /// The texture keeps its old content.
    pub fn acquire(&mut self, device: &wgpu::Device, key: TextureKey) -> wgpu::TextureView {
        if let Some(texture) = self
            .textures
            .iter_mut()
            .find(|texture| !texture.is_used && texture.key == key)
        {
            texture.is_used = true;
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
                usage: key.usage,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.textures.push(PooledTexture {
            key,
            view: view.clone(),
            is_used: true,
        });
        view
    }

    pub fn release(&mut self, view: &wgpu::TextureView) {
        for texture in &mut self.textures {
            if texture.view == *view {
                texture.is_used = false;
            }
        }
    }

    pub fn free_other_sizes(&mut self, width: u32, height: u32) {
        self.textures
            .retain(|texture| (texture.key.width, texture.key.height) == (width, height));
    }
}
