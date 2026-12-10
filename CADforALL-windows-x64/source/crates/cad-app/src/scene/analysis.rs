//! Analysis overlays (print checks): coloured triangles drawn over the
//! bodies at the same depth, plus a legend. Produced by the backend,
//! drawn by the viewport; never part of the model.

use cad_core::DVec3;
use egui::Color32;

#[derive(Clone, Debug, Default)]
pub struct AnalysisOverlay {
    /// Changes whenever the content changes (GPU re-upload).
    pub key: u64,
    pub title: String,
    /// World-space triangles (same vertices as the body meshes) and colours.
    pub tris: Vec<([DVec3; 3], Color32)>,
    pub legend: Vec<(Color32, String)>,
    /// Extra lines under the legend (e.g. "support area 312 mm²").
    pub notes: Vec<String>,
}
