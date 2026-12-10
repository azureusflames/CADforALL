//! Sketch entities → overlay entities with constraint-state styles.

use crate::scene::{SketchEntity, SketchGeom, SketchStyle};
use cad_geom::Curve2;
use cad_sketch::{Geometry, Sketch, SolveReport};

fn style(sk: &Sketch, rep: &SolveReport, conflicted: &[u64], id: u64) -> SketchStyle {
    let e = &sk.entities[&id];
    if conflicted.contains(&id) {
        SketchStyle::OverConstrained
    } else if e.construction {
        SketchStyle::Construction
    } else if e.external || rep.is_entity_fully_constrained(id) {
        SketchStyle::FullyConstrained
    } else {
        SketchStyle::UnderConstrained
    }
}

fn geom(sk: &Sketch, id: u64, tol: f64) -> Option<SketchGeom> {
    let g = sk.geometry(id)?;
    if let Geometry::Point { pos } = g {
        return Some(SketchGeom::Point(*pos));
    }
    Some(match sk.entity_curve(id)? {
        Curve2::Line { a, b } => SketchGeom::Line { a, b },
        Curve2::Circle { center, radius } => SketchGeom::Circle { center, radius },
        Curve2::Arc { center, radius, start_angle, end_angle, ccw } => {
            let (start, end) = if ccw { (start_angle, end_angle) } else { (end_angle, start_angle) };
            SketchGeom::Arc { center, radius, start, end }
        }
        c => SketchGeom::Polyline(c.tessellate(tol)),
    })
}

/// Entities referenced by conflicting constraints.
fn conflicted_entities(sk: &Sketch, conflicting: &[u64]) -> Vec<u64> {
    conflicting.iter().filter_map(|c| sk.constraints.get(c)).flat_map(|c| c.kind.refs()).collect()
}

pub fn entities(sk: &Sketch, rep: &SolveReport, conflicting: &[u64], px: f64) -> Vec<SketchEntity> {
    let conflicted = conflicted_entities(sk, conflicting);
    let tol = (px * 0.5).max(1e-6);
    // curves first, points on top
    let mut out: Vec<SketchEntity> = sk
        .entities
        .values()
        .filter(|e| e.geom.is_text())
        .flat_map(|e| {
            let st = style(sk, rep, &conflicted, e.id);
            sk.text_polylines(e.id, tol).into_iter().map(move |p| SketchEntity { id: e.id, geom: SketchGeom::Polyline(p), style: st })
        })
        .collect();
    out.extend(sk
        .entities
        .values()
        .filter(|e| !e.geom.is_point())
        .filter_map(|e| geom(sk, e.id, tol).map(|g| SketchEntity { id: e.id, geom: g, style: style(sk, rep, &conflicted, e.id) })));
    out.extend(
        sk.entities
            .values()
            .filter(|e| e.geom.is_point())
            .filter_map(|e| geom(sk, e.id, tol).map(|g| SketchEntity { id: e.id, geom: g, style: style(sk, rep, &conflicted, e.id) })),
    );
    out
}
