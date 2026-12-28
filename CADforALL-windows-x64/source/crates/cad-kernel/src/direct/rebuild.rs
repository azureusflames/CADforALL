//! Assemble the edited solid: drop removed faces, re-triangulate planar
//! faces whose boundary moved (CDT of their boundary loops), keep the other
//! faces' triangles at the moved positions, weld, repair T-junctions and
//! rebuild the B-rep (face tags unchanged).

use super::topo::{boundary_loops, MeshTopo};
use super::tjunction::repair_t_junctions;
use crate::error::{KResult, KernelError};
use crate::ops::boolean::rebuild;
use crate::query::check::is_watertight;
use crate::solid::{weld::weld_mesh, FaceDef, Solid};
use crate::tess::cdt::{polygon_area, triangulate_polygon};
use cad_core::{DVec2, DVec3};
use cad_geom::Surface;
use cad_mesh::Mesh;
use std::collections::HashSet;

pub(crate) struct Edit<'a> {
    pub s: &'a Solid,
    pub topo: &'a MeshTopo,
    /// Final surface of every face (index = original face index).
    pub surfaces: Vec<Surface>,
    /// Rigid motion applied to each face (if any), so inversion checks compare
    /// against rotated reference normals.
    pub face_motion: Vec<Option<cad_core::DMat4>>,
    /// New vertex positions (index = original mesh vertex).
    pub positions: Vec<DVec3>,
    /// Faces whose triangles are dropped.
    pub removed: Vec<bool>,
    /// Faces to re-triangulate from their boundary loops (planar only).
    pub retri: Vec<bool>,
    /// Boundary loops consisting only of these vertices are dropped when
    /// re-triangulating (holes being filled).
    pub fill: HashSet<u32>,
}

/// Length scale for tolerances.
pub(crate) fn size_of(s: &Solid) -> f64 {
    s.bbox().diagonal().max(1e-9)
}

impl<'a> Edit<'a> {
    pub fn new(s: &'a Solid, topo: &'a MeshTopo) -> Edit<'a> {
        let n = s.faces.len();
        Edit {
            s,
            topo,
            surfaces: s.faces.iter().map(|f| f.surface.clone()).collect(),
            face_motion: vec![None; n],
            positions: s.mesh.positions.clone(),
            removed: vec![false; n],
            retri: vec![false; n],
            fill: HashSet::new(),
        }
    }

    /// Mark every planar face touching a moved vertex for re-triangulation.
    pub fn mark_moved_planar(&mut self) {
        let tol = size_of(self.s) * 1e-12;
        for (v, p) in self.positions.iter().enumerate() {
            if (*p - self.s.mesh.positions[v]).length() > tol {
                for (f, _) in &self.topo.vert_faces[v] {
                    if matches!(self.surfaces[*f], Surface::Plane(_)) {
                        self.retri[*f] = true;
                    }
                }
            }
        }
    }

    /// Build the edited solid.
    pub fn finish(self) -> KResult<Solid> {
        let s = self.s;
        let m = &s.mesh;
        let size = size_of(s);
        let mut tris: Vec<[u32; 3]> = Vec::new();
        let mut fids: Vec<u32> = Vec::new();
        for f in 0..s.faces.len() {
            if self.removed[f] {
                continue;
            }
            if self.retri[f] && let Surface::Plane(pl) = &self.surfaces[f] {
                for t in self.triangulate_planar(f, pl, size)? {
                    tris.push(t);
                    fids.push(f as u32);
                }
                continue;
            }
            for (i, t) in m.triangles.iter().enumerate() {
                if m.face_ids[i] as usize != f {
                    continue;
                }
                let [a, b, c] = t.map(|v| self.positions[v as usize]);
                let n_new = (b - a).cross(c - a);
                let [oa, ob, oc] = m.triangle(i);
                let n_old = (ob - oa).cross(oc - oa);
                let n_ref = match self.face_motion[f] {
                    Some(mot) => mot.transform_vector3(n_old),
                    None => n_old,
                };
                if n_new.length() > 1e-9 * size * size && n_new.dot(n_ref) < 0.0 {
                    return Err(KernelError::Failed(format!(
                        "face {} would turn inside out (distance too large for the neighbouring faces)",
                        describe(s, f)
                    )));
                }
                tris.push(*t);
                fids.push(f as u32);
            }
        }
        let weld = size * 1e-9;
        let (positions, triangles, kept) = weld_mesh(&self.positions, &tris, weld);
        let face_ids: Vec<u32> = kept.iter().map(|&i| fids[i]).collect();
        let mut mesh = Mesh { positions, triangles, face_ids };
        drop_slivers(&mut mesh, size * 1e-9);
        repair_t_junctions(&mut mesh, size * 1e-7, 0.1);
        if !is_watertight(&mesh) {
            return Err(KernelError::Failed(format!(
                "edited body is not closed ({} open edges)",
                crate::query::check::open_edge_count(&mesh)
            )));
        }
        if mesh.volume() <= 0.0 {
            return Err(KernelError::Failed("edited body has no volume".into()));
        }
        let defs: Vec<FaceDef> =
            s.faces.iter().zip(self.surfaces).map(|(f, surf)| FaceDef::new(f.tag, surf)).collect();
        rebuild(defs, mesh)
    }

    /// CDT of a planar face's (moved) boundary loops.
    fn triangulate_planar(&self, f: usize, pl: &cad_core::Plane, size: f64) -> KResult<Vec<[u32; 3]>> {
        let m = &self.s.mesh;
        let loops = boundary_loops(m, self.topo, &|t| m.face_ids[t] as usize == f);
        // Orientation: area-weighted normal of the face's triangles at the moved positions.
        let mut nsum = DVec3::ZERO;
        let mut nold = DVec3::ZERO;
        for (i, t) in m.triangles.iter().enumerate() {
            if m.face_ids[i] as usize == f {
                let [a, b, c] = t.map(|v| self.positions[v as usize]);
                nsum += (b - a).cross(c - a);
                let [oa, ob, oc] = m.triangle(i);
                nold += (ob - oa).cross(oc - oa);
            }
        }
        let nold_rot = match self.face_motion[f] {
            Some(mot) => mot.transform_vector3(nold),
            None => nold,
        };
        let refn = if nsum.length() > 1e-6 * nold_rot.length() { nsum } else { nold_rot };
        let flip = refn.dot(pl.normal) < 0.0;
        let eps = size * 1e-9;
        let mut ids: Vec<Vec<u32>> = Vec::new();
        for lp in loops {
            if lp.iter().all(|v| self.fill.contains(v)) {
                continue;
            }
            let cleaned = clean_loop(&lp, &self.positions, eps);
            if cleaned.len() >= 3 {
                ids.push(cleaned);
            }
        }
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let pts2: Vec<Vec<DVec2>> =
            ids.iter().map(|l| l.iter().map(|v| pl.to_local(self.positions[*v as usize])).collect()).collect();
        let flat: Vec<u32> = ids.iter().flatten().copied().collect();
        let all2: Vec<DVec2> = pts2.iter().flatten().copied().collect();
        let tris = triangulate_polygon(&pts2);
        // Area check: the CDT must cover exactly the region (detects crossing loops).
        let mut want = 0.0;
        for l in &pts2 {
            want += polygon_area(l).abs() * if is_outer(l, &pts2) { 1.0 } else { -1.0 };
        }
        let got: f64 = tris.iter().map(|t| polygon_area(&[all2[t[0]], all2[t[1]], all2[t[2]]]).abs()).sum();
        if want <= 0.0 || (got - want).abs() > 1e-6 * want.max(size * size * 1e-6) {
            return Err(KernelError::Failed(format!(
                "face {} cannot be rebuilt: its boundary would intersect itself",
                describe(self.s, f)
            )));
        }
        Ok(tris
            .into_iter()
            .map(|t| {
                let tt = [flat[t[0]], flat[t[1]], flat[t[2]]];
                if flip { [tt[0], tt[2], tt[1]] } else { tt }
            })
            .collect())
    }
}

/// Even-odd nesting: a loop is outer when contained in an even number of others.
fn is_outer(l: &[DVec2], all: &[Vec<DVec2>]) -> bool {
    let p = l[0];
    let depth = all
        .iter()
        .filter(|o| !std::ptr::eq(o.as_slice(), l) && crate::tess::cdt::inside_even_odd(std::slice::from_ref(*o), p))
        .count();
    depth % 2 == 0
}

/// Remove consecutive coincident points and zero-width spikes from a loop.
fn clean_loop(lp: &[u32], pos: &[DVec3], eps: f64) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::with_capacity(lp.len());
    for &v in lp {
        if out.last().is_some_and(|&u| (pos[u as usize] - pos[v as usize]).length() <= eps) {
            continue;
        }
        out.push(v);
    }
    while out.len() > 1 && (pos[out[0] as usize] - pos[*out.last().unwrap() as usize]).length() <= eps {
        out.pop();
    }
    // Spikes: a -> b -> a' (back on itself).
    let mut changed = true;
    while changed && out.len() >= 3 {
        changed = false;
        let n = out.len();
        for i in 0..n {
            let (a, b, c) = (pos[out[(i + n - 1) % n] as usize], pos[out[i] as usize], pos[out[(i + 1) % n] as usize]);
            let (u, w) = (b - a, c - b);
            if u.cross(w).length() <= eps * (u.length() + w.length()) && u.dot(w) < 0.0 {
                out.remove(i);
                changed = true;
                break;
            }
        }
        let n = out.len();
        if n >= 2 && (pos[out[0] as usize] - pos[out[n - 1] as usize]).length() <= eps {
            out.pop();
            changed = true;
        }
        let mut i = 1;
        while i < out.len() {
            if (pos[out[i] as usize] - pos[out[i - 1] as usize]).length() <= eps {
                out.remove(i);
                changed = true;
            } else {
                i += 1;
            }
        }
    }
    out
}

/// Remove zero-area triangles whose three vertices are collinear (the
/// T-junction pass reconnects their neighbours).
fn drop_slivers(m: &mut Mesh, eps: f64) {
    let mut keep_t = Vec::with_capacity(m.triangles.len());
    let mut keep_f = Vec::with_capacity(m.triangles.len());
    for (i, t) in m.triangles.iter().enumerate() {
        let [a, b, c] = m.triangle(i);
        let longest = (b - a).length().max((c - b).length()).max((a - c).length());
        if (b - a).cross(c - a).length() > eps * longest.max(eps) {
            keep_t.push(*t);
            keep_f.push(m.face_ids[i]);
        }
    }
    m.triangles = keep_t;
    m.face_ids = keep_f;
}

/// Short face description for error messages.
pub(crate) fn describe(s: &Solid, f: usize) -> String {
    let face = &s.faces[f];
    format!("{} ({:?} #{} of feature {})", face.surface.kind_name(), face.tag.role, face.tag.index, face.tag.feature)
}
