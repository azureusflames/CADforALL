//! One executor per feature kind.

mod axis;
mod boolean;
mod chamfer;
mod edges;
mod extrude;
mod face_edit;
mod fillet;
pub mod fit;
pub mod gear;
pub mod hole;
mod import;
mod loft;
mod mirror;
mod pattern;
mod plane;
mod primitive;
mod revolve;
mod shell;
mod sketch;
mod split;
pub mod standard_part;
mod split_print;
mod sweep;
pub mod thread;
mod transform;

pub use sketch::sketch_line_points;

use super::context::Ctx;
use super::error::RResult;
use super::eval::Evaluator;
use super::state::RegenState;
use crate::feature::{Feature, FeatureKind};

/// Execute one feature, recording any error against it.
pub fn execute(eval: &Evaluator, state: &mut RegenState, f: &Feature) {
    let mut ctx = Ctx { eval, state, feature: f.id };
    if let Err(e) = run(&mut ctx, &f.kind) {
        ctx.state.errors.insert(f.id, e.to_string());
    }
}

fn run(ctx: &mut Ctx, kind: &FeatureKind) -> RResult<()> {
    match kind {
        FeatureKind::Sketch(p) => sketch::run(ctx, p),
        FeatureKind::Plane(p) => plane::run(ctx, p),
        FeatureKind::Axis(p) => axis::run(ctx, p),
        FeatureKind::Extrude(p) => extrude::run(ctx, p),
        FeatureKind::Revolve(p) => revolve::run(ctx, p),
        FeatureKind::Sweep(p) => sweep::run(ctx, p),
        FeatureKind::Loft(p) => loft::run(ctx, p),
        FeatureKind::Fillet(p) => fillet::run(ctx, p),
        FeatureKind::Chamfer(p) => chamfer::run(ctx, p),
        FeatureKind::Shell(p) => shell::run(ctx, p),
        FeatureKind::Boolean(p) => boolean::run(ctx, p),
        FeatureKind::LinearPattern(p) => pattern::run_linear(ctx, p),
        FeatureKind::CircularPattern(p) => pattern::run_circular(ctx, p),
        FeatureKind::Mirror(p) => mirror::run(ctx, p),
        FeatureKind::Transform(p) => transform::run(ctx, p),
        FeatureKind::DeleteBodies(p) => transform::run_delete(ctx, p),
        FeatureKind::Split(p) => split::run(ctx, p),
        FeatureKind::SplitForPrint(p) => split_print::run(ctx, p),
        FeatureKind::Primitive(p) => primitive::run(ctx, p),
        FeatureKind::Import(p) => import::run(ctx, p),
        FeatureKind::Gear(p) => gear::run(ctx, p),
        FeatureKind::Thread(p) => thread::run(ctx, p),
        FeatureKind::Hole(p) => hole::run(ctx, p),
        FeatureKind::StandardPart(p) => standard_part::run(ctx, p),
        FeatureKind::Fit(p) => fit::run(ctx, p),
        FeatureKind::FaceEdit(p) => face_edit::run(ctx, p),
    }
}
