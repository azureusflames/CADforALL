use crate::feature::LoftFeature;
use crate::regen::apply_op::apply;
use crate::regen::context::Ctx;
use crate::regen::error::{RResult, RegenError};
use crate::regen::resolve::resolve_regions;

pub fn run(ctx: &mut Ctx, p: &LoftFeature) -> RResult<()> {
    if p.sections.len() < 2 {
        return Err(RegenError::Invalid("loft needs at least two profiles".into()));
    }
    let mut sections = Vec::new();
    for r in &p.sections {
        let g = resolve_regions(ctx.state, std::slice::from_ref(r))?;
        let (plane, regions) = g.into_iter().next().unwrap();
        sections.push((plane, regions.into_iter().next().unwrap()));
    }
    let solid = cad_kernel::loft(ctx.feature.0, &sections, p.closed)?;
    apply(ctx.state, ctx.feature, &p.op, vec![solid])
}
