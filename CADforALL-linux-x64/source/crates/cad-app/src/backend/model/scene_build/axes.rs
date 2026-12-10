//! Construction axes drawn as one-line construction sketch overlays
//! (pickable as sketch entities, mapped back to `AxisRef::Feature`).

use super::{feature_visible, planes::plane_half_size, SceneInputs};
use crate::backend::model::ids;
use crate::scene::{SketchEntity, SketchGeom, SketchOverlay, SketchStyle};
use cad_core::{DVec2, DVec3};

pub fn axes(inp: &SceneInputs, out: &mut Vec<SketchOverlay>) {
    let len = plane_half_size(inp) * 0.8;
    for (fid, ax) in &inp.base.axes {
        let dir = ax.dir.normalize_or_zero();
        if dir == DVec3::ZERO {
            continue;
        }
        out.push(SketchOverlay {
            id: ids::axis_sketch(*fid),
            origin: ax.origin,
            x_dir: dir,
            y_dir: dir.any_orthonormal_vector(),
            entities: vec![SketchEntity { id: 0, geom: SketchGeom::Line { a: DVec2::new(-len, 0.0), b: DVec2::new(len, 0.0) }, style: SketchStyle::Construction }],
            dimensions: vec![],
            visible: feature_visible(inp, *fid),
            active: false,
            decor: Default::default(),
        });
    }
}
