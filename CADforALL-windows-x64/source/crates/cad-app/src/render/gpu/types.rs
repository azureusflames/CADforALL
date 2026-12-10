//! GPU vertex and uniform layouts (must match the WGSL shaders).

use eframe::wgpu;
use bytemuck::{Pod, Zeroable};

/// Shaded triangle vertex. A zero normal means "unlit" (planes, overlays).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct MeshVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    /// Linear, unmultiplied RGBA.
    pub color: [f32; 4],
}

impl MeshVertex {
    pub const ATTRS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4];
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Self>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &Self::ATTRS }
    }
}

/// One corner of a screen-space quad. Lines: `a`→`b` segment, `params = (end 0|1, side ±1, width px, depth bias)`.
/// Points: `a` = `b` = centre, `params = (corner x ±1, corner y ±1, size px, depth bias)` and `kind = 1`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct QuadVertex {
    pub a: [f32; 3],
    pub kind: f32,
    pub b: [f32; 3],
    pub _pad: f32,
    pub color: [f32; 4],
    pub params: [f32; 4],
}

impl QuadVertex {
    pub const ATTRS: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Float32, 2 => Float32x3, 3 => Float32, 4 => Float32x4, 5 => Float32x4
    ];
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Self>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &Self::ATTRS }
    }
}

/// Per-frame uniforms.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct Uniforms {
    pub view_proj: [[f32; 4]; 4],
    /// xyz = eye position, w = 1 for orthographic.
    pub eye: [f32; 4],
    /// xyz = camera forward.
    pub forward: [f32; 4],
    /// xyz = key light direction (towards the light).
    pub light_dir: [f32; 4],
    /// (width px, height px, 1/width, 1/height)
    pub viewport: [f32; 4],
    /// (ambient, diffuse, specular, shininess)
    pub lighting: [f32; 4],
    pub bg_top: [f32; 4],
    pub bg_bottom: [f32; 4],
    /// Section view clip planes: xyz = unit normal, w = offset; geometry with
    /// `dot(n, p) > w` is cut away (see `common.wgsl::section_clipped`).
    pub section: [[f32; 4]; 3],
    /// (plane count 0-3, mode 0 = keep inside / 1 = cut corner, tolerance, 0)
    pub section_info: [f32; 4],
}
