//! Split a projected segment at occluder boundaries and classify each piece.

use super::grid::Grid;
use super::occluders::{Cap, Tri2};
use cad_core::DVec2;

/// Projected segment with depths at its ends.
#[derive(Clone, Copy, Debug)]
pub struct Seg {
    pub a: DVec2,
    pub b: DVec2,
    pub da: f64,
    pub db: f64,
}

impl Seg {
    fn at(&self, t: f64) -> (DVec2, f64) {
        (self.a + (self.b - self.a) * t, self.da + (self.db - self.da) * t)
    }
}

pub struct Context<'a> {
    pub tris: &'a [Tri2],
    pub caps: &'a [Cap],
    pub grid: &'a Grid,
    /// Tolerance for 2D containment.
    pub eps: f64,
    /// Tolerance for depth comparisons.
    pub eps_depth: f64,
}

/// Parameter where segment a→b properly crosses segment c→d.
fn crossing(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> Option<f64> {
    let r = b - a;
    let s = d - c;
    let den = r.perp_dot(s);
    if den.abs() < 1e-300 {
        return None;
    }
    let t = (c - a).perp_dot(s) / den;
    let u = (c - a).perp_dot(r) / den;
    ((0.0..=1.0).contains(&u) && t > 0.0 && t < 1.0).then_some(t)
}

fn add_tri_splits(seg: &Seg, t: &Tri2, eps: f64, ts: &mut Vec<f64>) {
    for i in 0..3 {
        if let Some(x) = crossing(seg.a, seg.b, t.p[i], t.p[(i + 1) % 3]) {
            ts.push(x);
        }
    }
    let d = seg.b - seg.a;
    let len2 = d.length_squared();
    for p in t.p {
        let s = (p - seg.a).dot(d) / len2;
        if s > 0.0 && s < 1.0 && (seg.a + d * s - p).length() <= eps {
            ts.push(s);
        }
    }
    // Depth crossing (segment pierces the triangle's plane).
    let f0 = t.depth_at(seg.a) - seg.da;
    let f1 = t.depth_at(seg.b) - seg.db;
    if f0 * f1 < 0.0 {
        ts.push(f0 / (f0 - f1));
    }
}

fn occluded(ctx: &Context, p: DVec2, depth: f64) -> bool {
    let tri_hit = ctx.grid.at(p).iter().any(|&i| {
        let t = &ctx.tris[i as usize];
        t.max_depth > depth + ctx.eps_depth && t.contains(p, ctx.eps) && t.depth_at(p) > depth + ctx.eps_depth
    });
    tri_hit || ctx.caps.iter().any(|c| c.depth > depth + ctx.eps_depth && c.covers(p, ctx.eps))
}

/// Returns `(t0, t1, hidden)` intervals covering [0, 1], merged by class.
/// `stamp`/`stamp_id` deduplicate triangles visited through several cells.
pub fn classify(ctx: &Context, seg: &Seg, stamp: &mut [u32], stamp_id: u32) -> Vec<(f64, f64, bool)> {
    let mut ts = vec![0.0, 1.0];
    let min_depth = seg.da.min(seg.db);
    ctx.grid.for_segment(seg.a, seg.b, |cell| {
        for &i in cell {
            if stamp[i as usize] == stamp_id {
                continue;
            }
            stamp[i as usize] = stamp_id;
            let t = &ctx.tris[i as usize];
            if t.max_depth > min_depth + ctx.eps_depth {
                add_tri_splits(seg, t, ctx.eps, &mut ts);
            }
        }
    });
    let (lo, hi) = (seg.a.min(seg.b), seg.a.max(seg.b));
    for c in ctx.caps.iter().filter(|c| c.depth > min_depth + ctx.eps_depth) {
        if hi.cmplt(c.lo).any() || lo.cmpgt(c.hi).any() {
            continue;
        }
        for l in &c.loops {
            for k in 0..l.len() {
                if let Some(x) = crossing(seg.a, seg.b, l[k], l[(k + 1) % l.len()]) {
                    ts.push(x);
                }
            }
        }
    }
    ts.sort_by(f64::total_cmp);
    ts.dedup_by(|a, b| (*a - *b).abs() < 1e-12);
    let mut out: Vec<(f64, f64, bool)> = Vec::new();
    for w in ts.windows(2) {
        if w[1] - w[0] < 1e-12 {
            continue;
        }
        let (p, d) = seg.at(0.5 * (w[0] + w[1]));
        let hidden = occluded(ctx, p, d);
        match out.last_mut() {
            Some(last) if last.2 == hidden => last.1 = w[1],
            _ => out.push((w[0], w[1], hidden)),
        }
    }
    out
}
