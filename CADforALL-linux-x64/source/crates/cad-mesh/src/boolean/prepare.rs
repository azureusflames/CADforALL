//! Input preparation: tolerance, cleaning, trivial cases, and snapping B's
//! vertices onto A's so coincident vertices share one global id.

use super::{BoolOp, BoolOptions};
use crate::repair::{compact, remove_degenerate, remove_duplicate_faces, weld};
use crate::{Mesh, MeshError};

pub enum Prepared {
    /// Result known without intersecting.
    Trivial(Mesh),
    /// Cleaned inputs sharing one position array, plus the tolerance.
    Inputs { a: Mesh, b: Mesh, eps: f64 },
}

fn clean(m: &Mesh, eps: f64) -> Mesh {
    let m = weld(m, eps);
    let m = remove_degenerate(&m, eps);
    compact(&remove_duplicate_faces(&m))
}

/// Tolerance used for inputs `a` and `b`.
pub fn tolerance(a: &Mesh, b: &Mesh, opts: &BoolOptions) -> f64 {
    opts.tolerance.unwrap_or_else(|| (a.bbox().union(&b.bbox()).diagonal() * 1e-9).max(1e-12))
}

pub fn prepare(a: &Mesh, b: &Mesh, op: BoolOp, opts: &BoolOptions) -> Result<Prepared, MeshError> {
    let eps = tolerance(a, b, opts);
    let (a, b) = (clean(a, eps), clean(b, eps));
    if opts.require_closed && (!crate::topology::is_closed(&a) || !crate::topology::is_closed(&b)) {
        return Err(MeshError::NotClosed);
    }
    let disjoint = a.is_empty() || b.is_empty() || !a.bbox().expanded(eps * 4.0).intersects(&b.bbox());
    if disjoint {
        let m = match op {
            BoolOp::Union => {
                let mut m = a.clone();
                m.append(&b);
                m
            }
            BoolOp::Difference => a.clone(),
            BoolOp::Intersection => Mesh::new(),
        };
        return Ok(Prepared::Trivial(m));
    }
    // Snap: weld A's and B's positions together (A's come first and win).
    let mut all = a.positions.clone();
    all.extend_from_slice(&b.positions);
    let (remap, merged) = crate::repair::weld_positions(&all, eps);
    let na = a.positions.len();
    let ra = Mesh {
        positions: merged.clone(),
        triangles: a.triangles.iter().map(|t| t.map(|v| remap[v as usize])).collect(),
        face_ids: a.face_ids.clone(),
    };
    let mut rb = Mesh { positions: merged, triangles: Vec::new(), face_ids: Vec::new() };
    for (t, &f) in b.triangles.iter().zip(&b.face_ids) {
        let n = t.map(|v| remap[na + v as usize]);
        if n[0] != n[1] && n[1] != n[2] && n[0] != n[2] {
            rb.triangles.push(n);
            rb.face_ids.push(f);
        }
    }
    Ok(Prepared::Inputs { a: ra, b: rb, eps })
}
