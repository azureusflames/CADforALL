use crate::feature::{SweepFeature, SweepPath};
use crate::regen::apply_op::apply;
use crate::regen::context::Ctx;
use crate::regen::error::{RResult, RegenError};
use crate::regen::resolve::resolve_regions;
use cad_geom::Curve3;

fn path_curves(ctx: &Ctx, path: &SweepPath) -> RResult<Vec<Curve3>> {
    let mut out = Vec::new();
    match path {
        SweepPath::SketchCurves(list) => {
            for r in list {
                let sk = ctx
                    .state
                    .sketches
                    .get(&r.sketch)
                    .ok_or_else(|| RegenError::MissingRef(format!("sketch {}", r.sketch)))?;
                let c2 = sk
                    .sketch
                    .entity_curve(r.entity)
                    .ok_or_else(|| RegenError::MissingRef("path curve".into()))?;
                out.push(Curve3::from_curve2_on_plane(&c2, &sk.plane));
            }
        }
        SweepPath::Edges(list) => {
            for e in list {
                let b = ctx
                    .state
                    .body(e.body)
                    .ok_or_else(|| RegenError::MissingRef(format!("body {}", e.body)))?;
                let c = cad_kernel::edge_curve(&b.solid, e.tag).ok_or_else(|| RegenError::MissingRef("path edge".into()))?;
                out.push(c);
            }
        }
    }
    if out.is_empty() {
        return Err(RegenError::Invalid("no sweep path selected".into()));
    }
    Ok(out)
}

pub fn run(ctx: &mut Ctx, p: &SweepFeature) -> RResult<()> {
    let groups = resolve_regions(ctx.state, &p.regions)?;
    let path = path_curves(ctx, &p.path)?;
    let twist = match &p.twist {
        Some(e) => ctx.eval.angle(e)?,
        None => 0.0,
    };
    let mut tools = Vec::new();
    for (plane, regions) in &groups {
        tools.push(cad_kernel::sweep(ctx.feature.0, plane, regions, &path, p.keep_orientation, twist)?);
    }
    apply(ctx.state, ctx.feature, &p.op, tools)
}
