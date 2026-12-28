//! Bookkeeping of intersection points and segments: registration of points
//! on triangle edges (shared by both neighbours of an edge -> no
//! T-junctions), constraint segments per triangle, and segments lying on
//! triangle edges ("edge marks").

use super::ctx::{Ctx, PKey, Pt};
use crate::topology::{edge_key, EdgeKey};

/// Registers `p` on every edge it lies on (edges of `tris` for vertices).
pub fn register(ctx: &mut Ctx, p: Pt, tris: &[u32]) {
    let mut edges: Vec<EdgeKey> = Vec::new();
    if let Some(known) = ctx.pt_edges.get(&p.id) {
        edges.extend(known.iter().copied());
    }
    match p.key {
        PKey::V(_) => {
            for &t in tris {
                let on = ctx.point_edges_pt(p, t);
                let v = ctx.tris[t as usize];
                for k in 0..3 {
                    let (a, b) = (v[k], v[(k + 1) % 3]);
                    if on[k] && p.id != a && p.id != b {
                        edges.push(edge_key(a, b));
                    }
                }
            }
        }
        PKey::EP(e, _) => edges.push(e),
        PKey::EE(e, f) => {
            edges.push(e);
            edges.push(f);
        }
    }
    for e in edges {
        if p.id == e.0 || p.id == e.1 {
            continue;
        }
        let list = ctx.edge_pts.entry(e).or_default();
        if !list.contains(&p.id) {
            list.push(p.id);
        }
    }
}

/// Adds the intersection segment p-q to triangles `ta` and `tb`.
pub fn add_segment(ctx: &mut Ctx, p: Pt, q: Pt, ta: u32, tb: u32) {
    register(ctx, p, &[ta, tb]);
    register(ctx, q, &[ta, tb]);
    for t in [ta, tb] {
        let ep = ctx.point_edges_pt(p, t);
        let eq = ctx.point_edges_pt(q, t);
        if let Some(k) = (0..3).find(|&k| ep[k] && eq[k]) {
            let e = ctx.tri_edge(t, k);
            ctx.edge_marks.push((e, p.id, q.id));
            continue;
        }
        let w = ctx.work_mut(t);
        w.segs.push((p.id, q.id));
        if !ep.iter().any(|&x| x) {
            w.interior.push(p.id);
        }
        if !eq.iter().any(|&x| x) {
            w.interior.push(q.id);
        }
    }
}

/// Points on edge `e` (ends included) sorted along the edge.
pub fn sorted_edge_points(ctx: &Ctx, e: EdgeKey) -> Vec<u32> {
    let (a, b) = (ctx.pts[e.0 as usize], ctx.pts[e.1 as usize]);
    let d = b - a;
    let l2 = d.length_squared().max(f64::MIN_POSITIVE);
    let mut list: Vec<(f64, u32)> = ctx
        .edge_pts
        .get(&e)
        .map(|v| v.iter().filter(|&&p| p != e.0 && p != e.1).map(|&p| ((ctx.pts[p as usize] - a).dot(d) / l2, p)).collect())
        .unwrap_or_default();
    list.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
    list.dedup_by_key(|x| x.1);
    let mut out = vec![e.0];
    out.extend(list.into_iter().map(|x| x.1));
    out.push(e.1);
    out
}

/// Expands edge marks into the edge pieces (consecutive edge points) they cover.
pub fn resolve_edge_marks(ctx: &Ctx) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let mut cache: std::collections::HashMap<EdgeKey, Vec<u32>> = std::collections::HashMap::new();
    for &(e, p, q) in &ctx.edge_marks {
        let pts = cache.entry(e).or_insert_with(|| sorted_edge_points(ctx, e));
        let (Some(i), Some(j)) = (pts.iter().position(|&x| x == p), pts.iter().position(|&x| x == q)) else {
            out.push((p, q));
            continue;
        };
        let (i, j) = (i.min(j), i.max(j));
        for k in i..j {
            out.push((pts[k], pts[k + 1]));
        }
    }
    out
}
