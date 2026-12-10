//! Direct face edits and variable fillets as history features (ADR-026):
//! regenerate, survive parameter edits, round-trip through the file format.

use cad_model::feature::*;
use cad_model::*;

fn e(s: &str) -> Expr {
    Expr::new(s)
}

fn prim(shape: PrimitiveShape) -> FeatureKind {
    FeatureKind::Primitive(PrimitiveFeature { shape, plane: PlaneRef::Top, op: BodyOp { kind: OpKind::New, targets: vec![] } })
}

#[test]
fn face_edits_in_history() {
    let mut s = Session::default();
    let st = s.doc.studios[0].id;
    let bx = s.add_feature(st, prim(PrimitiveShape::Box { x: e("20 mm"), y: e("20 mm"), z: e("10 mm") }), None).unwrap();
    let body = BodyId(bx.0);
    let top = FaceRef { body, tag: cad_core::FaceTag::new(bx.0, cad_core::Role::Primitive, 5, 0) };
    let side = FaceRef { body, tag: cad_core::FaceTag::new(bx.0, cad_core::Role::Primitive, 1, 0) };
    let off = s
        .add_feature(st, FeatureKind::FaceEdit(FaceEditFeature { faces: vec![top], op: FaceEditOp::Offset { distance: e("5 mm") } }), None)
        .unwrap();
    let vol = |s: &Session| s.result(st).unwrap().body(body).unwrap().solid.volume();
    assert!((vol(&s) - 6000.0).abs() < 1e-6, "{}", vol(&s));
    let draft = FaceEditOp::Draft { neutral: PlaneRef::Top, angle: e("5 deg"), flip: false };
    s.add_feature(st, FeatureKind::FaceEdit(FaceEditFeature { faces: vec![side], op: draft }), None).unwrap();
    let v2 = vol(&s);
    let want = 6000.0 - 0.5 * 15.0 * 15.0 * 5f64.to_radians().tan() * 20.0;
    assert!((v2 - want).abs() < 1e-6, "{v2} vs {want}");
    // Edit the offset: downstream draft still applies (tags stable).
    s.update_feature(st, off, FeatureKind::FaceEdit(FaceEditFeature { faces: vec![top], op: FaceEditOp::Offset { distance: e("2 mm") } }));
    let want = 4800.0 - 0.5 * 12.0 * 12.0 * 5f64.to_radians().tan() * 20.0;
    assert!((vol(&s) - want).abs() < 1e-6, "{} vs {want}", vol(&s));
    assert!(s.result(st).unwrap().errors.is_empty(), "{:?}", s.result(st).unwrap().errors);
    // File round trip.
    let json = serde_json::to_string(&s.doc).unwrap();
    let back: Document = serde_json::from_str(&json).unwrap();
    assert_eq!(back.studios[0].features, s.doc.studios[0].features);
}

#[test]
fn variable_fillet_feature() {
    let mut s = Session::default();
    let st = s.doc.studios[0].id;
    let bx = s.add_feature(st, prim(PrimitiveShape::Box { x: e("20 mm"), y: e("20 mm"), z: e("20 mm") }), None).unwrap();
    let body = BodyId(bx.0);
    let solid = s.result(st).unwrap().body(body).unwrap().solid.clone();
    let edges: Vec<EdgeRef> = solid.edges.iter().map(|x| EdgeRef { body, tag: x.tag }).collect();
    let mut f = FilletFeature::new(edges, e("2 mm"));
    s.add_feature(st, FeatureKind::Fillet(f.clone()), None).unwrap();
    let v_const = s.result(st).unwrap().body(body).unwrap().solid.volume();
    let r: f64 = 2.0;
    let x = 20.0 - 2.0 * r;
    let want = x * x * x + 6.0 * 2.0 * r * x * x / 2.0 * 2.0 / 2.0 + std::f64::consts::PI * r * r * 3.0 * x + 4.0 / 3.0 * std::f64::consts::PI * r * r * r;
    assert!((v_const - want).abs() / want < 2e-3, "{v_const} vs {want}");
    f.radius_points = vec![RadiusPoint { u: 0.0, radius: e("1 mm") }, RadiusPoint { u: 1.0, radius: e("3 mm") }];
    let id = s.doc.studios[0].features.last().unwrap().id;
    s.update_feature(st, id, FeatureKind::Fillet(f));
    assert!(s.result(st).unwrap().errors.is_empty(), "{:?}", s.result(st).unwrap().errors);
}
