//! Default datum planes (Top/Front/Right) and construction planes.

use super::{feature_visible, SceneInputs};
use crate::backend::model::ids;
use crate::scene::RenderPlane;
use cad_core::BBox3;
use cad_model::FeatureId;

/// Half size of datum planes: scaled to the model, at least 50 mm.
pub fn plane_half_size(inp: &SceneInputs) -> f64 {
    let mut bb = BBox3::from_points(std::iter::empty());
    for b in &inp.base.bodies {
        bb = bb.union(&b.solid.bbox());
    }
    if bb.is_empty() { 50.0 } else { (bb.diagonal() * 0.35).max(50.0) }
}

pub fn planes(inp: &SceneInputs, out: &mut Vec<RenderPlane>) {
    let half = plane_half_size(inp);
    let fixed = [ids::TREE_TOP, ids::TREE_FRONT, ids::TREE_RIGHT];
    for (mut p, tree_id) in RenderPlane::standard_planes(half).into_iter().zip(fixed) {
        p.visible = !inp.hidden.contains(&tree_id);
        out.push(p);
    }
    for (fid, pl) in &inp.base.planes {
        let label = feature_name(inp, *fid);
        out.push(RenderPlane {
            id: ids::PLANE_FEATURE | fid.0,
            label,
            origin: pl.origin,
            x_dir: pl.x_dir,
            y_dir: pl.y_dir,
            half_size: [half * 0.6, half * 0.6],
            color: None,
            visible: feature_visible(inp, *fid),
        });
    }
}

pub fn feature_name(inp: &SceneInputs, f: FeatureId) -> String {
    inp.studio.feature(f).map(|x| x.name.clone()).unwrap_or_default()
}
