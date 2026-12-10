//! cad-geom: parametric curves and surfaces.
//!
//! `curve2` holds the 2D curves used by sketches and profiles — this is the
//! contract between `cad-sketch` (which produces regions) and `cad-kernel`
//! (which consumes them). `curve3`, `surface` and `nurbs` hold the exact 3D
//! geometry used by B-rep faces and edges; `convert` has 2D <-> 3D helpers.

// Index-based loops mirror the textbook geometry algorithms.
#![allow(clippy::needless_range_loop)]

pub mod convert;
pub mod curve2;
pub mod curve3;
pub mod nurbs;
pub mod profile;
pub mod sampling;
pub mod surface;

pub use curve2::Curve2;
pub use curve3::Curve3;
pub use nurbs::{NurbsCurve3, NurbsSurface};
pub use profile::{Loop2, Region2, Segment2};
pub use surface::Surface;
