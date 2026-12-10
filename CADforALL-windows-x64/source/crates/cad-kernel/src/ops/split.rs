//! Split a body by a plane into the part in front of the plane (normal
//! side) and the part behind it.

use super::clip::clip_closed;
use crate::error::KResult;
use crate::solid::{FaceDef, Solid};
use cad_core::{FaceTag, Plane, Role};
use cad_geom::Surface;

/// Returns (front part, back part); a part is None if empty. The cut faces
/// are tagged `Role::Split` with index 0 (front part) / 1 (back part).
pub fn split(s: &Solid, feature: u64, plane: &Plane) -> KResult<(Option<Solid>, Option<Solid>)> {
    let part = |positive: bool| -> KResult<Option<Solid>> {
        let cap = s.faces.len() as u32;
        let Some(m) = clip_closed(&s.mesh, plane, positive, cap) else { return Ok(None) };
        let mut defs: Vec<FaceDef> = s.faces.iter().map(|f| FaceDef::new(f.tag, f.surface.clone())).collect();
        let idx = if positive { 0 } else { 1 };
        defs.push(FaceDef::new(FaceTag::new(feature, Role::Split, idx, 0), Surface::Plane(*plane)));
        match Solid::from_parts(defs, m) {
            Ok(x) if x.volume() > 0.0 => Ok(Some(x)),
            Ok(_) | Err(crate::KernelError::EmptyResult) => Ok(None),
            Err(e) => Err(e),
        }
    };
    Ok((part(true)?, part(false)?))
}
