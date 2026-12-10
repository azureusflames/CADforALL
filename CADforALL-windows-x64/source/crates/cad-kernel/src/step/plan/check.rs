//! Self-check of an export plan: every exact face's boundary curves lie on
//! its surface, curve ends meet the vertices, and loops are connected.

use super::fit::{sample, EdgeGeom};
use super::{Geo, Plan};
use cad_core::DVec3;

/// Faces failing the check, with the reason.
pub fn failing_faces(g: &Geo, p: &Plan) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (fi, f) in g.s.faces.iter().enumerate() {
        let Some(st) = &p.setups[fi] else { continue };
        if let Err(e) = check_face(g, p, fi, &st.surface, &f.loops) {
            out.push((fi, e));
        }
        let _ = f;
    }
    out
}

/// Start / end point of a fitted edge's geometry.
fn geom_ends(geom: &EdgeGeom, pts: &[DVec3]) -> (DVec3, DVec3) {
    match geom {
        EdgeGeom::Circle { center, x_dir, radius, normal } => {
            let start = *center + *x_dir * *radius;
            let last = pts[pts.len() - 1];
            // End: the last point projected onto the circle.
            let v = last - *center;
            let v = v - *normal * v.dot(*normal);
            (start, *center + v.normalize_or_zero() * *radius)
        }
        EdgeGeom::Ellipse { center, normal, major, a, b } => {
            let minor = normal.cross(*major);
            let on = |q: DVec3| {
                let v = q - *center;
                let t = (v.dot(minor) / b).atan2(v.dot(*major) / a);
                *center + *major * (a * t.cos()) + minor * (b * t.sin())
            };
            (on(pts[0]), on(pts[pts.len() - 1]))
        }
        EdgeGeom::Spline(c) => {
            let (lo, hi) = c.domain();
            (c.eval(lo), c.eval(hi))
        }
        EdgeGeom::Line | EdgeGeom::Polyline(_) | EdgeGeom::Segmented(_) => (pts[0], pts[pts.len() - 1]),
    }
}

fn check_face(g: &Geo, p: &Plan, fi: usize, surf: &cad_geom::Surface, loops: &[Vec<crate::solid::OrientedEdge>]) -> Result<(), String> {
    for l in loops {
        let mut prev_end: Option<DVec3> = None;
        let mut first_start: Option<DVec3> = None;
        for oe in l {
            let e = &g.s.edges[oe.edge];
            let fe = &p.edges[oe.edge];
            let allow = match fe.geom {
                EdgeGeom::Polyline(_) | EdgeGeom::Segmented(_) => 3.0 * g.sag[e.faces[0]].max(g.sag[e.faces[1]]) + 4.0 * p.tol,
                _ => p.tol,
            };
            let pts_owned;
            let pts: &[DVec3] = match &fe.geom {
                EdgeGeom::Polyline(q) | EdgeGeom::Segmented(q) => q,
                _ => {
                    pts_owned = fe.points.clone();
                    &pts_owned
                }
            };
            // Polylines consist of mesh points (on the surface by
            // construction, sagging in between): check a bounded subset.
            let samples = match fe.geom {
                // Grid lines of a bilinear surface carry the mesh points exactly.
                EdgeGeom::Polyline(_) if super::is_grid(surf) => Vec::new(),
                EdgeGeom::Polyline(_) | EdgeGeom::Segmented(_) => {
                    let step = (pts.len() / 12).max(1);
                    let mut v: Vec<DVec3> = pts.iter().step_by(step).copied().collect();
                    v.push(pts[pts.len() / 2].lerp(pts[(pts.len() / 2).saturating_sub(1)], 0.5));
                    v
                }
                _ => sample(&fe.geom, pts, 3),
            };
            for q in samples {
                let d = surf.distance(q).unwrap_or(f64::INFINITY);
                if d > allow {
                    return Err(format!("edge {} deviates {:.2e} mm from the surface (allowed {:.1e})", oe.edge, d, allow));
                }
            }
            let (a, b) = geom_ends(&fe.geom, pts);
            if (a - pts[0]).length() > p.tol || (b - pts[pts.len() - 1]).length() > p.tol {
                return Err(format!("edge {} curve does not end at its vertices", oe.edge));
            }
            let (s0, s1) = if oe.forward { (pts[0], pts[pts.len() - 1]) } else { (pts[pts.len() - 1], pts[0]) };
            if let Some(pe) = prev_end
                && (pe - s0).length() > p.tol
            {
                return Err(format!("loop not connected at edge {}", oe.edge));
            }
            first_start.get_or_insert(s0);
            prev_end = Some(s1);
        }
        if let (Some(a), Some(b)) = (first_start, prev_end)
            && (a - b).length() > p.tol
        {
            return Err("loop does not close".into());
        }
    }
    let _ = fi;
    Ok(())
}
