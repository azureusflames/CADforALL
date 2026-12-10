//! CPU-side geometry handed to the GPU each frame.

use super::types::{MeshVertex, QuadVertex, Uniforms};
use std::sync::Arc;

/// Geometry that changes only with the scene revision / display style.
#[derive(Default, Debug)]
pub struct StaticGeometry {
    /// Unique per build; the renderer re-uploads when it changes.
    pub key: u64,
    pub opaque: Vec<MeshVertex>,
    pub transparent: Vec<MeshVertex>,
    pub edges: Vec<QuadVertex>,
    pub vertices: Vec<QuadVertex>,
}

/// Geometry rebuilt every frame (small): highlights, grid, triad, planes, sketches.
#[derive(Default, Debug)]
pub struct DynamicGeometry {
    /// Hovered/selected faces redrawn on top of the opaque pass.
    pub highlight_tris: Vec<MeshVertex>,
    /// Depth-tested transparent triangles (planes, regions).
    pub blend_tris: Vec<MeshVertex>,
    /// Depth-tested lines/points.
    pub quads: Vec<QuadVertex>,
    /// Always-on-top lines/points (active sketch).
    pub overlay_quads: Vec<QuadVertex>,
}

#[derive(Debug)]
pub struct ViewportFrame {
    pub size_px: [u32; 2],
    pub msaa: u32,
    pub uniforms: Uniforms,
    pub statics: Arc<StaticGeometry>,
    pub dynamic: DynamicGeometry,
    /// Section caps and analysis overlays (see `extra.rs`).
    pub extra: super::extra::ExtraGeometry,
    /// Image underlays (textured quads, ADR-031).
    pub underlays: Vec<crate::scene::underlay::UnderlayQuad>,
}
