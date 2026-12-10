//! Tessellation of one face.

use super::cdt::triangulate;
use super::domain::{build_domain, map_loop};
use super::grid::{interior_points, steps};
use super::{Pool, Tol};
use crate::step::import::geom::Surface;
use cad_core::DVec2;
use std::collections::HashMap;

/// Triangles (pool indices, outward per `sense`) for a face with boundary
/// loops given as pool indices.
pub fn tessellate_face(s: &Surface, sense: bool, loops: &[Vec<u32>], pool: &mut Pool, tol: Tol) -> Option<Vec<[u32; 3]>> {
    let scale = loops.iter().flatten().map(|&i| pool.pos[i as usize].length()).fold(1.0, f64::max);
    let mapped: Vec<_> = loops.iter().map(|l| map_loop(s, l, pool, scale)).filter(|l| l.len() >= 2).collect();
    if mapped.is_empty() && !loops.is_empty() {
        return None;
    }
    // Rough steps for closing lines (before the domain box is known).
    let coarse = DVec2::splat(tol.angle.max(0.05));
    let domain = build_domain(s, sense, mapped, pool, coarse)?;
    let (mut lo, mut hi) = (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY));
    for p in domain.iter().flatten() {
        lo = lo.min(p.uv);
        hi = hi.max(p.uv);
    }
    if !(lo.is_finite() && hi.is_finite()) {
        return None;
    }
    let st = steps(s, lo, hi, tol);
    let interior = if s.is_plane() { Vec::new() } else { interior_points(&domain, &st) };
    let tris = triangulate(&domain, &interior, st.scale);
    let mut cache: HashMap<(u64, u64), u32> = HashMap::new();
    let mut out = Vec::with_capacity(tris.len());
    for t in tris {
        let idx = t.map(|c| {
            c.idx.unwrap_or_else(|| {
                *cache.entry((c.uv.x.to_bits(), c.uv.y.to_bits())).or_insert_with(|| pool.add(s.eval(c.uv.x, c.uv.y)))
            })
        });
        if idx[0] == idx[1] || idx[1] == idx[2] || idx[0] == idx[2] {
            continue;
        }
        // CDT triangles are CCW in (u, v) → normal along Su × Sv.
        out.push(if sense { idx } else { [idx[0], idx[2], idx[1]] });
    }
    Some(out)
}
