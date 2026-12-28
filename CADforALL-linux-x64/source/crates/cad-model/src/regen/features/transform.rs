use super::edges::replace_body;
use super::pattern::place_copies;
use crate::feature::{DeleteBodiesFeature, TransformFeature};
use crate::regen::context::Ctx;
use crate::regen::error::{RResult, RegenError};
use crate::regen::resolve::resolve_axis;
use cad_core::{DMat4, DVec3};

pub fn run(ctx: &mut Ctx, p: &TransformFeature) -> RResult<()> {
    let t = DVec3::new(
        ctx.eval.length(&p.translate[0])?,
        ctx.eval.length(&p.translate[1])?,
        ctx.eval.length(&p.translate[2])?,
    );
    let mut m = DMat4::from_translation(t);
    if let Some((ax, ang)) = &p.rotate {
        let axis = resolve_axis(ctx.state, ax)?;
        m *= axis.rotation(ctx.eval.angle(ang)?);
    }
    if p.copy {
        return place_copies(ctx, &p.bodies, &[m], false);
    }
    if p.bodies.is_empty() {
        return Err(RegenError::Invalid("select bodies".into()));
    }
    let mut bodies = Vec::with_capacity(p.bodies.len());
    for &b in &p.bodies {
        if !bodies.contains(&b) {
            bodies.push(b);
        }
    }
    for b in &bodies {
        let s = ctx.state.body(*b).ok_or_else(|| RegenError::MissingRef(format!("body {b}")))?.solid.transformed(&m);
        replace_body(ctx.state, *b, s, ctx.feature);
    }
    Ok(())
}

pub fn run_delete(ctx: &mut Ctx, p: &DeleteBodiesFeature) -> RResult<()> {
    for b in &p.bodies {
        ctx.state.remove_body(*b);
    }
    Ok(())
}
