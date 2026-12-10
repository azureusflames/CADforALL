//! Move faces rigidly (translate / rotate), re-intersecting the neighbours.

use super::change::{apply_changes, face_indices, FaceChange};
use super::solve::Guess;
use crate::error::{KResult, KernelError};
use crate::solid::Solid;
use cad_core::{DMat4, FaceTag};
use cad_geom::Surface;
use std::collections::BTreeMap;

/// Move `faces` by the rigid transform `motion` (e.g. a boss or a hole:
/// select all of its faces). Unselected neighbours extend or trim; tags are
/// unchanged.
pub fn move_faces(solid: &Solid, feature: u64, faces: &[FaceTag], motion: DMat4) -> KResult<Solid> {
    let _ = feature;
    if !motion.is_finite() {
        return Err(KernelError::InvalidInput("motion must be finite".into()));
    }
    let idx = face_indices(solid, faces)?;
    let mut changes = BTreeMap::new();
    for f in idx {
        let surface = match &solid.faces[f].surface {
            Surface::Faceted => None,
            s => Some(s.transformed(&motion)),
        };
        changes.insert(f, FaceChange { surface, guess: Guess::Rigid(motion) });
    }
    apply_changes(solid, &changes)
}
