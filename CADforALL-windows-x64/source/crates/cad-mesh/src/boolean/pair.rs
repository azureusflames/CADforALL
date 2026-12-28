//! Intersection of one triangle of A with one triangle of B.
//!
//! Non-coplanar pairs: each triangle meets the plane-plane line in an
//! interval whose ends are vertices on the other plane or edges crossing it.
//! Ends are canonicalised (an edge crossing at the other triangle's vertex or
//! edge becomes that vertex / edge-edge point) and the overlap of the two
//! intervals is the intersection segment.

use super::ctx::{Ctx, PKey, Pt};
use crate::topology::edge_key;

fn all_strict_same(s: [i8; 3]) -> bool {
    (s[0] > 0 && s[1] > 0 && s[2] > 0) || (s[0] < 0 && s[1] < 0 && s[2] < 0)
}

/// Processes triangles `ta` (of A) and `tb` (of B), global indices.
pub fn process_pair(ctx: &mut Ctx, ta: u32, tb: u32) {
    let (va, vb) = (ctx.tris[ta as usize], ctx.tris[tb as usize]);
    let sa = va.map(|v| ctx.side(v, tb));
    let sb = vb.map(|v| ctx.side(v, ta));
    if all_strict_same(sa) || all_strict_same(sb) {
        return;
    }
    let dir = ctx.normals[ta as usize].cross(ctx.normals[tb as usize]);
    if (sa == [0; 3] && sb == [0; 3]) || dir.length_squared() < 1e-20 {
        super::coplanar::process(ctx, ta, tb);
        return;
    }
    let dir = dir.normalize();
    let ca = interval(ctx, ta, sa, tb);
    let cb = interval(ctx, tb, sb, ta);
    if ca.is_empty() || cb.is_empty() {
        return;
    }
    let ends = |ctx: &mut Ctx, c: &[PKey]| -> ((Pt, f64), (Pt, f64)) {
        let mut v: Vec<(Pt, f64)> = c
            .iter()
            .map(|&k| {
                let p = ctx.point(k);
                (p, dir.dot(ctx.pts[p.id as usize]))
            })
            .collect();
        v.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.key.cmp(&b.0.key)));
        (v[0], v[v.len() - 1])
    };
    let (alo, ahi) = ends(ctx, &ca);
    let (blo, bhi) = ends(ctx, &cb);
    let tol = ctx.eps;
    let lo = pick(alo, blo, tol, true);
    let hi = pick(ahi, bhi, tol, false);
    if lo.1 > hi.1 + tol {
        return;
    }
    let tris = [ta, tb];
    if lo.0.key == hi.0.key || (hi.1 - lo.1).abs() <= tol {
        super::segments::register(ctx, lo.0, &tris);
        super::segments::register(ctx, hi.0, &tris);
        return;
    }
    super::segments::add_segment(ctx, lo.0, hi.0, ta, tb);
}

/// Chooses the larger (`max`) or smaller end of two interval ends; near ties
/// prefer the lower-dimensional key so equal points share one key.
fn pick(x: (Pt, f64), y: (Pt, f64), tol: f64, max: bool) -> (Pt, f64) {
    if x.0.key == y.0.key {
        return x;
    }
    let (bigger, smaller) = if x.1 >= y.1 { (x, y) } else { (y, x) };
    if (x.1 - y.1).abs() > tol {
        return if max { bigger } else { smaller };
    }
    if (y.0.key.rank(), y.0.key) < (x.0.key.rank(), x.0.key) { y } else { x }
}

/// Canonical keys of the ends of triangle `t`'s interval on the other plane.
fn interval(ctx: &mut Ctx, t: u32, s: [i8; 3], other: u32) -> Vec<PKey> {
    let v = ctx.tris[t as usize];
    let mut out = Vec::with_capacity(3);
    for i in 0..3 {
        if s[i] == 0 {
            out.push(PKey::V(v[i]));
        }
    }
    for i in 0..3 {
        let j = (i + 1) % 3;
        if s[i] * s[j] < 0 {
            out.push(canon_ep(ctx, edge_key(v[i], v[j]), other));
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Key of the crossing of edge `e` with the plane of triangle `other`.
pub fn canon_ep(ctx: &Ctx, e: crate::topology::EdgeKey, other: u32) -> PKey {
    let vo = ctx.tris[other as usize];
    for &w in &vo {
        if ctx.on_edge(w, e) {
            return PKey::V(w);
        }
    }
    for k in 0..3 {
        let f = ctx.tri_edge(other, k);
        if ctx.edges_cross(e, f) {
            return PKey::ee(e, f);
        }
    }
    PKey::EP(e, other)
}
