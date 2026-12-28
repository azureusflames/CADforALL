use super::edges::replace_body;
use crate::feature::MirrorFeature;
use crate::ids::BodyId;
use crate::regen::context::Ctx;
use crate::regen::error::{RResult, RegenError};
use crate::regen::resolve::resolve_plane;
use crate::regen::state::Body;
use cad_mesh::BoolOp;
use std::sync::Arc;

pub fn run(ctx: &mut Ctx, p: &MirrorFeature) -> RResult<()> {
    let plane = resolve_plane(ctx.state, &p.plane)?;
    if p.bodies.is_empty() {
        return Err(RegenError::Invalid("select bodies to mirror".into()));
    }
    let mut unique: Vec<BodyId> = Vec::with_capacity(p.bodies.len());
    for &b in &p.bodies {
        if !unique.contains(&b) {
            unique.push(b);
        }
    }
    for (i, b) in unique.iter().enumerate() {
        let src = ctx.state.body(*b).ok_or_else(|| RegenError::MissingRef(format!("body {b}")))?.solid.clone();
        let m = cad_kernel::mirror(&src, &plane, 1);
        if p.merge {
            let u = cad_kernel::boolean(&src, &m, BoolOp::Union)?;
            replace_body(ctx.state, *b, u, ctx.feature);
        } else {
            let id = BodyId(ctx.feature.0 + ((i as u64 + 1) << 48));
            let name = ctx.state.next_body_name();
            ctx.state.bodies.push(Body { id, name, solid: Arc::new(m), last_feature: ctx.feature });
        }
    }
    Ok(())
}
