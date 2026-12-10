//! Robust mesh boolean operations.
//!
//! Pipeline (one file per stage):
//! 1. [`prepare`] — clean inputs, pick the tolerance, snap B's vertices onto
//!    A's, build the shared [`ctx::Ctx`].
//! 2. [`pair`] / [`coplanar`] — intersect every overlapping triangle pair
//!    (BVH-accelerated). Intersection points are keyed by the topological
//!    entities that create them ([`ctx::PKey`]) and every geometric decision
//!    is a pure function of those entities ([`decide`]), so neighbouring
//!    triangles split shared edges identically.
//! 3. [`segments`] — register points on edges, store constraint segments.
//! 4. [`retri`] — constrained Delaunay retriangulation of every split triangle.
//! 5. [`patches`] / [`classify`] — flood-fill fragments into patches bounded
//!    by intersection curves; classify each patch as outside / inside /
//!    coplanar-same / coplanar-opposite (winding number + normal rule).
//! 6. [`assemble`] — keep / flip patches per operation, weld, clean up.

mod assemble;
mod classify;
mod coplanar;
mod ctx;
mod decide;
mod pair;
mod patches;
mod prepare;
mod retri;
mod segments;

#[cfg(test)]
mod tests;

use crate::{Mesh, MeshError};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BoolOp {
    Union,
    /// a minus b
    Difference,
    Intersection,
}

/// Tuning for [`boolean_with`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoolOptions {
    /// Absolute coincidence tolerance. `None` = 1e-9 × size of the inputs.
    pub tolerance: Option<f64>,
    /// Fail with [`MeshError::NotClosed`] when an input is not watertight
    /// (after welding). When false, open inputs are processed best-effort.
    pub require_closed: bool,
}

impl Default for BoolOptions {
    fn default() -> Self {
        BoolOptions { tolerance: None, require_closed: true }
    }
}

/// Boolean of two closed, outward-oriented meshes. Output is closed and
/// manifold (watertight, no T-junctions); each triangle keeps the `face_id` of
/// the input triangle it lies on (coplanar overlaps keep `a`'s id).
/// An empty result is returned as an empty mesh (`Ok`).
pub fn boolean(a: &Mesh, b: &Mesh, op: BoolOp) -> Result<Mesh, MeshError> {
    boolean_with(a, b, op, &BoolOptions::default())
}

/// [`boolean`] with explicit options.
pub fn boolean_with(a: &Mesh, b: &Mesh, op: BoolOp, opts: &BoolOptions) -> Result<Mesh, MeshError> {
    let prep = prepare::prepare(a, b, op, opts)?;
    let (ma, mb, eps) = match prep {
        prepare::Prepared::Trivial(m) => return Ok(m),
        prepare::Prepared::Inputs { a, b, eps } => (a, b, eps),
    };
    let mut ctx = ctx::Ctx::new(&ma, &mb, eps);
    let bvh_a = crate::Bvh::from_mesh_padded(&ctx.mesh_a(), eps * 2.0);
    let bvh_b = crate::Bvh::from_mesh_padded(&ctx.mesh_b(), eps * 2.0);
    let na = ctx.na as u32;
    for (ta, tb) in bvh_a.overlapping_pairs(&bvh_b) {
        pair::process_pair(&mut ctx, ta, tb + na);
    }
    let split = retri::retriangulate_all(&mut ctx)?;
    let result = assemble::assemble(&ctx, &split, op, &bvh_a, &bvh_b);
    Ok(result)
}
