//! Shell: hollow a solid with a wall thickness, optionally opening faces.
//!
//! Every tessellation vertex is offset against the (exact) surfaces of its
//! adjacent faces: it moves by `thickness` along each kept face's normal
//! and stays on every removed face (minimum-norm solution of the linear
//! constraints). Offsetting is exact for planes and quadrics (their offsets
//! are again planes/quadrics) and falls back to the mesh normal for
//! faceted / NURBS faces. Removed faces are replaced by a rim connecting
//! the outer and inner boundary. No boolean is needed.

use super::linsolve::min_norm_offset;
use crate::error::{invalid, KResult};
use crate::solid::topology::half_edge_owners;
use crate::solid::{FaceDef, Solid};
use cad_core::{DVec3, FaceTag, Role};
use cad_geom::Surface;
use cad_mesh::Mesh;
use std::collections::{HashMap, HashSet};

fn offset_shell_vertices(s: &Solid, removed: &HashSet<usize>, sign: f64, thickness: f64) -> Vec<DVec3> {
    let m = &s.mesh;
    let nv = m.positions.len();
    let mut vf: Vec<HashMap<usize, DVec3>> = vec![HashMap::new(); nv];
    for (i, t) in m.triangles.iter().enumerate() {
        let [a, b, c] = m.triangle(i);
        let n = (b - a).cross(c - a);
        for v in t {
            *vf[*v as usize].entry(m.face_ids[i] as usize).or_insert(DVec3::ZERO) += n;
        }
    }
    (0..nv)
        .map(|v| {
            let p = m.positions[v];
            let mut faces: Vec<_> = vf[v].iter().collect();
            faces.sort_by_key(|(f, _)| **f);
            let cons: Vec<(DVec3, f64)> = faces
                .iter()
                .map(|(f, mn)| {
                    let n = s.faces[**f].outward_normal_at(p).unwrap_or_else(|| mn.normalize_or_zero());
                    (n, if removed.contains(f) { 0.0 } else { sign * thickness })
                })
                .collect();
            p + min_norm_offset(&cons)
        })
        .collect()
}

fn shell_face_defs(s: &Solid, feature: u64, sign: f64, thickness: f64) -> Vec<FaceDef> {
    let mut defs: Vec<FaceDef> = s.faces.iter().map(|f| FaceDef::new(f.tag, f.surface.clone())).collect();
    for f in &s.faces {
        let d = sign * thickness * if f.reversed { -1.0 } else { 1.0 };
        let surf = f.surface.offset(d).unwrap_or(Surface::Faceted);
        defs.push(FaceDef::new(FaceTag::new(feature, Role::ShellInner, f.tag.hash64(), 0), surf));
    }
    for f in &s.faces {
        defs.push(FaceDef::new(FaceTag::new(feature, Role::ShellInner, f.tag.hash64(), 1), f.surface.clone()));
    }
    defs
}

pub fn shell(s: &Solid, feature: u64, remove: &[FaceTag], thickness: f64, outward: bool) -> KResult<Solid> {
    if !thickness.is_finite() || thickness <= 0.0 {
        return invalid("shell thickness must be positive");
    }
    let mut removed: HashSet<usize> = HashSet::new();
    for t in remove {
        match s.face_index(*t) {
            Some(i) => {
                removed.insert(i);
            }
            None => return Err(crate::KernelError::MissingReference(format!("face {t:?}"))),
        }
    }
    if removed.len() == s.faces.len() {
        return invalid("cannot remove every face");
    }
    let sign = if outward { 1.0 } else { -1.0 };
    let offset = offset_shell_vertices(s, &removed, sign, thickness);
    let m = &s.mesh;
    let (a_pos, b_pos) = if outward { (&offset, &m.positions) } else { (&m.positions, &offset) };
    let mut positions: Vec<DVec3> = a_pos.clone();
    positions.extend(b_pos.iter().copied());
    let (off, nf) = (m.positions.len() as u32, s.faces.len());
    let defs = shell_face_defs(s, feature, sign, thickness);

    let orig_on_a = !outward;
    let owner = half_edge_owners(m);
    let mut tris = Vec::new();
    let mut fids = Vec::new();
    for (i, t) in m.triangles.iter().enumerate() {
        let f = m.face_ids[i] as usize;
        if removed.contains(&f) {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                if owner.get(&(b, a)).is_some_and(|g| !removed.contains(g)) {
                    tris.push([a, b, b + off]);
                    tris.push([a, b + off, a + off]);
                    fids.extend([(2 * nf + f) as u32, (2 * nf + f) as u32]);
                }
            }
            continue;
        }
        let (fa, fb) = if orig_on_a { (f, nf + f) } else { (nf + f, f) };
        tris.push(*t);
        fids.push(fa as u32);
        tris.push([t[0] + off, t[2] + off, t[1] + off]);
        fids.push(fb as u32);
    }
    let mesh = Mesh { positions, triangles: tris, face_ids: fids };
    if mesh.volume() <= 0.0 {
        return Err(crate::KernelError::Failed("shell produced an invalid body (thickness too large?)".into()));
    }
    Solid::from_parts(defs, mesh)
}
