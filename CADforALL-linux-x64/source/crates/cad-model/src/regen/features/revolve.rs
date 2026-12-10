use crate::feature::{RevolveExtent, RevolveFeature};
use crate::regen::apply_op::apply;
use crate::regen::context::Ctx;
use crate::regen::error::RResult;
use crate::regen::resolve::{resolve_axis, resolve_regions};
use std::f64::consts::TAU;

pub fn run(ctx: &mut Ctx, p: &RevolveFeature) -> RResult<()> {
    let groups = resolve_regions(ctx.state, &p.regions)?;
    let mut axis = resolve_axis(ctx.state, &p.axis)?;
    if p.flip {
        axis.dir = -axis.dir;
    }
    let (a0, a1) = match &p.extent {
        RevolveExtent::Full => (0.0, TAU),
        RevolveExtent::OneSide(e) => (0.0, ctx.eval.angle(e)?),
        RevolveExtent::Symmetric(e) => {
            let h = ctx.eval.angle(e)? * 0.5;
            (-h, h)
        }
        RevolveExtent::TwoSides(a, b) => (-ctx.eval.angle(b)?, ctx.eval.angle(a)?),
    };
    let mut tools = Vec::new();
    for (plane, regions) in &groups {
        tools.push(cad_kernel::revolve(ctx.feature.0, plane, regions, &axis, a0, a1)?);
    }
    apply(ctx.state, ctx.feature, &p.op, tools)
}
