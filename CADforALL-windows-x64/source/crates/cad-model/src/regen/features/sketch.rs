use crate::feature::SketchFeature;
use crate::regen::context::Ctx;
use crate::regen::error::RResult;
use crate::regen::resolve::resolve_plane;
use crate::regen::state::SolvedSketch;
use cad_core::DVec2;

pub fn run(ctx: &mut Ctx, p: &SketchFeature) -> RResult<()> {
    let plane = resolve_plane(ctx.state, &p.plane)?;
    let mut sketch = p.sketch.clone();
    ctx.eval.apply_sketch_dimensions(&mut sketch)?;
    let report = cad_sketch::solve(&mut sketch);
    let fully = report.is_fully_constrained();
    let status = report.to_string();
    let regions = cad_sketch::regions(&sketch);
    if report.is_failure() {
        ctx.state.warnings.insert(ctx.feature, status.clone());
    }
    ctx.state.sketches.insert(ctx.feature, SolvedSketch { plane, sketch, regions, status, fully_constrained: fully });
    Ok(())
}

/// End points (2D, sketch coordinates) of a sketch line entity.
pub fn sketch_line_points(sk: &cad_sketch::Sketch, entity: u64) -> Option<(DVec2, DVec2)> {
    sk.line_endpoints(entity)
}
