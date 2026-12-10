//! Export plan for the exact STEP writer (ADR-025).
//!
//! For every face: is it written on its exact surface (with which frame) or
//! as facets? For every vertex: its position (projected onto all adjacent
//! exact surfaces). For every edge: its curve (line / circle / ellipse /
//! cubic B-spline fitted to the refined points; degree-1 polyline on
//! bilinear grids; segment lines next to facet faces). Faces whose boundary
//! fails the self-check fall back to facets and the plan is rebuilt.

pub mod check;
pub mod fit;
pub mod hermite;
pub mod refine;
pub mod seam;
pub mod setup;

use crate::solid::Solid;
use cad_core::DVec3;
use cad_geom::Surface;
use fit::{fit_edge, EdgeGeom, FittedEdge};
use setup::{setup_face, Setup};
use std::collections::HashMap;

/// Geometry context shared by the planning steps.
pub struct Geo<'a> {
    pub s: &'a Solid,
    pub size: f64,
    face_tris: Vec<Vec<usize>>,
    /// Largest distance of a sampled triangle centroid from the face surface.
    pub sag: Vec<f64>,
}

impl<'a> Geo<'a> {
    pub fn new(s: &'a Solid) -> Self {
        let size = s.bbox().diagonal().max(1e-9);
        let mut face_tris = vec![Vec::new(); s.faces.len()];
        for (i, &f) in s.mesh.face_ids.iter().enumerate() {
            face_tris[f as usize].push(i);
        }
        let sag = face_tris
            .iter()
            .enumerate()
            .map(|(fi, tris)| {
                let surf = &s.faces[fi].surface;
                // Spline projections are costly: fewer samples there.
                let n = if matches!(surf, Surface::Nurbs(_)) { 6 } else { 24 };
                let step = (tris.len() / n).max(1);
                tris.iter()
                    .step_by(step)
                    .map(|&t| {
                        let [a, b, c] = s.mesh.triangle(t);
                        surf.distance((a + b + c) / 3.0).unwrap_or(0.0)
                    })
                    .fold(0.0, f64::max)
            })
            .collect();
        Geo { s, size, face_tris, sag }
    }

    pub fn face_centroid(&self, fi: usize) -> DVec3 {
        let mut c = DVec3::ZERO;
        let mut w = 0.0;
        for &t in &self.face_tris[fi] {
            let [a, b, cc] = self.s.mesh.triangle(t);
            let ar = (b - a).cross(cc - a).length();
            c += (a + b + cc) * (ar / 3.0);
            w += ar;
        }
        if w > 0.0 { c / w } else { c }
    }

    /// Is `p` (a point on the face's surface) covered by the face's triangles?
    pub fn point_in_face(&self, fi: usize, p: DVec3) -> bool {
        let tol = 4.0 * self.sag[fi] + self.size * 1e-7;
        self.face_tris[fi].iter().any(|&t| {
            let [a, b, c] = self.s.mesh.triangle(t);
            point_triangle_distance(p, a, b, c) <= tol
        })
    }

    /// Outward normals sampled over the face: (point, area-weighted normal).
    pub fn face_normals(&self, fi: usize, max: usize) -> Vec<(DVec3, DVec3)> {
        let tris = &self.face_tris[fi];
        let step = (tris.len() / max.max(1)).max(1);
        tris.iter()
            .step_by(step)
            .map(|&t| {
                let [a, b, c] = self.s.mesh.triangle(t);
                ((a + b + c) / 3.0, (b - a).cross(c - a))
            })
            .collect()
    }

    pub fn face_triangles(&self, fi: usize) -> &[usize] {
        &self.face_tris[fi]
    }
}

fn point_triangle_distance(p: DVec3, a: DVec3, b: DVec3, c: DVec3) -> f64 {
    let n = (b - a).cross(c - a);
    let nn = n.length_squared();
    if nn > 1e-300 {
        let d = (p - a).dot(n) / nn;
        let q = p - n * d;
        let inside = [(a, b), (b, c), (c, a)].iter().all(|(x, y)| (*y - *x).cross(q - *x).dot(n) >= 0.0);
        if inside {
            return (p - q).length();
        }
    }
    [(a, b), (b, c), (c, a)]
        .iter()
        .map(|(x, y)| {
            let d = *y - *x;
            let t = ((p - *x).dot(d) / d.length_squared().max(1e-300)).clamp(0.0, 1.0);
            (p - (*x + d * t)).length()
        })
        .fold(f64::INFINITY, f64::min)
}

/// The complete export plan of one solid.
pub struct Plan {
    /// Exact setup per face (None = written as facets).
    pub setups: Vec<Option<Setup>>,
    /// Written position of every solid vertex.
    pub vertex_pos: Vec<DVec3>,
    pub edges: Vec<FittedEdge>,
    /// Band faces bounded by two full circles, written with a seam edge.
    pub seams: HashMap<usize, seam::Seam>,
    /// Faces written as facets, with the reason.
    pub log: Vec<String>,
    /// Edges that could not be fitted exactly (written as polylines).
    pub polyline_edges: usize,
    pub tol: f64,
}

impl Plan {
    pub fn exact_faces(&self) -> usize {
        self.setups.iter().filter(|s| s.is_some()).count()
    }
}

/// Exact-writer tolerance (mm) for a solid of diagonal `size`.
pub fn exact_tol(size: f64) -> f64 {
    (size * 2e-6).max(2e-5)
}

/// Bilinear (degree-1) grids carry the mesh points exactly on their grid
/// lines; edges on them stay polylines.
pub fn is_grid(s: &Surface) -> bool {
    matches!(s, Surface::Nurbs(n) if n.degree_u == 1 || n.degree_v == 1)
}

/// Sliver faces without an exact surface (left by mesh booleans along
/// tangent junctions, e.g. between a fillet cylinder and its corner
/// sphere) whose points all lie on an adjacent exact face are merged into
/// that face. Returns the modified copy (None if nothing changed).
pub fn absorb_slivers(s: &Solid) -> Option<Solid> {
    if !s.faces.iter().any(|f| matches!(f.surface, Surface::Faceted)) {
        return None;
    }
    let g = Geo::new(s);
    let tol = exact_tol(g.size);
    let mut target: Vec<usize> = (0..s.faces.len()).collect();
    let mut changed = false;
    for (fi, f) in s.faces.iter().enumerate() {
        if !matches!(f.surface, Surface::Faceted) {
            continue;
        }
        let pts: Vec<DVec3> = g.face_triangles(fi).iter().flat_map(|&t| s.mesh.triangle(t)).collect();
        let mut nbrs: Vec<usize> = s.edges.iter().filter(|e| e.faces.contains(&fi)).map(|e| if e.faces[0] == fi { e.faces[1] } else { e.faces[0] }).collect();
        nbrs.sort_unstable();
        nbrs.dedup();
        let best = nbrs
            .into_iter()
            .filter(|&n| n != fi && !matches!(s.faces[n].surface, Surface::Faceted))
            .map(|n| (n, pts.iter().map(|p| s.faces[n].surface.distance(*p).unwrap_or(f64::INFINITY)).fold(0.0, f64::max)))
            .filter(|(n, d)| *d <= (3.0 * g.sag[*n]).max(tol))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((n, _)) = best {
            target[fi] = n;
            changed = true;
        }
    }
    if !changed {
        return None;
    }
    // Follow chains (a sliver absorbed into a face absorbed elsewhere).
    for i in 0..target.len() {
        let mut t = target[i];
        while target[t] != t {
            t = target[t];
        }
        target[i] = t;
    }
    let keep: Vec<usize> = (0..s.faces.len()).filter(|&i| target[i] == i).collect();
    let new_index: HashMap<usize, u32> = keep.iter().enumerate().map(|(k, &i)| (i, k as u32)).collect();
    let defs: Vec<crate::solid::FaceDef> = keep.iter().map(|&i| crate::solid::FaceDef::new(s.faces[i].tag, s.faces[i].surface.clone())).collect();
    let mut mesh = s.mesh.clone();
    for f in &mut mesh.face_ids {
        *f = new_index[&target[*f as usize]];
    }
    let mut out = Solid::from_parts(defs, mesh).ok()?;
    out.exact = s.exact;
    Some(out)
}

/// Build the plan (iterating until every exact face passes the self-check).
pub fn plan(s: &Solid) -> Plan {
    let g = Geo::new(s);
    let tol = exact_tol(g.size);
    let mut log = Vec::new();
    let mut setups: Vec<Option<Setup>> = (0..s.faces.len())
        .map(|fi| match setup_face(&g, fi) {
            Ok(x) => Some(x),
            Err(e) => {
                log.push(format!("face {} ({}): {e}", fi, s.faces[fi].surface.kind_name()));
                None
            }
        })
        .collect();
    loop {
        let vertex_pos = vertex_positions(&g, &setups, tol);
        let (edges, polyline_edges) = fit_edges(&g, &setups, &vertex_pos, tol);
        let mut p = Plan { setups, vertex_pos, edges, seams: HashMap::new(), log, polyline_edges, tol };
        p.seams = seam::choose_seams(&g, &mut p);
        let bad = check::failing_faces(&g, &p);
        if bad.is_empty() {
            return p;
        }
        for (fi, why) in bad {
            p.log.push(format!("face {} ({}): {why}", fi, s.faces[fi].surface.kind_name()));
            p.setups[fi] = None;
        }
        setups = p.setups;
        log = p.log;
    }
}

/// Faces adjacent to each vertex.
fn vertex_faces(s: &Solid) -> Vec<Vec<usize>> {
    let mut vf = vec![Vec::new(); s.vertices.len()];
    for e in &s.edges {
        for v in e.vertices.iter().flatten() {
            for f in e.faces {
                if !vf[*v].contains(&f) {
                    vf[*v].push(f);
                }
            }
        }
    }
    vf
}

fn vertex_positions(g: &Geo, setups: &[Option<Setup>], tol: f64) -> Vec<DVec3> {
    let vf = vertex_faces(g.s);
    g.s.vertices
        .iter()
        .enumerate()
        .map(|(v, &p)| {
            let surfs: Option<Vec<&Surface>> = vf[v].iter().map(|&f| setups[f].as_ref().map(|x| &x.surface)).collect();
            match surfs {
                Some(ss) if !ss.is_empty() && !ss.iter().any(|x| is_grid(x)) => {
                    let (q, err) = refine::onto_all(&ss, p);
                    if err <= tol * 0.25 && (q - p).length() < g.size * 1e-2 { q } else { p }
                }
                _ => p,
            }
        })
        .collect()
}

fn fit_edges(g: &Geo, setups: &[Option<Setup>], vpos: &[DVec3], tol: f64) -> (Vec<FittedEdge>, usize) {
    let mut poly = 0;
    let edges = g
        .s
        .edges
        .iter()
        .map(|e| {
            let mut pts = e.points.clone();
            if let [Some(a), Some(b)] = e.vertices {
                pts[0] = vpos[a];
                let n = pts.len() - 1;
                pts[n] = vpos[b];
            }
            let (sa, sb) = (&setups[e.faces[0]], &setups[e.faces[1]]);
            let (Some(sa), Some(sb)) = (sa, sb) else {
                return FittedEdge { geom: EdgeGeom::Segmented(e.points.clone()), points: e.points.clone() };
            };
            if is_grid(&sa.surface) || is_grid(&sb.surface) {
                return FittedEdge { geom: EdgeGeom::Polyline(pts.clone()), points: pts };
            }
            if e.is_closed() {
                let (p0, err) = refine::onto_all(&[&sa.surface, &sb.surface], pts[0]);
                if err <= tol * 0.25 {
                    let n = pts.len() - 1;
                    pts[0] = p0;
                    pts[n] = p0;
                }
            }
            match fit_edge(&sa.surface, &sb.surface, &pts, e.is_closed(), tol) {
                Some(f) => f,
                None => {
                    poly += 1;
                    FittedEdge { geom: EdgeGeom::Polyline(pts.clone()), points: pts }
                }
            }
        })
        .collect();
    (edges, poly)
}
