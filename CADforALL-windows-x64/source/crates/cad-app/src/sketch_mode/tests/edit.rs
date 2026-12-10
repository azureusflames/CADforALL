//! Modify tools, constraint buttons, selection, drag, undo.

use super::*;
use cad_sketch::ConstraintKind as K;

#[test]
fn trim_removes_clicked_piece() {
    let mut sk = Sketch::new();
    let a = sk.add_line(v(0.0, 0.0), v(10.0, 0.0));
    sk.add_line(v(5.0, -5.0), v(5.0, 5.0));
    let mut ed = editor(sk);
    tool(&mut ed, Action::SketchTrim);
    hover(&mut ed, v(8.0, 0.0));
    assert!(!ed.overlay().decor.lines.is_empty(), "trim preview");
    click(&mut ed, v(8.0, 0.0));
    let sk = ed.sketch();
    let (p, q) = sk.line_endpoints(a).unwrap();
    assert!((p.x.max(q.x) - 5.0).abs() < 1e-6, "{p:?} {q:?}");
}

#[test]
fn split_and_extend() {
    let mut sk = Sketch::new();
    sk.add_line(v(0.0, 0.0), v(10.0, 0.0));
    sk.add_line(v(20.0, -5.0), v(20.0, 5.0));
    let mut ed = editor(sk);
    tool(&mut ed, Action::SketchExtend);
    click(&mut ed, v(9.0, 0.0));
    let l = lines(ed.sketch())[0];
    let (p, q) = ed.sketch().line_endpoints(l).unwrap();
    assert!((p.x.max(q.x) - 20.0).abs() < 1e-6);
    tool(&mut ed, Action::SketchSplit);
    click(&mut ed, v(4.0, 0.0));
    assert_eq!(lines(ed.sketch()).len(), 3);
}

#[test]
fn fillet_chamfer_offset_mirror_pattern() {
    let mut ed = editor(Sketch::new());
    tool(&mut ed, Action::SketchRectangle);
    click(&mut ed, v(0.0, 0.0));
    click(&mut ed, v(20.0, 10.0));
    tool(&mut ed, Action::SketchFillet);
    click(&mut ed, v(20.0, 10.0));
    assert!(ed.sketch().entities.values().any(|e| matches!(e.geom, Geometry::Arc { .. })));
    tool(&mut ed, Action::SketchChamfer);
    let before = lines(ed.sketch()).len();
    click(&mut ed, v(0.0, 0.0));
    assert_eq!(lines(ed.sketch()).len(), before + 1);
    tool(&mut ed, Action::SketchOffset);
    let n = ed.sketch().entities.len();
    click(&mut ed, v(10.0, 0.0));
    click(&mut ed, v(10.0, 2.0)); // inside, 2 mm
    assert!(ed.sketch().entities.len() > n);
    // mirror a free line about a line
    let mut sk = Sketch::new();
    let axis = sk.add_line(v(0.0, -10.0), v(0.0, 10.0));
    sk.add_line(v(2.0, 0.0), v(5.0, 3.0));
    let mut ed = editor(sk);
    tool(&mut ed, Action::SketchMirror);
    click(&mut ed, v(0.0, 5.0));
    click(&mut ed, v(3.5, 1.5));
    assert_eq!(lines(ed.sketch()).len(), 3);
    assert!(count(ed.sketch(), |k| matches!(k, K::Symmetric { axis: x, .. } if *x == axis)) >= 2);
    // linear pattern of the selection
    click(&mut ed, v(5.0, 5.0)); // nothing there
    ed.handle_action(Action::Escape);
    ed.handle_action(Action::Escape);
    click(&mut ed, v(4.5, 2.5));
    tool(&mut ed, Action::SketchLinearPattern);
    assert!(ed.handle_action(Action::Confirm));
    assert_eq!(lines(ed.sketch()).len(), 5, "3 instances by default");
}

#[test]
fn constraint_buttons_on_selection() {
    let mut sk = Sketch::new();
    let a = sk.add_line(v(0.0, 0.0), v(10.0, 1.0));
    let b = sk.add_line(v(0.0, 5.0), v(10.0, 7.0));
    let mut ed = editor(sk);
    click(&mut ed, v(5.0, 0.5));
    click(&mut ed, v(5.0, 6.0));
    assert_eq!(ed.selection().0, &[a, b]);
    ed.handle_action(Action::ConstrainParallel);
    assert_eq!(count(ed.sketch(), |k| *k == K::Parallel { a, b }), 1);
    assert!(ed.selection().0.is_empty());
    click(&mut ed, v(5.0, 0.5));
    ed.handle_action(Action::ConstrainHorizontal);
    let sk = ed.sketch();
    for l in [a, b] {
        let (p, q) = sk.line_endpoints(l).unwrap();
        assert!((p.y - q.y).abs() < 1e-8);
    }
    // invalid selection reports a status, adds nothing
    let n = ed.sketch().constraints.len();
    ed.handle_action(Action::ConstrainTangent);
    assert_eq!(ed.sketch().constraints.len(), n);
    assert!(ed.take_events().iter().any(|e| matches!(e, SketchEvent::Status(s) if s.contains("Tangent"))));
}

#[test]
fn glyph_select_and_delete_constraint() {
    let mut sk = Sketch::new();
    let l = sk.add_line(v(0.0, 0.0), v(10.0, 0.0));
    let h = sk.add_constraint(K::Horizontal { line: l });
    let mut ed = editor(sk);
    let g = ed.overlay().decor.glyphs[0];
    assert_eq!(g.id, h);
    hover(&mut ed, g.pos);
    assert!(ed.overlay().decor.related.contains(&l), "hovering a glyph highlights its entities");
    click(&mut ed, g.pos);
    assert_eq!(ed.selection().1, &[h]);
    ed.handle_action(Action::Delete);
    assert!(ed.sketch().constraints.is_empty());
    assert!(ed.sketch().entities.contains_key(&l));
}

#[test]
fn drag_point_keeps_constraints_and_undo() {
    let mut sk = Sketch::new();
    let l = sk.add_line(v(0.0, 0.0), v(10.0, 0.0));
    sk.add_constraint(K::Horizontal { line: l });
    let (_, p2) = line_ends(&sk, l);
    let mut ed = editor(sk);
    let ev = drag(&mut ed, v(10.0, 0.0), v(12.0, 3.0));
    assert!(ev.contains(&SketchEvent::Changed));
    let (a, b) = ed.sketch().line_endpoints(l).unwrap();
    assert!((a.y - b.y).abs() < 1e-8, "still horizontal");
    assert!((ed.sketch().point_pos(p2).unwrap().x - 12.0).abs() < 1e-3);
    assert!(ed.handle_action(Action::Undo));
    assert!((ed.sketch().point_pos(p2).unwrap() - v(10.0, 0.0)).length() < 1e-9);
    assert!(ed.handle_action(Action::Redo));
}

#[test]
fn box_select_window_and_crossing() {
    let mut sk = Sketch::new();
    let a = sk.add_line(v(0.0, 0.0), v(10.0, 0.0));
    let b = sk.add_line(v(0.0, 5.0), v(30.0, 5.0));
    let mut ed = editor(sk);
    drag(&mut ed, v(-1.0, -1.0), v(12.0, 6.0));
    assert_eq!(ed.selection().0, &[a]);
    drag(&mut ed, v(12.0, 6.0), v(-1.0, -1.0));
    assert_eq!(ed.selection().0, &[a, b]);
    ed.handle_action(Action::Delete);
    assert!(lines(ed.sketch()).is_empty());
}
