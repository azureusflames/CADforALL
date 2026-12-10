//! Selection of classified patches per operation and output clean-up.

use super::classify::{classify_patch, Class, Other};
use super::ctx::Ctx;
use super::retri::Split;
use super::BoolOp;
use crate::{Bvh, Mesh};

/// Keep decision for a patch: None = drop, Some(flip).
fn keep(op: BoolOp, from_a: bool, c: Class) -> Option<bool> {
    use Class::*;
    match (op, from_a, c) {
        (BoolOp::Union, true, Outside | Same) => Some(false),
        (BoolOp::Union, false, Outside) => Some(false),
        (BoolOp::Intersection, true, Inside | Same) => Some(false),
        (BoolOp::Intersection, false, Inside) => Some(false),
        (BoolOp::Difference, true, Outside | Opposite) => Some(false),
        (BoolOp::Difference, false, Inside) => Some(true),
        _ => None,
    }
}

pub fn assemble(ctx: &Ctx, split: &Split, op: BoolOp, bvh_a: &Bvh, bvh_b: &Bvh) -> Mesh {
    let (ma, mb) = (ctx.mesh_a(), ctx.mesh_b());
    let oa = Other { mesh: &ma, bvh: bvh_a, offset: 0 };
    let ob = Other { mesh: &mb, bvh: bvh_b, offset: ctx.na as u32 };
    let frags = &split.frags;
    let a_idx: Vec<usize> = (0..frags.len()).filter(|&i| ctx.is_a(frags[i].src)).collect();
    let b_idx: Vec<usize> = (0..frags.len()).filter(|&i| !ctx.is_a(frags[i].src)).collect();
    let mut out = Mesh { positions: ctx.pts.clone(), triangles: Vec::new(), face_ids: Vec::new() };
    for (idx, from_a) in [(&a_idx, true), (&b_idx, false)] {
        let other = if from_a { &ob } else { &oa };
        for patch in super::patches::patches(frags, idx, &split.marks) {
            let class = classify_patch(ctx, frags, &patch, other);
            let Some(flip) = keep(op, from_a, class) else { continue };
            for &fi in &patch {
                let f = frags[fi];
                let mut t = f.v;
                if flip {
                    t.swap(1, 2);
                }
                out.triangles.push(t);
                out.face_ids.push(ctx.fids[f.src as usize]);
            }
        }
    }
    cleanup(&out, ctx.eps)
}

/// Weld near-duplicates, remove degenerate and cancelling faces.
fn cleanup(m: &Mesh, eps: f64) -> Mesh {
    let m = crate::repair::weld(m, eps);
    let m = crate::repair::remove_degenerate(&m, eps);
    let m = crate::repair::remove_duplicate_faces(&m);
    crate::repair::compact(&m)
}
