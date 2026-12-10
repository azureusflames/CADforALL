//! Refinement step estimation and interior sample points.

use super::cdt::point_in_loops;
use super::domain::UvPt;
use super::Tol;
use crate::step::import::geom::Surface;
use cad_core::DVec2;

pub struct Steps {
    /// Parameter steps (u, v); infinite when no refinement is needed.
    pub step: DVec2,
    /// Average |Su|, |Sv| (parameter → length scale).
    pub scale: DVec2,
}

/// Estimate parameter steps meeting the chord / angle tolerances from
/// second derivatives sampled over the domain box.
pub fn steps(s: &Surface, lo: DVec2, hi: DVec2, tol: Tol) -> Steps {
    let size = (hi - lo).max(DVec2::splat(1e-9));
    let mut step = DVec2::splat(f64::INFINITY);
    let mut scale = DVec2::ZERO;
    let n = 5;
    let mut cnt = 0.0;
    for i in 0..n {
        for j in 0..n {
            let u = lo.x + size.x * (i as f64 + 0.5) / n as f64;
            let v = lo.y + size.y * (j as f64 + 0.5) / n as f64;
            let p = s.eval(u, v);
            for axis in 0..2 {
                let h = if axis == 0 { size.x } else { size.y } / 40.0;
                let e = |k: f64| if axis == 0 { s.eval(u + k * h, v) } else { s.eval(u, v + k * h) };
                let d1 = (e(1.0) - e(-1.0)).length() / (2.0 * h);
                let d2 = (e(1.0) - p * 2.0 + e(-1.0)).length() / (h * h);
                if axis == 0 { scale.x += d1 } else { scale.y += d1 }
                if d2 > 1e-12 * (1.0 + d1) {
                    let st = (8.0 * tol.chord / d2).sqrt().min(tol.angle * d1 / d2);
                    if axis == 0 { step.x = step.x.min(st) } else { step.y = step.y.min(st) }
                }
            }
            cnt += 1.0;
        }
    }
    let scale = (scale / cnt).max(DVec2::splat(1e-9));
    let min_step = size / 100.0;
    Steps { step: step.max(min_step), scale }
}

fn seg_dist(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let ab = b - a;
    let t = if ab.length_squared() > 0.0 { ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    (a + ab * t - p).length()
}

/// Grid points strictly inside the domain and away from its boundary.
pub fn interior_points(loops: &[Vec<UvPt>], st: &Steps) -> Vec<DVec2> {
    let (mut lo, mut hi) = (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY));
    for p in loops.iter().flatten() {
        lo = lo.min(p.uv);
        hi = hi.max(p.uv);
    }
    let size = hi - lo;
    if !size.is_finite() || (st.step.x >= size.x && st.step.y >= size.y) {
        return Vec::new();
    }
    let nu = ((size.x / st.step.x).ceil() as usize).clamp(1, 100);
    let nv = ((size.y / st.step.y).ceil() as usize).clamp(1, 100);
    let du = size.x / nu as f64;
    let dv = size.y / nv as f64;
    let clearance = 0.4 * (du * st.scale.x).min(dv * st.scale.y);
    let segs: Vec<(DVec2, DVec2)> = loops
        .iter()
        .flat_map(|l| (0..l.len()).map(move |i| (l[i].uv * st.scale, l[(i + 1) % l.len()].uv * st.scale)))
        .collect();
    let mut out = Vec::new();
    for i in 0..nu {
        for j in 0..nv {
            let p = lo + DVec2::new(du * (i as f64 + 0.5), dv * (j as f64 + 0.5));
            if !point_in_loops(p, loops) {
                continue;
            }
            let q = p * st.scale;
            if segs.iter().all(|(a, b)| seg_dist(q, *a, *b) > clearance) {
                out.push(p);
            }
        }
    }
    out
}
