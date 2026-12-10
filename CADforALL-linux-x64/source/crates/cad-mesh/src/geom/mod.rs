//! Small geometric helpers (triangles, segments, solid angles, projections).

mod project;
mod segment;
mod triangle;
mod tritri;

pub use project::Proj2;
pub use segment::{point_segment, segment_segment, SegSeg};
pub use triangle::{
    closest_point_on_triangle, ray_triangle, solid_angle, tri_area, tri_normal, tri_unit_normal,
};
pub use tritri::tri_tri_intersect;
