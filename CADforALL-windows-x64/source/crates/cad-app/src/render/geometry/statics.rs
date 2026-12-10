//! Static geometry (bodies, edges, vertices) — rebuilt only when the scene revision
//! or the display style changes.

use super::style::{GeoStyle, EDGE_BIAS, POINT_BIAS};
use super::{mesh, quads};
use crate::render::gpu::StaticGeometry;
use crate::scene::RenderScene;
use crate::theme::color_util::linear_unmul;
use std::sync::Arc;

pub fn build(scene: &RenderScene, style: &GeoStyle, key: u64) -> StaticGeometry {
    let mut g = StaticGeometry { key, ..Default::default() };
    let edge_col = linear_unmul(style.edge, 1.0);
    let vert_col = linear_unmul(style.vertex, 1.0);
    for b in scene.bodies.iter().filter(|b| b.visible) {
        let target = if b.opacity < 0.999 { &mut g.transparent } else { &mut g.opaque };
        mesh::body_vertices(b, style.face, target);
        if style.show_edges {
            for e in &b.edges {
                quads::polyline(&mut g.edges, &e.points, edge_col, style.edge_width, EDGE_BIAS);
            }
        }
        if style.show_vertices {
            for v in &b.vertices {
                quads::point(&mut g.vertices, v.position, vert_col, style.vertex_size, POINT_BIAS);
            }
        }
    }
    // body edges and vertices are cut by the section view (QuadVertex::_pad flag)
    for v in g.edges.iter_mut().chain(g.vertices.iter_mut()) {
        v._pad = 1.0;
    }
    g
}

/// Caches the static geometry and rebuilds it when inputs change.
#[derive(Default)]
pub struct StaticCache {
    inputs: Option<(u64, GeoStyle)>,
    geo: Arc<StaticGeometry>,
    next_key: u64,
}

impl StaticCache {
    pub fn get(&mut self, scene: &RenderScene, style: &GeoStyle) -> Arc<StaticGeometry> {
        let inputs = (scene.revision, style.clone());
        if self.inputs.as_ref() != Some(&inputs) {
            self.next_key += 1;
            self.geo = Arc::new(build(scene, style, self.next_key));
            self.inputs = Some(inputs);
        }
        self.geo.clone()
    }
}
