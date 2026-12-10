//! Solved sketches → [`SketchOverlay`]s (sketches not being edited).

use super::{feature_visible, SceneInputs};
use crate::scene::{SketchEntity, SketchGeom, SketchOverlay, SketchStyle};
use cad_core::{DVec2, Plane};
use cad_geom::Curve2;
use cad_sketch::{Geometry, Sketch};
use std::collections::HashSet;

pub fn sketches(inp: &SceneInputs, out: &mut Vec<SketchOverlay>) {
    for (fid, sk) in &inp.base.sketches {
        if inp.editing_sketch == Some(*fid) {
            continue;
        }
        let mut o = overlay(fid.0, &sk.plane, &sk.sketch, sk.fully_constrained);
        o.visible = feature_visible(inp, *fid);
        out.push(o);
    }
}

/// Convert a sketch to an overlay. Points are shown only when standalone.
pub fn overlay(id: u64, plane: &Plane, sk: &Sketch, fully: bool) -> SketchOverlay {
    let used: HashSet<u64> = sk.entities.values().flat_map(|e| e.geom.point_refs()).collect();
    let mut entities = Vec::new();
    for e in sk.entities.values() {
        let style = if e.construction {
            SketchStyle::Construction
        } else if fully {
            SketchStyle::FullyConstrained
        } else {
            SketchStyle::UnderConstrained
        };
        if e.geom.is_text() {
            // one closed polyline per glyph contour (ADR-031)
            let tol = (sk.characteristic_size() * 1e-3).max(1e-3);
            entities.extend(sk.text_polylines(e.id, tol).into_iter().map(|p| SketchEntity { id: e.id, geom: SketchGeom::Polyline(p), style }));
            continue;
        }
        let geom = match &e.geom {
            Geometry::Point { pos } if !used.contains(&e.id) => Some(SketchGeom::Point(*pos)),
            Geometry::Point { .. } => None,
            _ => sk.entity_curve(e.id).map(|c| curve_geom(&c, sk.characteristic_size())),
        };
        if let Some(geom) = geom {
            entities.push(SketchEntity { id: e.id, geom, style });
        }
    }
    SketchOverlay { id, origin: plane.origin, x_dir: plane.x_dir, y_dir: plane.y_dir, entities, dimensions: vec![], visible: true, active: false, decor: Default::default() }
}

/// Map a 2D curve to overlay geometry (exact for lines/circles/arcs).
pub fn curve_geom(c: &Curve2, size: f64) -> SketchGeom {
    match c {
        Curve2::Line { a, b } => SketchGeom::Line { a: *a, b: *b },
        Curve2::Circle { center, radius } => SketchGeom::Circle { center: *center, radius: *radius },
        Curve2::Arc { center, radius, start_angle, end_angle, ccw } => {
            let (start, end) = if *ccw { (*start_angle, *end_angle) } else { (*end_angle, *start_angle) };
            SketchGeom::Arc { center: *center, radius: *radius, start, end }
        }
        other => SketchGeom::Polyline(other.tessellate((size * 1e-3).max(1e-4))),
    }
}

/// Plane-local polyline of an overlay entity (helper for exports / tests).
pub fn entity_points(g: &SketchGeom) -> Vec<DVec2> {
    g.polyline()
}
