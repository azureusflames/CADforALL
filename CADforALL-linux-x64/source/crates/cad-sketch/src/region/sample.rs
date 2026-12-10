//! Interior sample point of a polygon with holes (scan-line method).

use cad_core::DVec2;

/// A point strictly inside the region bounded by `polys[0]` minus `polys[1..]`.
pub(crate) fn interior_point(polys: &[Vec<DVec2>]) -> DVec2 {
    let (mut ymin, mut ymax) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in polys.iter().flatten() {
        ymin = ymin.min(p.y);
        ymax = ymax.max(p.y);
    }
    let mut best: Option<(f64, DVec2)> = None;
    for f in [0.5, 0.382, 0.618, 0.236, 0.764, 0.146, 0.854, 0.09, 0.91] {
        let y = ymin + (ymax - ymin) * f;
        let mut xs: Vec<f64> = Vec::new();
        for poly in polys {
            let n = poly.len();
            for i in 0..n {
                let (a, b) = (poly[i], poly[(i + 1) % n]);
                if (a.y > y) != (b.y > y) {
                    xs.push(a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x));
                }
            }
        }
        xs.sort_by(|a, b| a.total_cmp(b));
        for pair in xs.as_chunks::<2>().0 {
            let w = pair[1] - pair[0];
            if best.is_none_or(|(bw, _)| w > bw) {
                best = Some((w, DVec2::new(0.5 * (pair[0] + pair[1]), y)));
            }
        }
    }
    best.map(|b| b.1).unwrap_or_else(|| polys.first().and_then(|p| p.first().copied()).unwrap_or(DVec2::ZERO))
}
