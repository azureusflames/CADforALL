//! Generic intersection by polyline subdivision plus Newton refinement.

use super::diff::tangent_at;
use super::intersect::CurveHit;
use cad_core::{cross2, DVec2};
use cad_geom::Curve2;

fn samples(c: &Curve2) -> usize {
    match c {
        Curve2::Line { .. } => 1,
        _ => 256,
    }
}

/// Intersections of arbitrary bounded curves.
pub fn intersect_generic(a: &Curve2, b: &Curve2, tol: f64) -> Vec<CurveHit> {
    let (na, nb) = (samples(a), samples(b));
    let pa: Vec<DVec2> = (0..=na).map(|i| a.point_at(i as f64 / na as f64)).collect();
    let pb: Vec<DVec2> = (0..=nb).map(|i| b.point_at(i as f64 / nb as f64)).collect();
    let mut out: Vec<CurveHit> = Vec::new();
    for i in 0..na {
        let (a0, a1) = (pa[i], pa[i + 1]);
        let (amin, amax) = (a0.min(a1) - DVec2::splat(tol), a0.max(a1) + DVec2::splat(tol));
        for j in 0..nb {
            let (b0, b1) = (pb[j], pb[j + 1]);
            if b0.max(b1).cmplt(amin).any() || b0.min(b1).cmpgt(amax).any() {
                continue;
            }
            let Some((s, u)) = seg_seg(a0, a1, b0, b1) else { continue };
            let ta = (i as f64 + s) / na as f64;
            let tb = (j as f64 + u) / nb as f64;
            if let Some(h) = refine(a, b, ta, tb, tol)
                && !out.iter().any(|o| (o.point - h.point).length() < tol * 10.0)
            {
                out.push(h);
            }
        }
    }
    out
}

fn seg_seg(a0: DVec2, a1: DVec2, b0: DVec2, b1: DVec2) -> Option<(f64, f64)> {
    let (da, db) = (a1 - a0, b1 - b0);
    let den = cross2(da, db);
    if den.abs() < 1e-300 {
        return None;
    }
    let w = b0 - a0;
    let s = cross2(w, db) / den;
    let u = cross2(w, da) / den;
    let e = 1e-6;
    (s >= -e && s <= 1.0 + e && u >= -e && u <= 1.0 + e).then_some((s.clamp(0.0, 1.0), u.clamp(0.0, 1.0)))
}

/// Newton iteration on A(ta) - B(tb) = 0.
fn refine(a: &Curve2, b: &Curve2, mut ta: f64, mut tb: f64, tol: f64) -> Option<CurveHit> {
    for _ in 0..30 {
        let f = a.point_at(ta) - b.point_at(tb);
        if f.length() < tol * 1e-3 {
            break;
        }
        let (da, db) = (tangent_at(a, ta), -tangent_at(b, tb));
        let det = cross2(da, db);
        if det.abs() < 1e-300 {
            break;
        }
        // solve [da db] [dx dy]^T = -f
        let dx = cross2(-f, db) / det;
        let dy = cross2(da, -f) / det;
        ta = (ta + dx).clamp(0.0, 1.0);
        tb = (tb + dy).clamp(0.0, 1.0);
    }
    let (p, q) = (a.point_at(ta), b.point_at(tb));
    ((p - q).length() <= tol).then_some(CurveHit { ta, tb, point: (p + q) * 0.5 })
}
