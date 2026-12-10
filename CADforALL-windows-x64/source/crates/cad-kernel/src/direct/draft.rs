//! Draft: tilt faces about their intersection with a neutral plane.

use super::change::{apply_changes, face_indices, FaceChange};
use super::rebuild::describe;
use super::replace::face_center;
use super::solve::Guess;
use crate::error::{KResult, KernelError};
use crate::ops::linsolve::min_norm_offset;
use crate::solid::Solid;
use cad_core::{Axis, DVec3, FaceTag, Plane};
use cad_geom::Surface;
use std::collections::BTreeMap;

/// Draft `faces` by `angle` (radians, |angle| < 89°) relative to the pull
/// direction `neutral.normal`. Each face keeps its intersection with the
/// neutral plane and tilts so that its outward normal turns towards the
/// pull direction by `angle` (the part narrows along the pull direction;
/// negative angles widen it). Planar faces rotate about the hinge line;
/// cylinders parallel to the pull direction become cones. Neighbours extend
/// or trim; tags are unchanged.
pub fn draft_faces(solid: &Solid, feature: u64, faces: &[FaceTag], neutral: &Plane, angle: f64) -> KResult<Solid> {
    let _ = feature;
    if !angle.is_finite() || angle.abs() >= 89f64.to_radians() {
        return Err(KernelError::InvalidInput("draft angle must be between -89 and 89 degrees".into()));
    }
    let idx = face_indices(solid, faces)?;
    if angle == 0.0 {
        return Ok(solid.clone());
    }
    let pull = neutral.normal.normalize();
    let mut changes = BTreeMap::new();
    for f in idx {
        let face = &solid.faces[f];
        let change = match &face.surface {
            Surface::Plane(pl) => {
                let c = face_center(solid, f);
                let out = face.outward_normal_at(c).unwrap_or(pl.normal);
                let axis_dir = out.cross(pull);
                if axis_dir.length() < 1e-6 {
                    return Err(KernelError::InvalidInput(format!(
                        "{} is parallel to the neutral plane",
                        describe(solid, f)
                    )));
                }
                // Out-of-perpendicular faces: tilt by `angle` from their current
                // angle (rotation about the hinge line).
                let o = pl.origin;
                let hinge = o + min_norm_offset(&[(out, 0.0), (pull, (neutral.origin - o).dot(pull))]);
                let rot = Axis::new(hinge, axis_dir.normalize()).rotation(angle);
                FaceChange { surface: Some(Surface::Plane(pl.transformed(&rot))), guess: Guess::Rigid(rot) }
            }
            Surface::Cylinder { axis, ref_dir, radius } => {
                if axis.dir.cross(pull).length() > 1e-6 {
                    return Err(KernelError::InvalidInput(format!(
                        "{} is not parallel to the pull direction",
                        describe(solid, f)
                    )));
                }
                // Apex-side: the radius shrinks along +pull for bosses and grows for holes.
                let up = if axis.dir.dot(pull) > 0.0 { 1.0 } else { -1.0 };
                let sign = if face.reversed { 1.0 } else { -1.0 };
                let t = (neutral.origin - axis.origin).dot(pull) / axis.dir.dot(pull);
                let origin = axis.origin + axis.dir * t;
                FaceChange {
                    surface: Some(Surface::Cone {
                        axis: Axis::new(origin, axis.dir),
                        ref_dir: *ref_dir,
                        radius: *radius,
                        half_angle: angle * sign * up,
                    }),
                    guess: Guess::Project,
                }
            }
            _ => {
                return Err(KernelError::NotImplemented(format!(
                    "draft of a {} face (planar and cylindrical faces are supported)",
                    face.surface.kind_name()
                )))
            }
        };
        changes.insert(f, change);
    }
    apply_changes(solid, &changes)
}

/// Draft angle of a planar face relative to a pull direction: the angle
/// between the face and the pull direction (0 = parallel to the pull).
pub fn draft_angle_of(solid: &Solid, face: FaceTag, pull: DVec3) -> Option<f64> {
    let f = solid.face_index(face)?;
    let c = face_center(solid, f);
    let n = solid.faces[f].outward_normal_at(c)?;
    Some(n.dot(pull.normalize()).clamp(-1.0, 1.0).asin())
}

