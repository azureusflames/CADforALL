//! Live section view in the 3D viewport (like Onshape's): up to three clip
//! planes applied on the GPU (shader discard), solid caps computed on the
//! CPU (`cad_inspect::section`), a draggable offset handle, and a clipped
//! copy of the scene so picking ignores cut-away geometry. The model is
//! never modified.

mod geometry;
mod handle;
mod pick_scene;
mod state;
#[cfg(test)]
mod tests;
pub mod window;

pub use geometry::{uniforms, SectionRuntime};
pub use handle::{interact, is_dragging, paint as paint_handle};
pub use state::{SectionPlane, SectionView};

/// Face id of cap triangles in the picking scene (occlude, never picked).
pub const CAP_FACE: u32 = u32::MAX;
