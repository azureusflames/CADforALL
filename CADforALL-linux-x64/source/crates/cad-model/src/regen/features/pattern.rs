use super::edges::replace_body;
use crate::feature::{CircularPatternFeature, LinearPatternFeature};
use crate::ids::BodyId;
use crate::regen::context::Ctx;
use crate::regen::error::{RResult, RegenError};
use crate::regen::resolve::resolve_axis;
use crate::regen::state::Body;
use cad_core::DMat4;
use cad_mesh::BoolOp;
use std::sync::Arc;

/// Place transformed copies of each body: merge into the original or add as new bodies.
pub(super) fn place_copies(ctx: &mut Ctx, bodies: &[BodyId], transforms: &[DMat4], merge: bool) -> RResult<()> {
    if bodies.is_empty() {
        return Err(RegenError::Invalid("select bodies to pattern".into()));
    }
    let mut unique: Vec<BodyId> = Vec::with_capacity(bodies.len());
    for &b in bodies {
        if !unique.contains(&b) {
            unique.push(b);
        }
    }
    for (bi, b) in unique.iter().enumerate() {
        let src = ctx.state.body(*b).ok_or_else(|| RegenError::MissingRef(format!("body {b}")))?.solid.clone();
        let mut acc = (*src).clone();
        for (i, m) in transforms.iter().enumerate() {
            let copy = cad_kernel::transform_copy(&src, m, (i + 1) as u32);
            if merge {
                acc = cad_kernel::boolean(&acc, &copy, BoolOp::Union)?;
            } else {
                let id = BodyId(ctx.feature.0 + (((bi * 1000 + i) as u64 + 1) << 48));
                let name = ctx.state.next_body_name();
                ctx.state.bodies.push(Body { id, name, solid: Arc::new(copy), last_feature: ctx.feature });
            }
        }
        if merge {
            replace_body(ctx.state, *b, acc, ctx.feature);
        }
    }
    Ok(())
}

pub fn run_linear(ctx: &mut Ctx, p: &LinearPatternFeature) -> RResult<()> {
    let n = ctx.eval.count(&p.count)?;
    let d = ctx.eval.length(&p.spacing)?;
    let mut dir = resolve_axis(ctx.state, &p.direction)?.dir;
    if p.flip {
        dir = -dir;
    }
    let mut steps = vec![];
    for i in 0..n {
        steps.push(dir * d * i as f64);
    }
    let mut offsets = steps.clone();
    if let Some((ax, cnt, sp)) = &p.second {
        let n2 = ctx.eval.count(cnt)?;
        let d2 = ctx.eval.length(sp)?;
        let dir2 = resolve_axis(ctx.state, ax)?.dir;
        offsets.clear();
        for j in 0..n2 {
            for s in &steps {
                offsets.push(*s + dir2 * d2 * j as f64);
            }
        }
    }
    let transforms: Vec<DMat4> = offsets.into_iter().skip(1).map(DMat4::from_translation).collect();
    place_copies(ctx, &p.bodies, &transforms, p.merge)
}

pub fn run_circular(ctx: &mut Ctx, p: &CircularPatternFeature) -> RResult<()> {
    let n = ctx.eval.count(&p.count)?;
    let total = ctx.eval.angle(&p.angle)?;
    let mut axis = resolve_axis(ctx.state, &p.axis)?;
    if p.flip {
        axis.dir = -axis.dir;
    }
    let full = (total.abs() - std::f64::consts::TAU).abs() < 1e-9;
    let step = if full { total / n as f64 } else { total / (n.max(2) - 1) as f64 };
    let transforms: Vec<DMat4> = (1..n).map(|i| axis.rotation(step * i as f64)).collect();
    place_copies(ctx, &p.bodies, &transforms, p.merge)
}
