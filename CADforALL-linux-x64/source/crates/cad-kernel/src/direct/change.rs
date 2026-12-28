//! Generic "faces get new surfaces" edit used by offset, move, replace and
//! draft: vertices of changed faces start from a guess (offset / rigid
//! motion / projection) and are re-intersected with every adjacent face's
//! (new or unchanged) surface; neighbours therefore extend or trim.

use super::rebuild::{describe, size_of, Edit};
use super::solve::{solve_point, Guess, Target};
use super::topo::MeshTopo;
use crate::error::{KResult, KernelError};
use crate::solid::Solid;
use cad_core::{DVec3, FaceTag};
use cad_geom::Surface;
use std::collections::BTreeMap;

/// New geometry for one face.
#[derive(Clone, Debug)]
pub(crate) struct FaceChange {
    /// New exact surface (None: faceted face, moved by its guess only).
    pub surface: Option<Surface>,
    pub guess: Guess,
}

/// Resolve face tags to indices (error on unknown / duplicate-free list).
pub(crate) fn face_indices(s: &Solid, faces: &[FaceTag]) -> KResult<Vec<usize>> {
    if faces.is_empty() {
        return Err(KernelError::InvalidInput("no faces selected".into()));
    }
    let mut out = Vec::new();
    for t in faces {
        let i = s.face_index(*t).ok_or_else(|| KernelError::MissingReference(format!("face {t:?}")))?;
        if !out.contains(&i) {
            out.push(i);
        }
    }
    Ok(out)
}

/// Starting position of vertex `p` for one change.
fn guess_point(s: &Solid, f: usize, ch: &FaceChange, p: DVec3, mesh_n: DVec3) -> DVec3 {
    match ch.guess {
        Guess::Offset(d) => p + s.faces[f].outward_normal_at(p).unwrap_or(mesh_n) * d,
        Guess::Rigid(m) => m.transform_point3(p),
        Guess::Project => match &ch.surface {
            Some(surf) => surf.project(p).map(|(u, v)| surf.eval(u, v)).unwrap_or(p),
            None => p,
        },
    }
}

/// Constraint of face `f` for vertex `p` (original position).
fn target_for(s: &Solid, f: usize, ch: Option<&FaceChange>, p: DVec3, mesh_n: DVec3) -> Target {
    match ch {
        Some(FaceChange { surface: Some(surf), .. }) => Target::Surf(surf.clone()),
        Some(c) => {
            let q = guess_point(s, f, c, p, mesh_n);
            let n = match c.guess {
                Guess::Rigid(m) => m.transform_vector3(mesh_n).normalize_or_zero(),
                _ => mesh_n,
            };
            Target::Plane { p: q, n }
        }
        None => match &s.faces[f].surface {
            Surface::Faceted => Target::Plane { p, n: mesh_n },
            surf => Target::Surf(surf.clone()),
        },
    }
}

/// Apply the changes and rebuild. Face tags are kept.
pub(crate) fn apply_changes(s: &Solid, changes: &BTreeMap<usize, FaceChange>) -> KResult<Solid> {
    let topo = MeshTopo::new(&s.mesh);
    let mut edit = Edit::new(s, &topo);
    for (f, ch) in changes {
        if let Some(surf) = &ch.surface {
            edit.surfaces[*f] = surf.clone();
        }
        if let Guess::Rigid(m) = ch.guess {
            edit.face_motion[*f] = Some(m);
        }
    }
    let size = size_of(s);
    let tol = size * 1e-10;
    for v in 0..s.mesh.positions.len() {
        let around = &topo.vert_faces[v];
        let Some(&(f0, n0)) = around.iter().find(|(f, _)| changes.contains_key(f)) else { continue };
        let p = s.mesh.positions[v];
        let start = guess_point(s, f0, &changes[&f0], p, n0);
        let targets: Vec<Target> = around.iter().map(|(f, n)| target_for(s, *f, changes.get(f), p, *n)).collect();
        let (q, err) = solve_point(start, &targets, tol);
        if err > size * 1e-7 {
            let names: Vec<String> = around.iter().map(|(f, _)| describe(s, *f)).collect();
            return Err(KernelError::Failed(format!(
                "faces cannot be re-intersected at ({:.3}, {:.3}, {:.3}): {} (the edit would change the topology)",
                p.x,
                p.y,
                p.z,
                names.join(", ")
            )));
        }
        edit.positions[v] = q;
    }
    edit.mark_moved_planar();
    edit.finish()
}
