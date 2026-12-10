//! cad-mesh: indexed triangle meshes with per-triangle face ids.
//!
//! CONTRACT (used by cad-kernel, cad-io, cad-drawing, cad-app):
//! * [`Mesh`] — positions + triangles (CCW = outward) + `face_ids` (one u32 per
//!   triangle, opaque to this crate, preserved through every operation).
//! * [`boolean::boolean`] — robust union/difference/intersection of two closed
//!   meshes; output triangles keep the face id of the triangle they came from.
//!
//! Module map:
//! * [`primitives`] — box / cylinder / sphere / cone generators.
//! * [`bvh`] — AABB tree (overlap queries, ray casts, nearest queries).
//! * [`query`] — ray picking, closest point, point-in-mesh, interference.
//! * [`props`] — volume, area, centroid, inertia, per-face-id area.
//! * [`topology`] — edge maps, closedness/manifoldness, components, feature
//!   edges, crease-aware vertex normals.
//! * [`repair`] — welding, degenerate/sliver removal, orientation, hole filling.
//! * [`section`] — plane sections as closed polylines.
//! * [`transform`] — transform / merge / flip / mirror helpers.
//! * [`geom`] — small exact-ish geometric helpers shared by the modules above.

pub mod boolean;
pub mod bvh;
pub mod geom;
pub mod mesh;
pub mod primitives;
pub mod props;
pub mod query;
pub mod repair;
pub mod section;
pub mod topology;
pub mod transform;

pub use boolean::{boolean, boolean_with, BoolOp, BoolOptions};
pub use bvh::Bvh;
pub use mesh::Mesh;

#[derive(Debug, thiserror::Error)]
pub enum MeshError {
    #[error("mesh is not closed (has boundary edges)")]
    NotClosed,
    #[error("boolean failed: {0}")]
    BooleanFailed(String),
    #[error("empty result")]
    Empty,
}
