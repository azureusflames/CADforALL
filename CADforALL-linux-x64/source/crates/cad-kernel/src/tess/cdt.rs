//! Constrained Delaunay triangulation of planar polygons with holes (spade).

use cad_core::{cross2, DVec2};
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};

/// Triangulate the region bounded by `loops` (even-odd rule; orientation
/// does not matter). Returns CCW triangles indexing the concatenation of all
/// loop points. No vertices are added.
pub fn triangulate_polygon(loops: &[Vec<DVec2>]) -> Vec<[usize; 3]> {
    let mut cdt: ConstrainedDelaunayTriangulation<Point2<f64>> = ConstrainedDelaunayTriangulation::new();
    let mut handle_to_idx: Vec<usize> = Vec::new();
    let mut handles = Vec::new();
    let mut idx = 0usize;
    for l in loops {
        let mut lh = Vec::with_capacity(l.len());
        for p in l {
            match cdt.insert(Point2::new(p.x, p.y)) {
                Ok(h) => {
                    if h.index() >= handle_to_idx.len() {
                        handle_to_idx.resize(h.index() + 1, usize::MAX);
                    }
                    if handle_to_idx[h.index()] == usize::MAX {
                        handle_to_idx[h.index()] = idx;
                    }
                    lh.push(Some(h));
                }
                Err(_) => lh.push(None),
            }
            idx += 1;
        }
        handles.push(lh);
    }
    for lh in &handles {
        for i in 0..lh.len() {
            if let (Some(a), Some(b)) = (lh[i], lh[(i + 1) % lh.len()])
                && a != b
                && cdt.can_add_constraint(a, b)
            {
                cdt.add_constraint(a, b);
            }
        }
    }
    let inside = inside_flags(&cdt);
    let mut out = Vec::new();
    for f in cdt.inner_faces() {
        if !inside[f.fix().index()] {
            continue;
        }
        let vs = f.vertices();
        let ps = f.positions();
        let t = [handle_to_idx[vs[0].fix().index()], handle_to_idx[vs[1].fix().index()], handle_to_idx[vs[2].fix().index()]];
        let a = DVec2::new(ps[0].x, ps[0].y);
        let b = DVec2::new(ps[1].x, ps[1].y);
        let cc = DVec2::new(ps[2].x, ps[2].y);
        if cross2(b - a, cc - a) > 0.0 {
            out.push(t);
        } else {
            out.push([t[0], t[2], t[1]]);
        }
    }
    out
}

/// Inside/outside per face index by flood fill from the convex hull:
/// crossing a constraint edge toggles the parity (robust to slivers).
fn inside_flags(cdt: &ConstrainedDelaunayTriangulation<Point2<f64>>) -> Vec<bool> {
    use std::collections::VecDeque;
    let n = cdt.num_all_faces();
    let mut depth = vec![u32::MAX; n];
    let mut queue: VecDeque<(usize, u32)> = VecDeque::new();
    let mut fixed = vec![None; n];
    for f in cdt.inner_faces() {
        fixed[f.fix().index()] = Some(f.fix());
    }
    for f in cdt.inner_faces() {
        for e in f.adjacent_edges() {
            if e.rev().face().is_outer() {
                let d = if e.is_constraint_edge() { 1 } else { 0 };
                if d == 0 { queue.push_front((f.fix().index(), 0)) } else { queue.push_back((f.fix().index(), 1)) }
            }
        }
    }
    while let Some((fi, d)) = queue.pop_front() {
        if depth[fi] <= d {
            continue;
        }
        depth[fi] = d;
        let Some(fx) = fixed[fi] else { continue };
        let fh = cdt.face(fx);
        for e in fh.adjacent_edges() {
            if let Some(o) = e.rev().face().as_inner() {
                let oi = o.fix().index();
                let c = e.is_constraint_edge() as u32;
                if depth[oi] > d + c {
                    if c == 0 { queue.push_front((oi, d)) } else { queue.push_back((oi, d + 1)) }
                }
            }
        }
    }
    depth.iter().map(|d| *d != u32::MAX && d % 2 == 1).collect()
}

/// Even-odd point in polygon test over several loops.
pub fn inside_even_odd(loops: &[Vec<DVec2>], p: DVec2) -> bool {
    let mut inside = false;
    for l in loops {
        let n = l.len();
        for i in 0..n {
            let (a, b) = (l[i], l[(i + 1) % n]);
            if (a.y > p.y) != (b.y > p.y) {
                let x = a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y);
                if x > p.x {
                    inside = !inside;
                }
            }
        }
    }
    inside
}

/// Signed area of a closed polygon (positive = CCW).
pub fn polygon_area(l: &[DVec2]) -> f64 {
    let n = l.len();
    (0..n).map(|i| cross2(l[i], l[(i + 1) % n])).sum::<f64>() * 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_with_hole() {
        let outer = vec![DVec2::new(0.0, 0.0), DVec2::new(4.0, 0.0), DVec2::new(4.0, 4.0), DVec2::new(0.0, 4.0)];
        let hole = vec![DVec2::new(1.0, 1.0), DVec2::new(1.0, 3.0), DVec2::new(3.0, 3.0), DVec2::new(3.0, 1.0)];
        let loops = vec![outer, hole];
        let tris = triangulate_polygon(&loops);
        let pts: Vec<DVec2> = loops.iter().flatten().copied().collect();
        let area: f64 = tris.iter().map(|t| polygon_area(&[pts[t[0]], pts[t[1]], pts[t[2]]])).sum();
        assert!((area - 12.0).abs() < 1e-12);
        assert!(tris.iter().all(|t| polygon_area(&[pts[t[0]], pts[t[1]], pts[t[2]]]) > 0.0));
    }
}
