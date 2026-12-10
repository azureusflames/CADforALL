//! Normal helpers.

use cad_core::DVec3;

/// Unit normal of triangle (a, b, c) (zero for degenerate triangles).
pub fn tri_normal(a: DVec3, b: DVec3, c: DVec3) -> DVec3 {
    let n = (b - a).cross(c - a);
    let l = n.length();
    if l > 0.0 && l.is_finite() { n / l } else { DVec3::ZERO }
}
