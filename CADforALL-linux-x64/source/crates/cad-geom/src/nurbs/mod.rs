//! Non-uniform rational B-splines: basis functions, curves and surfaces.

pub mod basis;
pub mod curve;
pub mod surface;

pub use curve::NurbsCurve3;
pub use surface::NurbsSurface;
