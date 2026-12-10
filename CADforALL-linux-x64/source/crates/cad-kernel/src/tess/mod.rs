//! Tessellation helpers for feature builders: curve sampling, constrained
//! Delaunay triangulation of planar polygons with holes, and the
//! [`ShellBuilder`] that collects shared vertices + face-labelled triangles.

pub mod builder;
pub mod cdt;
pub mod params;
pub mod profile;

pub use builder::ShellBuilder;
pub use cdt::triangulate_polygon;
pub use params::TessParams;
pub use profile::{sample_region, SampledLoop, SampledRegion};
