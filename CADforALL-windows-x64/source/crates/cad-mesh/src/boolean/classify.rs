//! Patch classification relative to the other mesh: outside, inside, or
//! coplanar with a face of the other mesh (same or opposite orientation).

use super::ctx::Ctx;
use super::retri::Frag;
use crate::geom::closest_point_on_triangle;
use crate::{Bvh, Mesh};
use cad_core::{BBox3, DVec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Outside,
    Inside,
    /// Coplanar with a face of the other mesh, normals agree.
    Same,
    /// Coplanar with a face of the other mesh, normals opposite.
    Opposite,
}

/// The other mesh of a classification: triangles (local ids, over the
/// global point array), BVH over them, and the global id offset.
pub struct Other<'a> {
    pub mesh: &'a Mesh,
    pub bvh: &'a Bvh,
    pub offset: u32,
}

fn centroid(ctx: &Ctx, f: &Frag) -> DVec3 {
    f.v.iter().map(|&i| ctx.pts[i as usize]).sum::<DVec3>() / 3.0
}

fn area(ctx: &Ctx, f: &Frag) -> f64 {
    let p = f.v.map(|i| ctx.pts[i as usize]);
    crate::geom::tri_area(p[0], p[1], p[2])
}

/// Coplanar test of fragment `pts` (centroid `c`, unit normal `n`) against the other mesh.
fn coplanar_class(ctx: &Ctx, pts: [DVec3; 3], c: DVec3, n: DVec3, other: &Other) -> Option<Class> {
    let tol = ctx.eps * 4.0;
    let q = BBox3 { min: c - DVec3::splat(tol), max: c + DVec3::splat(tol) };
    let mut res = None;
    other.bvh.query_box(&q, |lt| {
        if res.is_some() {
            return;
        }
        let g = lt + other.offset;
        let no = ctx.normals[g as usize];
        let d = n.dot(no);
        if d.abs() < 1.0 - 1e-5 {
            return;
        }
        let [a, b, cc] = other.mesh.triangle(lt as usize);
        if pts.iter().all(|&p| (p - a).dot(no).abs() <= tol)
            && (closest_point_on_triangle(c, a, b, cc) - c).length() <= tol
        {
            res = Some(if d > 0.0 { Class::Same } else { Class::Opposite });
        }
    });
    res
}

/// Classifies one patch using its largest fragments as samples.
pub fn classify_patch(ctx: &Ctx, frags: &[Frag], patch: &[usize], other: &Other) -> Class {
    let mut order: Vec<(f64, usize)> = patch.iter().map(|&i| (area(ctx, &frags[i]), i)).collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut last_w = 0.0;
    for &(_, fi) in order.iter().take(5) {
        let f = &frags[fi];
        let pts = f.v.map(|i| ctx.pts[i as usize]);
        let c = centroid(ctx, f);
        if let Some(cl) = coplanar_class(ctx, pts, c, ctx.normals[f.src as usize], other) {
            return cl;
        }
        let w = crate::query::winding_number(other.mesh, c);
        if w > 0.7 {
            return Class::Inside;
        }
        if w < 0.3 {
            return Class::Outside;
        }
        last_w = w;
    }
    if last_w > 0.5 { Class::Inside } else { Class::Outside }
}
