use crate::feature::ImportFeature;
use crate::ids::BodyId;
use crate::regen::context::Ctx;
use crate::regen::error::RResult;
use crate::regen::state::Body;
use std::sync::Arc;

pub fn run(ctx: &mut Ctx, p: &ImportFeature) -> RResult<()> {
    for (i, (name, mesh)) in p.bodies.iter().enumerate() {
        let solid = cad_kernel::from_mesh(ctx.feature.0, mesh);
        let id = BodyId(ctx.feature.0 + ((i as u64) << 48));
        let name = if name.is_empty() { ctx.state.next_body_name() } else { name.clone() };
        ctx.state.bodies.push(Body { id, name, solid: Arc::new(solid), last_feature: ctx.feature });
    }
    Ok(())
}
