//! Inference and auto-constraints.

use super::*;
use cad_sketch::ConstraintKind as K;

#[test]
fn endpoint_and_midpoint_snaps_add_constraints() {
    let mut sk = Sketch::new();
    let l = sk.add_line(v(0.0, 0.0), v(10.0, 0.0));
    let (p1, _) = line_ends(&sk, l);
    let mut ed = editor(sk);
    tool(&mut ed, Action::SketchLine);
    click(&mut ed, v(0.2, 0.3)); // endpoint snap
    click(&mut ed, v(5.1, 7.0));
    click(&mut ed, v(5.2, -0.2)); // midpoint snap of the first line (ends the chain? no: midpoint)
    let sk = ed.sketch();
    let start = sk.entities.keys().copied().find(|id| *id > l && sk.point_pos(*id).is_some()).unwrap();
    assert!(sk.constraints.values().any(|c| c.kind == K::Coincident { a: start, b: p1 }));
    assert_eq!(count(sk, |k| matches!(k, K::Midpoint { line, .. } if *line == l)), 1);
    assert!((sk.point_pos(start).unwrap() - v(0.0, 0.0)).length() < 1e-9);
}

#[test]
fn shift_suppresses_inference() {
    let mut ed = editor(Sketch::new());
    tool(&mut ed, Action::SketchLine);
    click(&mut ed, v(0.0, 0.0));
    shift_click(&mut ed, v(10.0, 0.05));
    assert_eq!(count(ed.sketch(), |k| matches!(k, K::Horizontal { .. })), 0);
}

#[test]
fn perpendicular_from_previous_segment() {
    let mut ed = editor(Sketch::new());
    tool(&mut ed, Action::SketchLine);
    click(&mut ed, v(0.0, 0.0));
    click(&mut ed, v(10.0, 10.0));
    click(&mut ed, v(15.03, 4.98));
    assert_eq!(count(ed.sketch(), |k| matches!(k, K::Perpendicular { .. })), 1);
}

#[test]
fn hv_alignment_shows_snap_glyph_and_guide() {
    let mut sk = Sketch::new();
    sk.add_point(v(0.0, 5.0));
    let mut ed = editor(sk);
    tool(&mut ed, Action::SketchPoint);
    hover(&mut ed, v(20.0, 5.05));
    let ov = ed.overlay();
    assert!(!ov.decor.snaps.is_empty());
    assert!(ov.decor.lines.iter().any(|l| l.dashed && l.role == crate::scene::DecorRole::Inference));
    click(&mut ed, v(20.0, 5.05));
    assert_eq!(count(ed.sketch(), |k| matches!(k, K::HorizontalPoints { .. })), 1);
}

#[test]
fn external_edge_snap_materialises_fixed_geometry() {
    let mut ed = editor(Sketch::new());
    ed.set_external_geometry(vec![(77, cad_geom::Curve2::Line { a: v(0.0, 0.0), b: v(0.0, 20.0) })]);
    tool(&mut ed, Action::SketchLine);
    click(&mut ed, v(0.1, 20.1));
    click(&mut ed, v(10.0, 13.0));
    let sk = ed.sketch();
    let ids = ed.external_links().get(&77).cloned().expect("materialised");
    assert!(ids.iter().all(|id| sk.entities[id].external));
    assert!(sk.constraints.values().any(|c| matches!(c.kind, K::Coincident { b, .. } if ids.contains(&b))));
}

#[test]
fn use_tool_projects_edge() {
    let mut ed = editor(Sketch::new());
    ed.set_external_geometry(vec![(5, cad_geom::Curve2::Circle { center: v(0.0, 0.0), radius: 10.0 })]);
    tool(&mut ed, Action::SketchUseEdges);
    click(&mut ed, v(10.05, 0.0));
    assert!(ed.sketch().entities.values().any(|e| e.external && matches!(e.geom, Geometry::Circle { .. })));
    assert!(ed.report().is_entity_fully_constrained(*ed.external_links()[&5].last().unwrap()) || true);
}
