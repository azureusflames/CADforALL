//! Small vector helpers for residuals.

use cad_core::{cross2, DVec2};

/// Unit vector (zero stays zero).
pub fn unit(d: DVec2) -> DVec2 {
    let l = d.length();
    if l < 1e-300 { d } else { d / l }
}

/// Signed distance of `p` from the infinite line through `a`, `b`.
pub fn line_dist(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let d = b - a;
    let l = d.length();
    if l < 1e-300 { (p - a).length() } else { cross2(d, p - a) / l }
}
