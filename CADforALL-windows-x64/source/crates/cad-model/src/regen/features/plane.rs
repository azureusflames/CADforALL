use crate::feature::{PlaneDef, PlaneFeature};
use crate::regen::context::Ctx;
use crate::regen::error::{RResult, RegenError};
use crate::regen::resolve::{resolve_axis, resolve_plane};
use cad_core::Plane;

pub fn run(ctx: &mut Ctx, p: &PlaneFeature) -> RResult<()> {
    let mut plane = match &p.def {
        PlaneDef::Offset { base, distance } => {
            let b = resolve_plane(ctx.state, base)?;
            b.offset(ctx.eval.length(distance)?)
        }
        PlaneDef::Angle { base, axis, angle } => {
            let b = resolve_plane(ctx.state, base)?;
            let ax = resolve_axis(ctx.state, axis)?;
            let m = ax.rotation(ctx.eval.angle(angle)?);
            let o = b.project(ax.origin);
            Plane { origin: o, ..b }.transformed(&m)
        }
        PlaneDef::Midplane { a, b } => {
            let pa = resolve_plane(ctx.state, a)?;
            let pb = resolve_plane(ctx.state, b)?;
            let mid = (pa.origin + pb.project(pa.origin)) * 0.5;
            Plane { origin: mid, ..pa }
        }
        PlaneDef::NormalToAxis { axis, offset } => {
            let ax = resolve_axis(ctx.state, axis)?;
            Plane::from_normal(ax.origin + ax.dir * ctx.eval.length(offset)?, ax.dir)
        }
        PlaneDef::ThreePoints { points } => {
            let [a, b, c] = points.map(cad_core::DVec3::from_array);
            let n = (b - a).cross(c - a);
            if n.length() < 1e-9 {
                return Err(RegenError::Invalid("points are collinear".into()));
            }
            Plane::new(a, n, b - a)
        }
    };
    if p.flip {
        plane = plane.flipped();
    }
    ctx.state.planes.insert(ctx.feature, plane);
    Ok(())
}
