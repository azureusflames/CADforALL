//! Extrude defaults for text sketches (ADR-031): when the last sketch contains
//! text, the dialog starts with every letter selected (emboss = Add, engrave =
//! Remove) and a shallow 1 mm depth.

use super::fields::ConvCtx;
use cad_model::{RegionRef, Selection};

/// All letter regions of the last sketch, if it has text (empty otherwise).
pub fn last_sketch_text(ctx: &ConvCtx) -> Vec<Selection> {
    let last = ctx
        .studio
        .features
        .iter()
        .take_while(|f| Some(f.id) != ctx.editing)
        .filter(|f| !f.suppressed && matches!(f.kind, cad_model::FeatureKind::Sketch(_)))
        .last();
    let Some(f) = last else { return vec![] };
    let Some(sk) = ctx.state.sketches.get(&f.id) else { return vec![] };
    cad_sketch::text_regions(&sk.sketch, &sk.regions, None).into_iter().map(|region| Selection::Region(RegionRef { sketch: f.id, region })).collect()
}
