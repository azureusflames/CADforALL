//! Replace face: put faces onto another face's surface (flush / coplanar).

use super::change::{apply_changes, face_indices, FaceChange};
use super::rebuild::describe;
use super::solve::Guess;
use crate::error::{KResult, KernelError};
use crate::solid::Solid;
use cad_core::{FaceTag, Plane};
use cad_geom::Surface;
use std::collections::BTreeMap;

/// Move `faces` onto the surface of `target` (a face of the same solid),
/// optionally offset by `offset` along the target's outward normal. A
/// planar target keeps each face's outward side. Use [`replace_with_surface`]
/// for targets on other bodies.
pub fn replace_face(solid: &Solid, feature: u64, faces: &[FaceTag], target: FaceTag, offset: f64) -> KResult<Solid> {
    let t = solid.face(target).ok_or_else(|| KernelError::MissingReference(format!("face {target:?}")))?;
    let surf = if t.reversed { t.surface.offset(-offset) } else { t.surface.offset(offset) };
    let surf = surf.ok_or_else(|| KernelError::InvalidInput("target face has no exact surface".into()))?;
    replace_with_surface(solid, feature, faces, &surf)
}

/// Move `faces` onto `surface`.
pub fn replace_with_surface(solid: &Solid, feature: u64, faces: &[FaceTag], surface: &Surface) -> KResult<Solid> {
    let _ = feature;
    if matches!(surface, Surface::Faceted) {
        return Err(KernelError::InvalidInput("replacement surface must be exact".into()));
    }
    let idx = face_indices(solid, faces)?;
    let mut changes = BTreeMap::new();
    for f in idx {
        let face = &solid.faces[f];
        let new = match surface {
            Surface::Plane(pl) => {
                // Keep the face's outward direction (natural normal sign).
                let c = face_center(solid, f);
                let out = face.outward_normal_at(c).ok_or_else(|| {
                    KernelError::InvalidInput(format!("{} has no exact surface", describe(solid, f)))
                })?;
                let n = if pl.normal.dot(out) < 0.0 { -pl.normal } else { pl.normal };
                let mut p = Plane::from_normal(pl.origin, n);
                if face.reversed {
                    p = p.flipped();
                }
                Surface::Plane(p)
            }
            s => s.clone(),
        };
        changes.insert(f, FaceChange { surface: Some(new), guess: Guess::Project });
    }
    apply_changes(solid, &changes)
}

/// Area-weighted centroid of a face's triangles.
pub(crate) fn face_center(s: &Solid, f: usize) -> cad_core::DVec3 {
    let mut c = cad_core::DVec3::ZERO;
    let mut w = 0.0;
    for (i, &fid) in s.mesh.face_ids.iter().enumerate() {
        if fid as usize == f {
            let [a, b, cc] = s.mesh.triangle(i);
            let ar = (b - a).cross(cc - a).length();
            c += (a + b + cc) / 3.0 * ar;
            w += ar;
        }
    }
    if w > 0.0 { c / w } else { c }
}
