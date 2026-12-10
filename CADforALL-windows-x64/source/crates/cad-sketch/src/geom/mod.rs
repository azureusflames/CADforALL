//! Geometry utilities on [`cad_geom::Curve2`]: conversion from sketch entities,
//! splines, sub-curves, closest points and curve–curve intersections.

pub mod bbox;
pub mod circle;
pub mod closest;
pub mod convert;
pub mod diff;
pub mod intersect;
mod intersect_generic;
pub mod spline;
pub mod subcurve;

pub use closest::{closest_point, ClosestPoint};
pub use convert::build_curve2;
pub use diff::{curvature_at, tangent_at};
pub use intersect::{intersect_curves, CurveHit};
pub use subcurve::sub_curve;
