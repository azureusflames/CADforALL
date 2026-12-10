//! Offscreen render targets (MSAA colour + depth + resolved colour).

use eframe::wgpu;
use super::pipelines::{BlitPipeline, COLOR_FORMAT, DEPTH_FORMAT};

pub struct Targets {
    pub size: [u32; 2],
    pub samples: u32,
    /// MSAA colour (None when samples == 1).
    pub msaa_view: Option<wgpu::TextureView>,
    pub depth_view: wgpu::TextureView,
    pub resolve_view: wgpu::TextureView,
    pub blit_group: wgpu::BindGroup,
}

fn texture(device: &wgpu::Device, label: &str, size: [u32; 2], samples: u32, format: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

impl Targets {
    pub fn new(device: &wgpu::Device, blit: &BlitPipeline, size: [u32; 2], samples: u32) -> Self {
        let size = [size[0].clamp(1, 8192), size[1].clamp(1, 8192)];
        let att = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let msaa_view = (samples > 1).then(|| texture(device, "cad_msaa", size, samples, COLOR_FORMAT, att));
        let depth_view = texture(device, "cad_depth", size, samples, DEPTH_FORMAT, att);
        let resolve_view = texture(device, "cad_resolve", size, 1, COLOR_FORMAT, att | wgpu::TextureUsages::TEXTURE_BINDING);
        let blit_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cad_blit_group"),
            layout: &blit.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&resolve_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&blit.sampler) },
            ],
        });
        Self { size, samples, msaa_view, depth_view, resolve_view, blit_group }
    }

    /// (render target view, resolve target) for the colour attachment.
    pub fn color_attachment(&self) -> (&wgpu::TextureView, Option<&wgpu::TextureView>) {
        match &self.msaa_view {
            Some(m) => (m, Some(&self.resolve_view)),
            None => (&self.resolve_view, None),
        }
    }
}
