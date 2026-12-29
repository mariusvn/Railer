//! The interface pass: draws what egui produced over the image.

use super::map_lines::{ContourLines, MapLinePainter, MapLines};

/// One image of the interface, ready to be drawn.
pub struct InterfaceFrame {
    /// Has to reach the graphics card even when the frame is not drawn.
    pub textures: egui::TexturesDelta,
    pub primitives: Vec<egui::ClippedPrimitive>,
    /// Drawn first, under the primitives. Only in the route editor.
    pub map_lines: Option<MapLines>,
    pub pixels_per_point: f32,
    /// It covers the whole window, which then only draws the interface.
    pub hides_scene: bool,
}

impl InterfaceFrame {
    pub fn contours(&self) -> Option<ContourLines> {
        self.map_lines.as_ref()?.contours
    }
}

pub struct InterfacePainter {
    egui_renderer: egui_wgpu::Renderer,
    textures_to_free: Vec<egui::TextureId>,
    map_line_painter: MapLinePainter,
}

impl InterfacePainter {
    pub fn new(device: &wgpu::Device, display_format: wgpu::TextureFormat) -> Self {
        Self {
            egui_renderer: egui_wgpu::Renderer::new(
                device,
                display_format,
                egui_wgpu::RendererOptions::default(),
            ),
            textures_to_free: Vec::new(),
            map_line_painter: MapLinePainter::new(display_format),
        }
    }

    pub fn update_textures(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        textures: &mut egui::TexturesDelta,
    ) {
        // Freed one frame late, because the frame that frees a texture can still draw it.
        for texture_id in self.textures_to_free.drain(..) {
            self.egui_renderer.free_texture(&texture_id);
        }
        for (texture_id, changes) in textures.set.drain() {
            for change in &changes {
                self.egui_renderer
                    .update_texture(device, queue, texture_id, change);
            }
        }
        self.textures_to_free.extend(textures.free.drain());
    }

    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        frame: &InterfaceFrame,
        display: &wgpu::TextureView,
        timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) {
        let size = display.texture().size();
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [size.width, size.height],
            pixels_per_point: frame.pixels_per_point,
        };
        // The returned commands come from paint callbacks, which are not used.
        self.egui_renderer
            .update_buffers(device, queue, encoder, &frame.primitives, &screen);
        let mut render_pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("interface"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: display,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if frame.hides_scene {
                            wgpu::LoadOp::Clear(wgpu::Color::BLACK)
                        } else {
                            wgpu::LoadOp::Load
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                timestamp_writes,
                ..Default::default()
            })
            .forget_lifetime();
        self.map_line_painter.paint(
            device,
            queue,
            &mut render_pass,
            frame.map_lines.as_ref(),
            &screen,
        );
        self.egui_renderer
            .render(&mut render_pass, &frame.primitives, &screen);
    }
}
