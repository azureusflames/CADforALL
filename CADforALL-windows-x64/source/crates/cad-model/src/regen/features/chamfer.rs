use super::edges::{group_edges_by_body, replace_body};
use crate::feature::{ChamferFeature, ChamferKind};
use crate::regen::context::Ctx;
use crate::regen::error::{RResult, RegenError};

pub fn run(ctx: &mut Ctx, p: &ChamferFeature) -> RResult<()> {
    let (d1, d2) = match &p.kind {
        ChamferKind::Equal(d) => {
            let d = ctx.eval.length(d)?;
            (d, d)
        }
        ChamferKind::TwoDistances(a, b) => (ctx.eval.length(a)?, ctx.eval.length(b)?),
        ChamferKind::DistanceAngle(d, a) => {
            let d = ctx.eval.length(d)?;
            (d, d * ctx.eval.angle(a)?.tan())
        }
    };
    if d1 <= 0.0 || d2 <= 0.0 {
        return Err(RegenError::Invalid("chamfer distances must be positive".into()));
    }
    for (body, edges) in group_edges_by_body(ctx.state, &p.edges, p.tangent_propagation)? {
        let s = ctx.state.body(body).unwrap().solid.clone();
        let out = cad_kernel::chamfer(&s, ctx.feature.0, &edges, d1, d2)?;
        replace_body(ctx.state, body, out, ctx.feature);
    }
    Ok(())
}
