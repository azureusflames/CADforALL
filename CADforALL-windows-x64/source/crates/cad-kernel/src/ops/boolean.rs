//! Booleans: mesh boolean on the tessellations, then B-rep rebuild.
//!
//! Face ids of `b` are offset past `a`'s faces so the result's triangles map
//! back to a combined face table; every result face keeps its source's exact
//! surface and tag. Adjacent result faces lying on the same analytic surface
//! (e.g. coplanar tops of two unioned boxes) are merged into one face.

use super::merge::merge_coincident;
use crate::error::{KResult, KernelError};
use crate::solid::{FaceDef, Solid};
use cad_mesh::{BoolOp, Mesh};

pub fn boolean(a: &Solid, b: &Solid, op: BoolOp) -> KResult<Solid> {
    match (a.is_empty(), b.is_empty(), op) {
        (true, true, _) => return Err(KernelError::EmptyResult),
        (false, true, BoolOp::Union | BoolOp::Difference) => return Ok(a.clone()),
        (true, false, BoolOp::Union) => return Ok(b.clone()),
        (true, _, _) | (_, true, BoolOp::Intersection) => return Err(KernelError::EmptyResult),
        _ => {}
    }
    if !a.bbox().intersects(&b.bbox()) {
        match op {
            BoolOp::Difference => return Ok(a.clone()),
            BoolOp::Intersection => return Err(KernelError::EmptyResult),
            BoolOp::Union => {}
        }
    }
    let na = a.faces.len() as u32;
    let mut mb = b.mesh.clone();
    for f in &mut mb.face_ids {
        *f += na;
    }
    let result = cad_mesh::boolean(&a.mesh, &mb, op)?;
    if result.triangles.is_empty() {
        return Err(KernelError::EmptyResult);
    }
    let defs: Vec<FaceDef> =
        a.faces.iter().chain(b.faces.iter()).map(|f| FaceDef::new(f.tag, f.surface.clone())).collect();
    rebuild(defs, result)
}

/// Rebuild a solid from a face table and a boolean result mesh.
pub(crate) fn rebuild(defs: Vec<FaceDef>, mut mesh: Mesh) -> KResult<Solid> {
    merge_coincident(&defs, &mut mesh);
    let mut s = Solid::from_parts(defs, mesh)?;
    s.exact = false;
    Ok(s)
}
