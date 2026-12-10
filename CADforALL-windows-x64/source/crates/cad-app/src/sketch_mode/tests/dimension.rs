//! Dimension tool and value editing.

use super::*;
use cad_sketch::ConstraintKind as K;

fn dims(sk: &Sketch) -> Vec<&cad_sketch::Constraint> {
    sk.constraints.values().filter(|c| c.dimension.is_some()).collect()
}

#[test]
fn line_length_then_typed_value() {
    let mut sk = Sketch::new();
    let l = sk.add_line(v(0.0, 0.0), v(10.0, 0.0));
    let mut ed = editor(sk);
    tool(&mut ed, Action::Dimension);
    click(&mut ed, v(5.0, 0.0));
    let ev = click(&mut ed, v(5.0, 3.0));
    assert!(ev.iter().any(|e| matches!(e, SketchEvent::RequestDimensionEdit { .. })), "{ev:?}");
    assert!(ed.wants_keyboard());
    let d = dims(ed.sketch());
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].kind, K::Length { line: l });
    assert!((d[0].dimension.as_ref().unwrap().value - 10.0).abs() < 1e-9);
    typed(&mut ed, "25\n");
    assert!(!ed.wants_keyboard());
    let (a, b) = ed.sketch().line_endpoints(l).unwrap();
    assert!(((b - a).length() - 25.0).abs() < 1e-6);
    let d = dims(ed.sketch())[0].dimension.clone().unwrap();
    assert_eq!(d.expr, "25");
    assert!(d.label.is_some());
}

#[test]
fn backspace_and_bad_input_keep_field_open() {
    let mut sk = Sketch::new();
    sk.add_line(v(0.0, 0.0), v(10.0, 0.0));
    let mut ed = editor(sk);
    tool(&mut ed, Action::Dimension);
    click(&mut ed, v(5.0, 0.0));
    click(&mut ed, v(5.0, 3.0));
    typed(&mut ed, "1+\n");
    assert!(ed.wants_keyboard(), "parse error keeps editing");
    typed(&mut ed, "\u{8}\u{8}12 mm\n");
    assert!(!ed.wants_keyboard());
    assert!((dims(ed.sketch())[0].dimension.as_ref().unwrap().value - 12.0).abs() < 1e-9);
}

#[test]
fn expressions_with_variables() {
    let mut sk = Sketch::new();
    sk.add_line(v(0.0, 0.0), v(10.0, 0.0));
    let mut ed = editor(sk);
    tool(&mut ed, Action::Dimension);
    click(&mut ed, v(5.0, 0.0));
    click(&mut ed, v(5.0, 3.0));
    typed(&mut ed, "#w/2\n");
    let d = dims(ed.sketch())[0].dimension.clone().unwrap();
    assert_eq!(d.expr, "#w/2");
    assert!((d.value - 10.0).abs() < 1e-9, "unknown variable: value kept");
    let c = dims(ed.sketch())[0].id;
    let mut vars = std::collections::BTreeMap::new();
    vars.insert("w".to_string(), cad_expr::Quantity { value: 40.0, dim: cad_expr::Dim::LENGTH });
    ed.set_variables(vars);
    ed.set_dimension_expr(c, "#w/2").unwrap();
    assert!((dims(ed.sketch())[0].dimension.as_ref().unwrap().value - 20.0).abs() < 1e-9);
}

#[test]
fn kinds_for_entity_pairs() {
    let mut sk = Sketch::new();
    let p = sk.add_point(v(0.0, 20.0));
    let q = sk.add_point(v(10.0, 30.0));
    let l1 = sk.add_line(v(0.0, 0.0), v(10.0, 0.0));
    let l2 = sk.add_line(v(30.0, 0.0), v(40.0, 10.0));
    let c = sk.add_circle(v(60.0, 0.0), 5.0);
    let a = sk.add_arc(v(80.0, 0.0), v(85.0, 0.0), v(80.0, 5.0), true);
    let mut ed = editor(sk);
    tool(&mut ed, Action::Dimension);
    let place = |ed: &mut SketchEditor, picks: &[DVec2], at: DVec2| {
        tool(ed, Action::Dimension);
        for p in picks {
            click(ed, *p);
        }
        click(ed, at);
        ed.handle_action(Action::Escape); // close the inline field
        let last = ed.sketch().constraints.values().filter(|c| c.dimension.is_some()).max_by_key(|c| c.id).unwrap();
        last.kind.clone()
    };
    assert_eq!(place(&mut ed, &[v(0.0, 20.0), v(10.0, 30.0)], v(5.0, 40.0)), K::HorizontalDistance { a: p, b: q });
    assert_eq!(place(&mut ed, &[v(0.0, 20.0), v(10.0, 30.0)], v(20.0, 25.0)), K::VerticalDistance { a: p, b: q });
    assert_eq!(place(&mut ed, &[v(0.0, 20.0), v(10.0, 30.0)], v(-2.0, 33.0)), K::Distance { a: p, b: q });
    assert_eq!(place(&mut ed, &[v(5.0, 0.0), v(35.0, 5.0)], v(20.0, 3.0)).clone(), K::Angle { a: l1, b: l2, supplementary: true });
    assert_eq!(place(&mut ed, &[v(5.0, 0.0), v(35.0, 5.0)], v(40.0, 3.0)), K::Angle { a: l1, b: l2, supplementary: false });
    assert_eq!(place(&mut ed, &[v(5.0, 0.0), v(0.0, 20.0)], v(-5.0, 10.0)), K::Distance { a: p, b: l1 });
    assert_eq!(place(&mut ed, &[v(65.0, 0.0)], v(70.0, 8.0)), K::Diameter { curve: c });
    let arc_pt = v(80.0, 0.0) + DVec2::from_angle(0.7) * 5.0;
    assert_eq!(place(&mut ed, &[arc_pt], v(90.0, 8.0)), K::Radius { curve: a });
}

#[test]
fn redundant_dimension_becomes_driven() {
    let mut sk = Sketch::new();
    let l = sk.add_line(v(0.0, 0.0), v(10.0, 0.0));
    sk.add_dimension(K::Length { line: l }, 10.0);
    let mut ed = editor(sk);
    tool(&mut ed, Action::Dimension);
    click(&mut ed, v(5.0, 0.0));
    click(&mut ed, v(5.0, -4.0));
    let d: Vec<_> = dims(ed.sketch()).into_iter().cloned().collect();
    assert_eq!(d.len(), 2);
    assert!(d[1].is_driven());
    assert!(!ed.wants_keyboard());
    let ov = ed.overlay();
    assert!(ov.dimensions.iter().any(|x| x.text.starts_with('(') && x.text.ends_with(')')));
}

#[test]
fn double_click_dimension_edits_it() {
    let mut sk = Sketch::new();
    let l = sk.add_line(v(0.0, 0.0), v(10.0, 0.0));
    let c = sk.add_dimension(K::Length { line: l }, 10.0);
    if let Some(d) = sk.constraints.get_mut(&c).and_then(|c| c.dimension.as_mut()) {
        d.label = Some(v(5.0, 5.0));
    }
    let mut ed = editor(sk);
    let ev = double_click(&mut ed, v(5.0, 5.0));
    assert!(ev.contains(&SketchEvent::RequestDimensionEdit { constraint: c }), "{ev:?}");
    typed(&mut ed, "4\n");
    let (a, b) = ed.sketch().line_endpoints(l).unwrap();
    assert!(((b - a).length() - 4.0).abs() < 1e-6);
    // dragging the text moves its label
    drag(&mut ed, v(5.0, 5.0), v(6.0, 9.0));
    assert_eq!(ed.sketch().constraints[&c].dimension.as_ref().unwrap().label, Some(v(6.0, 9.0)));
}
