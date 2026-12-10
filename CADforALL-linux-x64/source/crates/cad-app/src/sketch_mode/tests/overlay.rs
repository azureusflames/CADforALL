//! Overlay output.

use super::*;
use crate::scene::{SketchGeom, SketchStyle};
use cad_sketch::ConstraintKind as K;

#[test]
fn styles_reflect_constraint_state() {
    let mut sk = Sketch::new();
    let free = sk.add_line(v(0.0, 0.0), v(10.0, 3.0));
    let fixed = sk.add_line(v(0.0, 10.0), v(10.0, 10.0));
    sk.fix(fixed);
    let cons = sk.add_line(v(0.0, 20.0), v(10.0, 20.0));
    sk.set_construction(cons, true);
    let ed = editor(sk);
    let ov = ed.overlay();
    let style = |id| ov.entities.iter().find(|e| e.id == id).unwrap().style;
    assert_eq!(style(free), SketchStyle::UnderConstrained);
    assert_eq!(style(fixed), SketchStyle::FullyConstrained);
    assert_eq!(style(cons), SketchStyle::Construction);
    assert!(ov.active);
    assert!(ed.status().contains("DOF"));
}

#[test]
fn conflict_is_red_and_listed() {
    let mut sk = Sketch::new();
    let l = sk.add_line(v(0.0, 0.0), v(10.0, 0.0));
    sk.add_dimension(K::Length { line: l }, 10.0);
    sk.add_dimension(K::Length { line: l }, 20.0);
    let ed = editor(sk);
    assert!(ed.status().contains("Over-constrained"), "{}", ed.status());
    assert!(ed.overlay().entities.iter().any(|e| e.id == l && e.style == SketchStyle::OverConstrained));
}

#[test]
fn dimensions_have_arrows_and_ellipse_is_polyline() {
    let mut sk = Sketch::new();
    let l = sk.add_line(v(0.0, 0.0), v(10.0, 0.0));
    sk.add_dimension(K::Length { line: l }, 10.0);
    sk.add_ellipse(v(30.0, 0.0), v(40.0, 0.0), 3.0);
    let ed = editor(sk);
    let ov = ed.overlay();
    assert_eq!(ov.dimensions.len(), 1);
    assert!(ov.dimensions[0].lines.len() >= 7, "2 extension + dim line + 4 arrow strokes");
    assert_eq!(ov.dimensions[0].text, "10 mm");
    assert!(ov.entities.iter().any(|e| matches!(e.geom, SketchGeom::Polyline(_))));
}

#[test]
fn tool_preview_lines() {
    let mut ed = editor(Sketch::new());
    tool(&mut ed, Action::SketchRectangle);
    click(&mut ed, v(0.0, 0.0));
    hover(&mut ed, v(5.0, 5.0));
    assert_eq!(ed.overlay().decor.lines.len(), 4);
}
