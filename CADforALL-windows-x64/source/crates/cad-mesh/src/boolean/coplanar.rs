//! Coplanar triangle pairs: the parts of each triangle's edges that lie
//! inside the other triangle become constraints, so overlap regions are
//! bounded by fragment edges on both sides.

use super::ctx::{Ctx, PKey};
use crate::geom::Proj2;
use crate::topology::edge_key;
use robust::{orient2d, Coord};

pub fn process(ctx: &mut Ctx, ta: u32, tb: u32) {
    clip_edges(ctx, tb, ta);
    clip_edges(ctx, ta, tb);
}

/// True if input vertex `w` lies in the closed triangle `t` (coplanar).
fn inside_closed(ctx: &Ctx, w: u32, t: u32, proj: &Proj2) -> bool {
    let v = ctx.tris[t as usize];
    if v.contains(&w) {
        return true;
    }
    if ctx.side(w, t) != 0 {
        return false;
    }
    if (0..3).any(|k| ctx.on_edge(w, ctx.tri_edge(t, k))) {
        return true;
    }
    let c = |i: u32| {
        let p = proj.apply(ctx.pts[i as usize]);
        Coord { x: p.x, y: p.y }
    };
    (0..3).all(|k| orient2d(c(v[k]), c(v[(k + 1) % 3]), c(w)) > 0.0)
}

/// Adds the portions of `src`'s edges inside `dst` as segments.
fn clip_edges(ctx: &mut Ctx, src: u32, dst: u32) {
    let proj = Proj2::from_normal(ctx.normals[dst as usize]);
    let vs = ctx.tris[src as usize];
    let vd = ctx.tris[dst as usize];
    for k in 0..3 {
        let e = edge_key(vs[k], vs[(k + 1) % 3]);
        let (a, b) = (ctx.pts[e.0 as usize], ctx.pts[e.1 as usize]);
        let d = b - a;
        let l2 = d.length_squared();
        if l2 == 0.0 {
            continue;
        }
        let mut cands: Vec<(f64, PKey)> = Vec::new();
        for w in [e.0, e.1] {
            if inside_closed(ctx, w, dst, &proj) {
                cands.push(((ctx.pts[w as usize] - a).dot(d) / l2, PKey::V(w)));
            }
        }
        for &u in &vd {
            if ctx.on_edge(u, e) {
                cands.push(((ctx.pts[u as usize] - a).dot(d) / l2, PKey::V(u)));
            }
        }
        for j in 0..3 {
            let f = ctx.tri_edge(dst, j);
            if ctx.edges_cross(e, f) {
                let p = ctx.point(PKey::ee(e, f));
                cands.push(((ctx.pts[p.id as usize] - a).dot(d) / l2, p.key));
            }
        }
        cands.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
        cands.dedup_by_key(|x| x.1);
        let pts: Vec<_> = cands.iter().map(|c| ctx.point(c.1)).collect();
        if pts.len() == 1 {
            super::segments::register(ctx, pts[0], &[src, dst]);
        }
        for w in pts.windows(2) {
            if w[0].id != w[1].id {
                super::segments::add_segment(ctx, w[0], w[1], dst, src);
            }
        }
    }
}
