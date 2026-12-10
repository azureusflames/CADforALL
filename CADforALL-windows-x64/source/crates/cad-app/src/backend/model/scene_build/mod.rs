//! Builds the [`RenderScene`] of the active part studio from regeneration
//! results: bodies (cached tessellations), datum / construction planes,
//! construction axes, solved sketch overlays and pickable sketch-region fills.

mod axes;
mod cosmetic;
pub mod bodies;
mod planes;
mod regions;
pub mod sketch_overlay;

pub use bodies::body_name as body_name_pub;

/// Id namespace bits of cosmetic-thread overlays.
pub fn cosmetic_ns() -> u64 {
    cosmetic::COSMETIC_SKETCH
}

use super::tess_cache::TessCache;
use crate::scene::RenderScene;
use cad_model::regen::RegenState;
use cad_model::{FeatureId, PartStudio};
use std::collections::HashSet;

/// Everything needed to build the scene.
pub struct SceneInputs<'a> {
    /// State shown (and picked) as the model.
    pub base: &'a RegenState,
    /// Result of a feature being previewed (drawn, not pickable).
    pub preview: Option<&'a RegenState>,
    pub studio: &'a PartStudio,
    /// Hidden tree items (sketches, planes, axes, default planes).
    pub hidden: &'a HashSet<u64>,
    /// Sketch currently open in the sketch editor (drawn by the editor).
    pub editing_sketch: Option<FeatureId>,
    /// Show translucent, pickable sketch region fills.
    pub show_regions: bool,
}

pub fn build(inp: &SceneInputs, cache: &mut TessCache) -> RenderScene {
    let mut scene = RenderScene::default();
    bodies::model_bodies(inp, cache, &mut scene.bodies);
    if inp.show_regions {
        regions::region_bodies(inp, &mut scene.bodies);
    }
    planes::planes(inp, &mut scene.planes);
    sketch_overlay::sketches(inp, &mut scene.sketches);
    axes::axes(inp, &mut scene.sketches);
    cosmetic::threads(inp, &mut scene.sketches);
    cache.retain_used();
    scene
}

/// Is a feature's sketch / plane / axis shown?
pub(super) fn feature_visible(inp: &SceneInputs, f: FeatureId) -> bool {
    !inp.hidden.contains(&f.0)
}

#[cfg(test)]
mod tests;
