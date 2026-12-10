//! Shared edge sampling.

use super::{Pool, Tol};
use crate::step::import::build::Builder;
use crate::step::import::geom::Curve3;
use cad_core::DVec3;

fn vertex(b: &Builder, pool: &mut Pool, v: Option<&crate::step::parser::Value>) -> Option<(u32, DVec3)> {
    let id = v?.as_ref_id()?;
    let p = b.point(v)?;
    if let Some(&i) = pool.verts.get(&id) {
        return Some((i, p));
    }
    let i = pool.add(p);
    pool.verts.insert(id, i);
    Some((i, p))
}

/// Pool indices along an EDGE_CURVE from its start to its end vertex.
pub fn edge_samples(b: &Builder, pool: &mut Pool, id: u64, tol: Tol) -> Option<Vec<u32>> {
    if let Some(s) = pool.edges.get(&id) {
        return Some(s.clone());
    }
    let e = b.f.get(id)?;
    if e.kind() != "EDGE_CURVE" {
        return None;
    }
    let (i0, p0) = vertex(b, pool, e.arg(1))?;
    let (i1, p1) = vertex(b, pool, e.arg(2))?;
    let same = e.arg(4).and_then(|v| v.as_bool()).unwrap_or(true);
    let curve = b.curve(e.arg(3));
    let mut out = vec![i0];
    if let Some(c) = curve.filter(|c| !c.is_line()) {
        let closed = i0 == i1 || (p0 - p1).length() < 1e-7 * (1.0 + p0.length());
        let ts = params(&c, p0, p1, same, closed, tol);
        for t in &ts[1..ts.len() - 1] {
            out.push(pool.add(c.eval(*t)));
        }
    }
    out.push(i1);
    pool.edges.insert(id, out.clone());
    Some(out)
}

/// Parameter values (including both ends) sampling the edge.
fn params(c: &Curve3, p0: DVec3, p1: DVec3, same: bool, closed: bool, tol: Tol) -> Vec<f64> {
    let t0 = c.closest(p0);
    let mut t1 = c.closest(p1);
    if let Some(per) = c.period() {
        let mut d = if same { (t1 - t0).rem_euclid(per) } else { (t0 - t1).rem_euclid(per) };
        if closed && (d < 1e-6 * per || d > per * (1.0 - 1e-6)) {
            d = per;
        }
        t1 = if same { t0 + d } else { t0 - d };
    }
    let n0 = match c {
        Curve3::Circle { r, .. } => segs_for(*r, (t1 - t0).abs(), tol),
        Curve3::Ellipse { a, b, .. } => segs_for(a.max(*b), (t1 - t0).abs(), tol),
        Curve3::Polyline(v) => {
            // Keep the polyline's own vertices.
            let (a, b) = (t0.min(t1), t0.max(t1));
            let mut ts: Vec<f64> = vec![t0];
            let inner: Vec<f64> = (0..v.len()).map(|i| i as f64).filter(|&x| x > a + 1e-9 && x < b - 1e-9).collect();
            if t1 > t0 { ts.extend(inner) } else { ts.extend(inner.into_iter().rev()) }
            ts.push(t1);
            return ts;
        }
        Curve3::BSpline { c: n, .. } => (n.cp.len() * 2).clamp(4, 400),
        Curve3::Line { .. } => 1,
    };
    let mut ts: Vec<f64> = (0..=n0).map(|i| t0 + (t1 - t0) * i as f64 / n0 as f64).collect();
    // Adaptive refinement on chordal deviation.
    for _ in 0..6 {
        let mut next = vec![ts[0]];
        let mut changed = false;
        for w in ts.windows(2) {
            let (a, b) = (c.eval(w[0]), c.eval(w[1]));
            let mid = 0.5 * (w[0] + w[1]);
            let dev = (c.eval(mid) - (a + b) * 0.5).length();
            if dev > tol.chord && next.len() < 4000 {
                next.push(mid);
                changed = true;
            }
            next.push(w[1]);
        }
        ts = next;
        if !changed {
            break;
        }
    }
    ts
}

fn segs_for(r: f64, sweep: f64, tol: Tol) -> usize {
    let max_ang = if r > tol.chord { 2.0 * (1.0 - tol.chord / r).clamp(-1.0, 1.0).acos() } else { tol.angle };
    let step = max_ang.min(tol.angle).max(1e-3);
    ((sweep / step).ceil() as usize).clamp(1, 4096)
}
