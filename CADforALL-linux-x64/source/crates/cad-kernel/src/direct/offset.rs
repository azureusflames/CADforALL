//! Offset faces along their outward normals.

use super::change::{apply_changes, FaceChange};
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
    if !distance.is_finite() {
        return Err(KernelError::InvalidInput("offset distance must be finite".into()));
    }
    if faces.is_empty() {
        return Err(KernelError::InvalidInput("no faces selected".into()));
    }
    let pairs: Vec<(FaceTag, f64)> = faces.iter().map(|&t| (t, distance)).collect();
    offset_faces_multi(solid, feature, &pairs)
}

/// Offset multiple faces simultaneously, each by its own outward `distance`
/// (positive adds material; negative removes material).
pub fn offset_faces_multi(solid: &Solid, feature: u64, offsets: &[(FaceTag, f64)]) -> KResult<Solid> {
    let _ = feature;
    if offsets.is_empty() {
        return Err(KernelError::InvalidInput("no faces selected".into()));
    }
    let mut changes = BTreeMap::new();
    for &(tag, distance) in offsets {
        if !distance.is_finite() {
            return Err(KernelError::InvalidInput("offset distance must be finite".into()));
        }
        let f = solid.face_index(tag).ok_or_else(|| KernelError::MissingReference(format!("face {tag:?}")))?;
        if distance == 0.0 || changes.contains_key(&f) {
            continue;
        }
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
    if changes.is_empty() {
        return Ok(solid.clone());
    }
    apply_changes(solid, &changes)
}
