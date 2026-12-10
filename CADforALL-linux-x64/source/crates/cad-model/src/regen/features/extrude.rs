use crate::feature::{EndCondition, ExtrudeFeature};
use crate::regen::apply_op::apply;
use crate::regen::context::Ctx;
use crate::regen::error::{RResult, RegenError};
use crate::regen::resolve::{face_plane, resolve_regions};
use cad_core::{DVec3, Plane};
use cad_geom::Region2;

/// Distance along `dir` from `plane` covered by an end condition (one side).
fn side_extent(ctx: &Ctx, plane: &Plane, dir: DVec3, end: &EndCondition) -> RResult<(f64, f64)> {
    Ok(match end {
        EndCondition::Blind(e) => (0.0, ctx.eval.length(e)?),
        EndCondition::Symmetric(e) => {
            let d = ctx.eval.length(e)? * 0.5;
            (-d, d)
        }
        EndCondition::UpToFace { face, offset } => {
            let fp = face_plane(ctx.state, face)?;
            let denom = dir.dot(fp.normal);
            if denom.abs() < 1e-9 {
                return Err(RegenError::Invalid("up-to face is parallel to the extrude direction".into()));
            }
            let d = (fp.origin - plane.origin).dot(fp.normal) / denom;
            (0.0, d + ctx.eval.length(offset)?)
        }
        EndCondition::ThroughAll => {
            let mut bb = cad_core::BBox3::EMPTY;
            for b in &ctx.state.bodies {
                bb = bb.union(&b.solid.bbox());
            }
            let d = if bb.is_empty() { 1000.0 } else { bb.diagonal() + (bb.center() - plane.origin).length() + 1.0 };
            (0.0, d)
        }
    })
}

pub fn run(ctx: &mut Ctx, p: &ExtrudeFeature) -> RResult<()> {
    let mut groups: Vec<(Plane, Vec<Region2>)> = Vec::new();
    if !p.regions.is_empty() {
        groups = resolve_regions(ctx.state, &p.regions)?;
    }
    for f in &p.faces {
        let plane = face_plane(ctx.state, f)?;
        let body = ctx.state.body(f.body).unwrap();
        let region = cad_kernel::planar_face_region(&body.solid, f.tag, &plane)
            .ok_or_else(|| RegenError::Invalid("cannot extrude this face".into()))?;
        groups.push((plane, vec![region]));
    }
    if groups.is_empty() {
        return Err(RegenError::Invalid("no profile selected".into()));
    }
    let draft = match &p.draft {
        Some(e) => ctx.eval.angle(e)?,
        None => 0.0,
    };
    let mut tools = Vec::new();
    for (plane, regions) in &groups {
        let dir = if p.flip { -plane.normal } else { plane.normal };
        let (mut s, mut e) = side_extent(ctx, plane, dir, &p.end)?;
        if let Some(second) = &p.second {
            let (_, e2) = side_extent(ctx, plane, -dir, second)?;
            s = -e2;
        }
        if e < s {
            std::mem::swap(&mut s, &mut e);
        }
        if (e - s).abs() < 1e-9 {
            return Err(RegenError::Invalid("extrude depth is zero".into()));
        }
        tools.push(cad_kernel::extrude(ctx.feature.0, plane, regions, dir, s, e, draft)?);
    }
    apply(ctx.state, ctx.feature, &p.op, tools)
}
