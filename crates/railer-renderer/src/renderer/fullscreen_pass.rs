//! A pass that computes every pixel of its outputs from other images.

pub struct FullscreenPass<'a> {
    pub label: &'a str,
    pub pipeline: &'a wgpu::RenderPipeline,
    /// In the order of their groups.
    pub bind_groups: &'a [&'a wgpu::BindGroup],
    pub outputs: &'a [&'a wgpu::TextureView],
    pub timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'a>>,
}

impl FullscreenPass<'_> {
    pub fn encode(self, encoder: &mut wgpu::CommandEncoder) {
        // Every pixel is replaced, so the old content does not matter.
        self.encode_with(encoder, |output| {
            clear_attachment(output, wgpu::Color::BLACK)
        });
    }

    /// Keeps the content of the outputs, for a pipeline that blends with it.
    pub fn encode_over(self, encoder: &mut wgpu::CommandEncoder) {
        self.encode_with(encoder, update_attachment);
    }

    fn encode_with(
        self,
        encoder: &mut wgpu::CommandEncoder,
        attach: impl Fn(&wgpu::TextureView) -> wgpu::RenderPassColorAttachment<'_>,
    ) {
        let color_attachments: Vec<_> = self
            .outputs
            .iter()
            .map(|&output| Some(attach(output)))
            .collect();
        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(self.label),
            color_attachments: &color_attachments,
            timestamp_writes: self.timestamp_writes,
            ..Default::default()
        });
        render_pass.set_pipeline(self.pipeline);
        for (index, bind_group) in (0..).zip(self.bind_groups) {
            render_pass.set_bind_group(index, *bind_group, &[]);
        }
        render_pass.draw(0..3, 0..1);
    }
}

/// Replaces the content of an image.
pub fn clear_attachment(
    view: &wgpu::TextureView,
    color: wgpu::Color,
) -> wgpu::RenderPassColorAttachment<'_> {
    attachment(view, wgpu::LoadOp::Clear(color))
}

/// Draws over the content of an image.
pub fn update_attachment(view: &wgpu::TextureView) -> wgpu::RenderPassColorAttachment<'_> {
    attachment(view, wgpu::LoadOp::Load)
}

fn attachment(
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPassColorAttachment<'_> {
    wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load,
            store: wgpu::StoreOp::Store,
        },
    }
}

/// Numbers the resources from 0, in their order.
pub fn create_bind_group(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    resources: &[wgpu::BindingResource<'_>],
) -> wgpu::BindGroup {
    let entries: Vec<wgpu::BindGroupEntry<'_>> = (0..)
        .zip(resources)
        .map(|(binding, resource)| wgpu::BindGroupEntry {
            binding,
            resource: resource.clone(),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &entries,
    })
}
