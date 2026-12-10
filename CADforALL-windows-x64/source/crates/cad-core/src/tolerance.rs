//! Global geometric tolerances (lengths in mm).

/// Two points closer than this are considered coincident.
pub const LINEAR_TOL: f64 = 1e-6;
/// Angular tolerance in radians for parallel / perpendicular tests.
pub const ANGULAR_TOL: f64 = 1e-9;
/// Default chordal deviation used when tessellating for display.
pub const DEFAULT_CHORD_TOL: f64 = 0.01;
/// Default maximum angle between adjacent facets when tessellating curved faces.
pub const DEFAULT_ANGLE_TOL: f64 = 0.15;

#[inline]
pub fn near_zero(x: f64) -> bool {
    x.abs() < LINEAR_TOL
}

#[inline]
pub fn near_eq(a: f64, b: f64) -> bool {
    (a - b).abs() < LINEAR_TOL
}
