//! What the window shows while the shaders compile. Copied as it is to the window: nothing else is ready
//! to draw it.

use std::io::Cursor;

// Placeholder, until the real start screen is designed: opaque, 8 bits per channel, any size.
const IMAGE: &[u8] = include_bytes!("start_image.png");
/// Around the image. The same colour as its edges.
const BACKGROUND: [u8; 4] = [0x1d, 0x1d, 0x1d, 0xff];

/// Leaves the window as it is when the graphics card cannot copy to it.
pub fn show_start_image(
    adapter: &wgpu::Adapter,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    surface: &wgpu::Surface<'_>,
    configuration: &wgpu::SurfaceConfiguration,
) {
    let (width, height) = (configuration.width, configuration.height);
    let usages = surface.get_capabilities(adapter).usages;
    if width == 0 || height == 0 || !usages.contains(wgpu::TextureUsages::COPY_DST) {
        return;
    }
    surface.configure(
        device,
        &wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_DST,
            ..configuration.clone()
        },
    );
    let (wgpu::CurrentSurfaceTexture::Success(target)
    | wgpu::CurrentSurfaceTexture::Suboptimal(target)) = surface.get_current_texture()
    else {
        return;
    };
    let is_blue_first = configuration.format == wgpu::TextureFormat::Bgra8Unorm;
    let pixels = match paint(width as usize, height as usize, is_blue_first) {
        Ok(pixels) => pixels,
        Err(error) => {
            log::error!("no start image: {error}");
            return;
        }
    };
    queue.write_texture(
        target.texture.as_image_copy(),
        &pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: None,
        },
        target.texture.size(),
    );
    queue.submit([]);
    queue.present(target);
}

/// The image in the middle of the window, cut when it is larger.
fn paint(width: usize, height: usize, is_blue_first: bool) -> anyhow::Result<Vec<u8>> {
    let mut reader = png::Decoder::new(Cursor::new(IMAGE)).read_info()?;
    let mut image = vec![0; reader.output_buffer_size().unwrap_or_default()];
    let info = reader.next_frame(&mut image)?;
    let channel_count = info.color_type.samples();
    let [image_width, image_height] = [info.width, info.height].map(|side| side as usize);

    let mut pixels = BACKGROUND.repeat(width * height);
    let shown_width = width.min(image_width);
    for row in 0..height.min(image_height) {
        let source_row = image_height.saturating_sub(height) / 2 + row;
        let source_column = image_width.saturating_sub(width) / 2;
        let target_row = height.saturating_sub(image_height) / 2 + row;
        let target_column = width.saturating_sub(image_width) / 2;
        let source = &image[(source_row * image_width + source_column) * channel_count..];
        let target = &mut pixels[(target_row * width + target_column) * 4..];
        for (target, source) in target
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(source.chunks_exact(channel_count))
            .take(shown_width)
        {
            let grey_or_red = source[0];
            let (green, blue) = if channel_count >= 3 {
                (source[1], source[2])
            } else {
                (grey_or_red, grey_or_red)
            };
            target[..3].copy_from_slice(&[grey_or_red, green, blue]);
        }
    }
    if is_blue_first {
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
    }
    Ok(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_image_fits_any_window() {
        for (width, height) in [(1, 1), (320, 200), (1280, 720), (3840, 2160)] {
            let pixels = paint(width, height, true).unwrap();
            assert_eq!(pixels.len(), width * height * 4);
            assert_eq!(pixels[..4], [0x1d, 0x1d, 0x1d, 0xff]);
        }
    }
}
