//! Drawing tools.

use super::*;
use cad_sketch::ConstraintKind as K;

#[test]
fn line_chain_creates_coincident_points_and_hv() {
    let mut ed = editor(Sketch::new());
    tool(&mut ed, Action::SketchLine);
    click(&mut ed, v(0.0, 0.0));
    let ev = click(&mut ed, v(10.0, 0.03));
    assert!(ev.contains(&SketchEvent::Changed));
    click(&mut ed, v(10.02, 8.0));
    ed.handle_action(Action::Escape);
    let sk = ed.sketch();
    let ls = lines(sk);
    assert_eq!(ls.len(), 2);
    let (_, end1) = line_ends(sk, ls[0]);
    let (start2, _) = line_ends(sk, ls[1]);
    assert_ne!(end1, start2, "segments get their own points");
    assert!(sk.constraints.values().any(|c| c.kind == K::Coincident { a: start2, b: end1 }));
    assert_eq!(count(sk, |k| matches!(k, K::Horizontal { .. })), 1);
    assert_eq!(count(sk, |k| matches!(k, K::Vertical { .. })), 1);
    // solved: exact H/V
    let (a, b) = sk.line_endpoints(ls[0]).unwrap();
    assert!((a.y - b.y).abs() < 1e-9);
    // escape removed nothing else; no dangling point
    assert_eq!(sk.entities.values().filter(|e| e.geom.is_point()).count(), 4);
}

#[test]
fn line_escape_after_first_click_leaves_nothing() {
    let mut ed = editor(Sketch::new());
    tool(&mut ed, Action::SketchLine);
    click(&mut ed, v(1.0, 1.0));
    assert_eq!(ed.sketch().entities.len(), 1);
    ed.handle_action(Action::Escape);
    assert!(ed.sketch().entities.is_empty());
    assert_eq!(ed.active_tool(), ToolKind::Line, "first Esc only ends the chain");
}

#[test]
fn line_closing_onto_start_ends_chain_with_coincidence() {
    let mut ed = editor(Sketch::new());
    tool(&mut ed, Action::SketchLine);
    click(&mut ed, v(0.0, 0.0));
    click(&mut ed, v(10.0, 0.0));
    click(&mut ed, v(10.0, 10.0));
    click(&mut ed, v(0.02, 0.03)); // snaps to the first point
    let sk = ed.sketch();
    assert_eq!(lines(sk).len(), 3);
    let first = sk.entities.keys().next().copied().unwrap();
    let (_, end3) = line_ends(sk, lines(sk)[2]);
    assert!(sk.constraints.values().any(|c| c.kind == K::Coincident { a: end3, b: first }), "{:?}", sk.constraints);
    // chain ended: next click starts a new line
    click(&mut ed, v(20.0, 20.0));
    assert_eq!(lines(ed.sketch()).len(), 3);
}

#[test]
fn double_click_ends_line_chain() {
    let mut ed = editor(Sketch::new());
    tool(&mut ed, Action::SketchLine);
    click(&mut ed, v(0.0, 0.0));
    double_click(&mut ed, v(7.0, 3.0));
    assert_eq!(lines(ed.sketch()).len(), 1);
    click(&mut ed, v(20.0, 20.0));
    assert_eq!(lines(ed.sketch()).len(), 1, "new chain only has a start point");
}

#[test]
fn rectangle_creates_four_lines_with_hv() {
    let mut ed = editor(Sketch::new());
    tool(&mut ed, Action::SketchRectangle);
    click(&mut ed, v(0.0, 0.0));
    click(&mut ed, v(20.0, 10.0));
    let sk = ed.sketch();
    assert_eq!(lines(sk).len(), 4);
    assert_eq!(count(sk, |k| matches!(k, K::Horizontal { .. })), 2);
    assert_eq!(count(sk, |k| matches!(k, K::Vertical { .. })), 2);
}

#[test]
fn center_rectangle_and_circle_and_arc() {
    let mut ed = editor(Sketch::new());
    tool(&mut ed, Action::SketchCenterRectangle);
    click(&mut ed, v(0.0, 0.0));
    click(&mut ed, v(10.0, 6.0));
    assert_eq!(lines(ed.sketch()).iter().filter(|l| !ed.sketch().entities[l].construction).count(), 4);
    tool(&mut ed, Action::SketchCircle);
    click(&mut ed, v(40.0, 0.0));
    click(&mut ed, v(45.0, 0.0));
    let circle = ed.sketch().entities.values().find(|e| matches!(e.geom, Geometry::Circle { .. })).unwrap().id;
    assert!((ed.sketch().circle_of(circle).unwrap().1 - 5.0).abs() < 1e-9);
    tool(&mut ed, Action::SketchArc);
    click(&mut ed, v(60.0, 0.0));
    click(&mut ed, v(70.0, 0.0));
    click(&mut ed, v(65.0, 5.0));
    let arc = ed.sketch().entities.values().find(|e| matches!(e.geom, Geometry::Arc { .. })).unwrap().id;
    let (c, r) = ed.sketch().circle_of(arc).unwrap();
    assert!((c - v(65.0, 0.0)).length() < 1e-6 && (r - 5.0).abs() < 1e-6);
}

#[test]
fn tangent_arc_from_line_end() {
    let mut sk = Sketch::new();
    sk.add_line(v(0.0, 0.0), v(10.0, 0.0));
    let mut ed = editor(sk);
    tool(&mut ed, Action::SketchTangentArc);
    click(&mut ed, v(10.0, 0.0));
    click(&mut ed, v(15.0, 5.0));
    let sk = ed.sketch();
    assert!(sk.entities.values().any(|e| matches!(e.geom, Geometry::Arc { .. })));
    assert_eq!(count(sk, |k| matches!(k, K::Tangent { .. })), 1);
}

#[test]
fn spline_ellipse_polygon_slot_point() {
    let mut ed = editor(Sketch::new());
    tool(&mut ed, Action::SketchSpline);
    click(&mut ed, v(0.0, 0.0));
    click(&mut ed, v(5.0, 3.0));
    double_click(&mut ed, v(10.0, 0.0));
    assert!(ed.sketch().entities.values().any(|e| matches!(&e.geom, Geometry::Spline { points, .. } if points.len() == 3)));
    tool(&mut ed, Action::SketchEllipse);
    click(&mut ed, v(30.0, 30.0));
    click(&mut ed, v(40.0, 30.0));
    click(&mut ed, v(35.0, 34.0));
    assert!(ed.sketch().entities.values().any(|e| matches!(e.geom, Geometry::Ellipse { minor_radius, .. } if (minor_radius - 4.0).abs() < 1e-9)));
    tool(&mut ed, Action::SketchPolygon);
    click(&mut ed, v(-30.0, -30.0));
    click(&mut ed, v(-25.0, -30.0));
    let n_lines = lines(ed.sketch()).len();
    assert_eq!(n_lines, 6);
    tool(&mut ed, Action::SketchSlot);
    click(&mut ed, v(60.0, -30.0));
    click(&mut ed, v(80.0, -30.0));
    click(&mut ed, v(70.0, -27.0));
    assert_eq!(ed.sketch().entities.values().filter(|e| matches!(e.geom, Geometry::Arc { .. })).count(), 2);
    tool(&mut ed, Action::SketchPoint);
    let before = ed.sketch().entities.len();
    click(&mut ed, v(100.0, 100.0));
    assert_eq!(ed.sketch().entities.len(), before + 1);
}

#[test]
fn construction_mode_and_toggle() {
    let mut ed = editor(Sketch::new());
    assert!(ed.handle_action(Action::SketchConstruction)); // mode on
    tool(&mut ed, Action::SketchLine);
    click(&mut ed, v(0.0, 0.0));
    click(&mut ed, v(10.0, 3.0));
    let l = lines(ed.sketch())[0];
    assert!(ed.sketch().entities[&l].construction);
    ed.handle_action(Action::Escape);
    ed.handle_action(Action::Escape);
    click(&mut ed, v(5.0, 1.5)); // select the line
    assert_eq!(ed.selection().0, &[l]);
    ed.handle_action(Action::SketchConstruction);
    assert!(!ed.sketch().entities[&l].construction);
}
