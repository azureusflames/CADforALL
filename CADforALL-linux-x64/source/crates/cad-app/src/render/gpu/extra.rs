//! Section-view caps and analysis overlays (print checks): extra geometry
//! drawn next to the static body buffers, each part re-uploaded only when its
//! key changes (dragging the section offset re-uploads the caps only).

use super::buffers::DynBuffer;
use super::types::{MeshVertex, QuadVertex};
use eframe::wgpu;
use std::sync::Arc;

/// Vertices plus a key that changes whenever the content changes.
#[derive(Debug, Default)]
pub struct Keyed<T> {
    pub key: u64,
    pub data: Vec<T>,
}

#[derive(Debug, Default, Clone)]
pub struct ExtraGeometry {
    /// Solid section caps (opaque, lit, depth-writing).
    pub caps: Arc<Keyed<MeshVertex>>,
    /// Cap outlines and hatch lines (depth-tested quads).
    pub cap_lines: Arc<Keyed<QuadVertex>>,
    /// Per-triangle analysis colours drawn over the bodies (same depth).
    pub analysis: Arc<Keyed<MeshVertex>>,
}

struct Slot {
    buf: DynBuffer,
    key: Option<u64>,
}

impl Slot {
    fn new(label: &'static str) -> Self {
        Slot { buf: DynBuffer::new(label), key: None }
    }
    fn sync<T: bytemuck::Pod>(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, k: &Keyed<T>) {
        if self.key != Some(k.key) {
            self.buf.upload(device, queue, &k.data);
            self.key = Some(k.key);
        }
    }
}

pub struct ExtraBuffers {
    caps: Slot,
    cap_lines: Slot,
    analysis: Slot,
}

impl Default for ExtraBuffers {
    fn default() -> Self {
        ExtraBuffers { caps: Slot::new("cad_section_caps"), cap_lines: Slot::new("cad_section_lines"), analysis: Slot::new("cad_analysis") }
    }
}

impl ExtraBuffers {
    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, g: &ExtraGeometry) {
        self.caps.sync(device, queue, &g.caps);
        self.cap_lines.sync(device, queue, &g.cap_lines);
        self.analysis.sync(device, queue, &g.analysis);
    }
    /// With the opaque mesh pipeline bound.
    pub fn draw_caps(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.caps.buf.draw(pass);
    }
    /// With the blended mesh pipeline bound (depth test, no write).
    pub fn draw_analysis(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.analysis.buf.draw(pass);
    }
    /// With the depth-tested quad pipeline bound.
    pub fn draw_lines(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.cap_lines.buf.draw(pass);
    }
}
