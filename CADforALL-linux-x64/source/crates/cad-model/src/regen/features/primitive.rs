use crate::feature::{PrimitiveFeature, PrimitiveShape};
use crate::regen::apply_op::apply;
use crate::regen::context::Ctx;
use crate::regen::error::RResult;
use crate::regen::resolve::resolve_plane;
use cad_kernel::primitives;

pub fn run(ctx: &mut Ctx, p: &PrimitiveFeature) -> RResult<()> {
    let plane = resolve_plane(ctx.state, &p.plane)?;
    let f = ctx.feature.0;
    let e = ctx.eval;
    let local = match &p.shape {
        PrimitiveShape::Box { x, y, z } => primitives::box_solid(f, e.length(x)?, e.length(y)?, e.length(z)?)?,
        PrimitiveShape::Cylinder { radius, height } => primitives::cylinder(f, e.length(radius)?, e.length(height)?)?,
        PrimitiveShape::Cone { r1, r2, height } => primitives::cone(f, e.length(r1)?, e.length(r2)?, e.length(height)?)?,
        PrimitiveShape::Sphere { radius } => primitives::sphere(f, e.length(radius)?)?,
        PrimitiveShape::Torus { major, minor } => primitives::torus(f, e.length(major)?, e.length(minor)?)?,
    };
    let solid = local.transformed(&plane.to_matrix());
    apply(ctx.state, ctx.feature, &p.op, vec![solid])
}
