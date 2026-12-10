use super::edges::{group_edges_by_body, replace_body};
use crate::feature::FilletFeature;
use crate::regen::context::Ctx;
use crate::regen::error::{RResult, RegenError};

pub fn run(ctx: &mut Ctx, p: &FilletFeature) -> RResult<()> {
    let r = ctx.eval.length(&p.radius)?;
    if r <= 0.0 {
        return Err(RegenError::Invalid("radius must be positive".into()));
    }
    let mut points = Vec::with_capacity(p.radius_points.len());
    for rp in &p.radius_points {
        let pr = ctx.eval.length(&rp.radius)?;
        if pr <= 0.0 || !(0.0..=1.0).contains(&rp.u) {
            return Err(RegenError::Invalid("radius points need 0 <= position <= 1 and positive radii".into()));
        }
        points.push((rp.u, pr));
    }
    let spec = cad_kernel::FilletSpec { radius: r, radius_points: points, smooth: p.smooth, setback: p.setback.max(1.0) };
    for (body, edges) in group_edges_by_body(ctx.state, &p.edges, p.tangent_propagation)? {
        let s = ctx.state.body(body).unwrap().solid.clone();
        let out = cad_kernel::fillet_with(&s, ctx.feature.0, &edges, &spec)?;
        replace_body(ctx.state, body, out, ctx.feature);
    }
    Ok(())
}
