//! A pass that computes every pixel of its output from an input image.

pub struct FullscreenPass<'a> {
    pub label: &'a str,
    pub pipeline: &'a wgpu::RenderPipeline,
    pub input: &'a wgpu::TextureView,
    pub output: &'a wgpu::TextureView,
    pub timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'a>>,
}

impl FullscreenPass<'_> {
    pub fn encode(
        self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        input_layout: &wgpu::BindGroupLayout,
    ) {
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(self.label),
            layout: input_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(self.input),
            }],
        });
        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(self.label),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: self.output,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    // Every pixel is replaced, so the old content does not matter.
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            timestamp_writes: self.timestamp_writes,
            ..Default::default()
        });
        render_pass.set_pipeline(self.pipeline);
        render_pass.set_bind_group(0, &bind_group, &[]);
        render_pass.draw(0..3, 0..1);
    }
}
