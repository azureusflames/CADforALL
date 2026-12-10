//! Constrained Delaunay triangulation of a polygon domain (spade).

use super::domain::UvPt;
use cad_core::DVec2;
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};

/// A triangle corner: parameter point and (for boundary points) pool index.
#[derive(Clone, Copy, Debug)]
pub struct Corner {
    pub uv: DVec2,
    pub idx: Option<u32>,
}

pub fn point_in_loops(p: DVec2, loops: &[Vec<UvPt>]) -> bool {
    let mut inside = false;
    for l in loops {
        let n = l.len();
        for i in 0..n {
            let (a, b) = (l[i].uv, l[(i + 1) % n].uv);
            if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
                inside = !inside;
            }
        }
    }
    inside
}

/// Triangulate the region inside `loops` (even-odd) with extra `interior`
/// points. `scale` maps parameters to roughly isotropic lengths.
pub fn triangulate(loops: &[Vec<UvPt>], interior: &[DVec2], scale: DVec2) -> Vec<[Corner; 3]> {
    let mut cdt: ConstrainedDelaunayTriangulation<Point2<f64>> = ConstrainedDelaunayTriangulation::new();
    let mut corners: Vec<Option<Corner>> = Vec::new();
    let mut put = |cdt: &mut ConstrainedDelaunayTriangulation<Point2<f64>>, c: Corner| {
        let q = c.uv * scale;
        if !q.is_finite() {
            return None;
        }
        let h = cdt.insert(Point2::new(q.x, q.y)).ok()?;
        let i = h.index();
        if corners.len() <= i {
            corners.resize(i + 1, None);
        }
        if corners[i].is_none() {
            corners[i] = Some(c);
        }
        Some(h)
    };
    let mut handles = Vec::new();
    for l in loops {
        let hs: Vec<_> = l.iter().filter_map(|p| put(&mut cdt, Corner { uv: p.uv, idx: Some(p.idx) })).collect();
        handles.push(hs);
    }
    for hs in &handles {
        for i in 0..hs.len() {
            let (a, b) = (hs[i], hs[(i + 1) % hs.len()]);
            if a != b {
                cdt.try_add_constraint(a, b);
            }
        }
    }
    for p in interior {
        put(&mut cdt, Corner { uv: *p, idx: None });
    }
    let mut out = Vec::new();
    for f in cdt.inner_faces() {
        let vs = f.vertices();
        let c: Option<Vec<Corner>> = vs.iter().map(|v| corners.get(v.fix().index()).copied().flatten()).collect();
        let Some(c) = c else { continue };
        // Slivers between (numerically jittered) collinear boundary samples
        // on the convex hull, e.g. along a sampled seam: their centroid
        // tests inside, but they would overlap the real triangles.
        let (a, b) = ((c[1].uv - c[0].uv) * scale, (c[2].uv - c[0].uv) * scale);
        let longest = a.length_squared().max(b.length_squared()).max((b - a).length_squared());
        if a.perp_dot(b).abs() <= 1e-9 * longest {
            continue;
        }
        let centroid = (c[0].uv + c[1].uv + c[2].uv) / 3.0;
        if point_in_loops(centroid, loops) {
            out.push([c[0], c[1], c[2]]);
        }
    }
    out
}
