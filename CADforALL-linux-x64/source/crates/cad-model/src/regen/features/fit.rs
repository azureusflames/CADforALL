//! Fit executor: offset the hole-side and shaft-side faces by the fit's
//! removals (cad_parts::fit) on whichever bodies they belong to.

use crate::feature::FitFeature;
use crate::ids::BodyId;
use crate::refs::FaceRef;
use crate::regen::context::Ctx;
use crate::regen::error::{RResult, RegenError};
use crate::regen::eval::Evaluator;
use crate::regen::state::RegenState;
use cad_core::FaceTag;
use cad_geom::Surface;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Nominal diameter: the first cylindrical face (hole side first).
pub fn nominal_diameter(state: &RegenState, p: &FitFeature) -> Option<f64> {
    p.hole_faces.iter().chain(&p.shaft_faces).find_map(|f| {
        let face = state.body(f.body)?.solid.face(f.tag)?;
        match &face.surface {
            Surface::Cylinder { radius, .. } => Some(2.0 * radius),
            _ => None,
        }
    })
}

/// (hole removal, shaft removal) in mm along the face normals into the
/// material, as applied by the feature.
pub fn fit_removals(e: &Evaluator, state: &RegenState, p: &FitFeature) -> RResult<(f64, f64)> {
    let gap = if p.preset.is_iso() { 0.0 } else { e.length(&p.gap)? };
    cad_parts::fit::removals(p.preset, gap, p.side, nominal_diameter(state, p)).map_err(RegenError::Invalid)
}

pub fn run(ctx: &mut Ctx, p: &FitFeature) -> RResult<()> {
    if p.hole_faces.is_empty() && p.shaft_faces.is_empty() {
        return Err(RegenError::Invalid("select the hole faces and/or the shaft faces".into()));
    }
    if p.hole_faces.iter().any(|h| p.shaft_faces.contains(h)) {
        return Err(RegenError::Invalid("a face cannot be on both the hole and the shaft side".into()));
    }
    let (rh, rs) = fit_removals(ctx.eval, ctx.state, p)?;
    let mut per_body: BTreeMap<BodyId, Vec<(FaceTag, f64)>> = BTreeMap::new();
    let mut add = |list: &[FaceRef], d: f64| {
        for f in list {
            per_body.entry(f.body).or_default().push((f.tag, d));
        }
    };
    add(&p.hole_faces, rh);
    add(&p.shaft_faces, rs);
    for (body, offsets) in per_body {
        let b = ctx.state.body(body).ok_or_else(|| RegenError::MissingRef(format!("body {body}")))?;
        for (t, _) in &offsets {
            if b.solid.face(*t).is_none() {
                return Err(RegenError::MissingRef("a fit face no longer exists".into()));
            }
        }
        let s = cad_parts::fit::offset_faces(&b.solid, &offsets).map_err(RegenError::Invalid)?;
        let b = ctx.state.body_mut(body).unwrap();
        b.solid = Arc::new(s);
        b.last_feature = ctx.feature;
    }
    Ok(())
}
