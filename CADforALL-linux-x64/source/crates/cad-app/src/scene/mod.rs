//! Renderer-facing scene description.
//!
//! INTEGRATION CONTRACT: the model layer converts its document into a
//! [`RenderScene`] (no kernel types leak into the renderer). Ids are opaque
//! `u64`/`u32` values chosen by the producer and handed back in [`PickResult`]s.

pub mod analysis;
pub mod body;
pub mod demo;
pub mod highlight;
pub mod pick_result;
pub mod plane;
pub mod sketch;
pub mod sketch_decor;
pub mod underlay;

pub use body::{RenderBody, RenderEdge, RenderVertex};
pub use highlight::Highlights;
pub use pick_result::{PickResult, SceneRef};
pub use plane::RenderPlane;
pub use sketch::{SketchDimension, SketchEntity, SketchGeom, SketchOverlay, SketchStyle};
pub use sketch_decor::{ConstraintGlyph, DecorLabel, DecorLine, DecorRole, GlyphState, SketchDecor, SnapGlyph, SnapGlyphKind};

use cad_core::BBox3;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_SCENE_REVISION: AtomicU64 = AtomicU64::new(1);

/// Allocate a globally monotonic [`RenderScene::revision`] so Part Studio and
/// Assembly scenes never collide in renderer, pick, or section caches.
pub fn next_scene_revision() -> u64 {
    NEXT_SCENE_REVISION.fetch_add(1, Ordering::Relaxed)
}

/// Everything the 3D viewport draws (besides grid/triad/background which come from settings).
#[derive(Clone, Debug, Default)]
pub struct RenderScene {
    pub bodies: Vec<RenderBody>,
    pub planes: Vec<RenderPlane>,
    pub sketches: Vec<SketchOverlay>,
    /// Increment whenever geometry changes so GPU buffers / pick BVHs are rebuilt.
    /// Highlight changes do NOT need a revision bump.
    pub revision: u64,
}

impl RenderScene {
    /// Bounding box of all visible geometry (bodies, planes, sketches).
    pub fn bbox(&self) -> BBox3 {
        let mut b = BBox3::from_points(std::iter::empty());
        for body in self.bodies.iter().filter(|b| b.visible) {
            b = b.union(&body.mesh.bbox());
            for e in &body.edges {
                b = b.union(&BBox3::from_points(e.points.iter().copied()));
            }
        }
        for p in self.planes.iter().filter(|p| p.visible) {
            b = b.union(&BBox3::from_points(p.corners()));
        }
        for s in self.sketches.iter().filter(|s| s.visible) {
            b = b.union(&s.bbox());
        }
        b
    }

    pub fn body(&self, id: u64) -> Option<&RenderBody> {
        self.bodies.iter().find(|b| b.id == id)
    }

    /// Mark geometry as changed.
    pub fn touch(&mut self) {
        self.revision = next_scene_revision();
    }
}
