//! Live section views: clip planes, CPU clipping and cap polygons.
//!
//! Convention: a [`ClipPlane`] removes the half-space its normal points into
//! (`normal·p > offset`); the viewer normally looks at the cut from that side,
//! so cap triangles face along `normal`.

mod cache;
mod cap;
mod clip;
mod hatch;
mod spec;
#[cfg(test)]
mod tests;

pub use cache::CapCache;
pub use cap::{body_caps, Cap};
pub use clip::{clip_mesh, clip_polyline, clip_triangle};
pub use hatch::hatch_lines;
pub use spec::{ClipPlane, SectionMode, SectionSpec};
