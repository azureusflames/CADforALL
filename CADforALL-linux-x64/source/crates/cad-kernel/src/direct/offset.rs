//! Offset faces along their outward normals.

use super::change::{apply_changes, face_indices, FaceChange};
use super::rebuild::describe;
use super::solve::Guess;
use crate::error::{KResult, KernelError};
use crate::solid::Solid;
use cad_core::FaceTag;
use cad_geom::Surface;
use std::collections::BTreeMap;

/// Offset `faces` by `distance` along their outward normals (positive adds
/// material: a planar face moves out, a boss grows, a hole shrinks).
/// Planes move along their normal; cylinders, cones, spheres and tori change
/// radius; faceted faces move along their vertex normals. Adjacent faces
/// extend or trim to stay connected. Face tags are unchanged; `feature` is
/// reserved for tags of faces a future topology-changing variant may create.
pub fn offset_faces(solid: &Solid, feature: u64, faces: &[FaceTag], distance: f64) -> KResult<Solid> {
    let _ = feature;
    if !distance.is_finite() {
        return Err(KernelError::InvalidInput("offset distance must be finite".into()));
    }
    let idx = face_indices(solid, faces)?;
    if distance == 0.0 {
        return Ok(solid.clone());
    }
    let mut changes = BTreeMap::new();
    for f in idx {
        let face = &solid.faces[f];
        let natural = if face.reversed { -distance } else { distance };
        let surface = match &face.surface {
            Surface::Faceted => None,
            s => match s.offset(natural) {
                Some(o) => Some(o),
                None if s.is_analytic() => {
                    return Err(KernelError::Failed(format!(
                        "offsetting {} by {distance} would collapse it",
                        describe(solid, f)
                    )))
                }
                None => None,
            },
        };
        changes.insert(f, FaceChange { surface, guess: Guess::Offset(distance) });
    }
    apply_changes(solid, &changes)
}
