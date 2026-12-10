//! Per-vertex offset directions used for drafted extrusions.

use super::common::tangent2;
use crate::tess::SampledLoop;
use cad_core::DVec2;
use cad_geom::Curve2;

fn right(t: DVec2) -> DVec2 {
    DVec2::new(t.y, -t.x)
}

fn miter(n1: DVec2, n2: DVec2) -> DVec2 {
    let d = 1.0 + n1.dot(n2);
    if d < 0.2 { (n1 + n2).normalize_or_zero() * 2.2 } else { (n1 + n2) / d }
}

/// For every loop vertex a vector `m` such that `p + m * o` moves the loop
/// outward (away from the material) by distance `o`.
pub fn offset_dirs(l: &SampledLoop) -> Vec<DVec2> {
    let n = l.points.len();
    (0..n)
        .map(|i| {
            let ip = (i + n - 1) % n;
            let (s_in, s_out) = (l.edge_segment[ip], l.edge_segment[i]);
            let e_in = (l.points[i] - l.points[ip]).normalize_or_zero();
            let e_out = (l.points[(i + 1) % n] - l.points[i]).normalize_or_zero();
            let poly = miter(right(e_in), right(e_out));
            let curve = &l.segments[s_out].1;
            if s_in == s_out {
                if let Curve2::Arc { center, .. } | Curve2::Circle { center, .. } = curve {
                    let r = (l.points[i] - *center).normalize_or_zero();
                    return if r.dot(poly) >= 0.0 { r } else { -r };
                }
                return poly;
            }
            let t_in = tangent2(&l.segments[s_in].1, 1.0);
            let t_out = tangent2(curve, 0.0);
            miter(right(t_in), right(t_out))
        })
        .collect()
}
