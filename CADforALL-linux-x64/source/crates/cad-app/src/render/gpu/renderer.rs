//! GPU state of the viewport, stored in egui-wgpu's `CallbackResources`.

use eframe::wgpu;
use super::buffers::DynBuffer;
use super::frame::ViewportFrame;
use super::pipelines::{BlitPipeline, Pipelines, COLOR_FORMAT, DEPTH_FORMAT};
use super::targets::Targets;
use super::types::Uniforms;

pub struct ViewportRenderer {
    supported_samples: Vec<u32>,
    uniform_buf: wgpu::Buffer,
    uniform_layout: wgpu::BindGroupLayout,
    uniform_group: wgpu::BindGroup,
    pipelines: Pipelines,
    blit: BlitPipeline,
    targets: Option<Targets>,
    static_key: Option<u64>,
    opaque: DynBuffer,
    transparent: DynBuffer,
    edges: DynBuffer,
    vertices: DynBuffer,
    highlight: DynBuffer,
    blend: DynBuffer,
    quads: DynBuffer,
    overlay: DynBuffer,
    extra: super::extra::ExtraBuffers,
    underlay: super::underlay::UnderlayGpu,
}

impl ViewportRenderer {
    /// Create and register the renderer in egui-wgpu's callback resources.
    pub fn install(rs: &eframe::egui_wgpu::RenderState) {
        let r = Self::new(&rs.device, &rs.adapter, rs.target_format);
        rs.renderer.write().callback_resources.insert(r);
    }

    pub fn new(device: &wgpu::Device, adapter: &wgpu::Adapter, target: wgpu::TextureFormat) -> Self {
        let supported_samples = supported_sample_counts(device, adapter);
        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cad_uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cad_uniform_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let uniform_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cad_uniform_group"),
            layout: &uniform_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform_buf.as_entire_binding() }],
        });
        let pipelines = Pipelines::new(device, &uniform_layout, 1);
        let underlay = super::underlay::UnderlayGpu::new(device, &uniform_layout, 1);
        Self {
            underlay,
            supported_samples,
            uniform_buf,
            uniform_layout,
            uniform_group,
            pipelines,
            blit: BlitPipeline::new(device, target),
            targets: None,
            static_key: None,
            opaque: DynBuffer::new("cad_opaque"),
            transparent: DynBuffer::new("cad_transparent"),
            edges: DynBuffer::new("cad_edges"),
            vertices: DynBuffer::new("cad_vertices"),
            highlight: DynBuffer::new("cad_highlight"),
            blend: DynBuffer::new("cad_blend"),
            quads: DynBuffer::new("cad_quads"),
            overlay: DynBuffer::new("cad_overlay"),
            extra: Default::default(),
        }
    }

    /// Largest supported sample count <= requested.
    fn pick_samples(&self, requested: u32) -> u32 {
        self.supported_samples.iter().copied().filter(|s| *s <= requested.max(1)).max().unwrap_or(1)
    }

    fn ensure_targets(&mut self, device: &wgpu::Device, size: [u32; 2], requested: u32) {
        let samples = self.pick_samples(requested);
        if self.pipelines.sample_count != samples {
            self.pipelines = Pipelines::new(device, &self.uniform_layout, samples);
        }
        if self.underlay.sample_count() != samples {
            self.underlay = super::underlay::UnderlayGpu::new(device, &self.uniform_layout, samples);
        }
        let ok = self.targets.as_ref().is_some_and(|t| t.size == size && t.samples == samples);
        if !ok {
            self.targets = Some(Targets::new(device, &self.blit, size, samples));
        }
    }

    fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, f: &ViewportFrame) {
        queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&f.uniforms));
        if self.static_key != Some(f.statics.key) {
            self.opaque.upload(device, queue, &f.statics.opaque);
            self.transparent.upload(device, queue, &f.statics.transparent);
            self.edges.upload(device, queue, &f.statics.edges);
            self.vertices.upload(device, queue, &f.statics.vertices);
            self.static_key = Some(f.statics.key);
        }
        self.highlight.upload(device, queue, &f.dynamic.highlight_tris);
        self.blend.upload(device, queue, &f.dynamic.blend_tris);
        self.quads.upload(device, queue, &f.dynamic.quads);
        self.overlay.upload(device, queue, &f.dynamic.overlay_quads);
        self.extra.upload(device, queue, &f.extra);
        self.underlay.upload(device, queue, &f.underlays);
    }

    /// Render the frame into the offscreen targets.
    pub fn render(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, f: &ViewportFrame) {
        self.ensure_targets(device, f.size_px, f.msaa);
        self.upload(device, queue, f);
        let Some(t) = &self.targets else { return };
        let (view, resolve) = t.color_attachment();
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("cad_viewport_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: resolve,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &t.depth_view,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            occlusion_query_set: None,
            timestamp_writes: None,
            multiview_mask: None,
        });
        let p = &self.pipelines;
        pass.set_bind_group(0, &self.uniform_group, &[]);
        pass.set_pipeline(&p.background);
        pass.draw(0..3, 0..1);
        pass.set_pipeline(&p.mesh_opaque);
        self.opaque.draw(&mut pass);
        self.extra.draw_caps(&mut pass);
        pass.set_pipeline(&p.mesh_blend);
        self.extra.draw_analysis(&mut pass);
        self.highlight.draw(&mut pass);
        self.underlay.draw(&mut pass, false);
        pass.set_pipeline(&p.quad_depth);
        self.edges.draw(&mut pass);
        self.extra.draw_lines(&mut pass);
        self.vertices.draw(&mut pass);
        self.quads.draw(&mut pass);
        pass.set_pipeline(&p.mesh_blend);
        self.transparent.draw(&mut pass);
        self.blend.draw(&mut pass);
        self.underlay.draw(&mut pass, true);
        pass.set_pipeline(&p.quad_overlay);
        self.overlay.draw(&mut pass);
    }

    /// Draw the resolved image into egui's pass (viewport already set by egui).
    pub fn blit(&self, pass: &mut wgpu::RenderPass<'static>) {
        if let Some(t) = &self.targets {
            pass.set_pipeline(&self.blit.pipeline);
            pass.set_bind_group(0, &t.blit_group, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    pub fn supported_samples(&self) -> &[u32] {
        &self.supported_samples
    }
}

/// MSAA sample counts usable for both offscreen targets on this device.
///
/// Without `TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES` on the *device*, wgpu only
/// accepts the WebGPU-guaranteed counts (1, 4) whatever the adapter reports;
/// asking for more is a fatal validation error (docs/ISSUES.md #6).
fn supported_sample_counts(device: &wgpu::Device, adapter: &wgpu::Adapter) -> Vec<u32> {
    if !device.features().contains(wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES) {
        return vec![1, 4];
    }
    let color = adapter.get_texture_format_features(COLOR_FORMAT).flags;
    let depth = adapter.get_texture_format_features(DEPTH_FORMAT).flags;
    filter_samples(|s| color.sample_count_supported(s) && depth.sample_count_supported(s))
}

/// 1 plus every count in {2, 4, 8} the predicate accepts.
fn filter_samples(ok: impl Fn(u32) -> bool) -> Vec<u32> {
    [1, 2, 4, 8].into_iter().filter(|s| *s == 1 || ok(*s)).collect()
}

#[cfg(test)]
mod tests {
    use super::filter_samples;

    #[test]
    fn sample_filter_always_keeps_one() {
        assert_eq!(filter_samples(|_| false), vec![1]);
        assert_eq!(filter_samples(|s| s != 8), vec![1, 2, 4]);
        assert_eq!(filter_samples(|_| true), vec![1, 2, 4, 8]);
    }
}
