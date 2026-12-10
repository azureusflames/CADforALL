mod common;
use common::*;
use cad_model::feature::*;
use cad_model::*;

fn box_session() -> (Session, ItemId, FeatureId, FeatureId) {
    let mut s = Session::default();
    let st = s.doc.studios[0].id;
    s.set_variable("w", "20 mm").unwrap();
    let sk = s
        .add_feature(st, FeatureKind::Sketch(SketchFeature { plane: PlaneRef::Top, sketch: rect_sketch("#w", 5.0) }), None)
        .unwrap();
    let reg = first_region(&s, st, sk);
    let ex = s.add_feature(st, extrude(vec![reg], "3 mm", OpKind::New), None).unwrap();
    (s, st, sk, ex)
}

#[test]
fn sketch_extrude_box_volume() {
    let (s, st, _, ex) = box_session();
    let res = s.result(st).unwrap();
    assert!(res.errors.is_empty(), "{:?}", res.errors);
    assert_eq!(res.bodies.len(), 1);
    assert_eq!(res.bodies[0].id, BodyId(ex.0));
    assert!((volume(&s, st) - 20.0 * 5.0 * 3.0).abs() < 1e-6, "volume {}", volume(&s, st));
}

#[test]
fn variable_change_regenerates() {
    let (mut s, st, _, _) = box_session();
    s.set_variable("w", "40 mm").unwrap();
    assert!((volume(&s, st) - 40.0 * 5.0 * 3.0).abs() < 1e-6);
}

#[test]
fn undo_redo_and_rollback() {
    let (mut s, st, _, _) = box_session();
    s.set_rollback(st, Some(1));
    assert_eq!(s.result(st).unwrap().bodies.len(), 0);
    s.undo();
    assert_eq!(s.result(st).unwrap().bodies.len(), 1);
    s.redo();
    assert_eq!(s.result(st).unwrap().bodies.len(), 0);
}

#[test]
fn file_round_trip() {
    let (s, st, _, _) = box_session();
    let txt = cad_model::file::to_string(&s.doc).unwrap();
    let doc = cad_model::file::from_str(&txt).unwrap();
    let s2 = Session::new(doc);
    assert!((volume(&s2, st) - volume(&s, st)).abs() < 1e-9);
}

#[test]
fn cut_and_fillet() {
    let (mut s, st, _, ex) = box_session();
    // Cut a 2 mm deep pocket from the top face using a circle sketch on it.
    let body = BodyId(ex.0);
    let res = s.result(st).unwrap();
    let solid = &res.body(body).unwrap().solid;
    let top = cad_kernel::tessellate(solid)
        .face_tags
        .into_iter()
        .find(|t| t.role == cad_core::Role::EndCap)
        .expect("top cap");
    let mut sk = cad_sketch::Sketch::default();
    sk.add_circle(cad_core::DVec2::ZERO, 1.5);
    let skf = s
        .add_feature(st, FeatureKind::Sketch(SketchFeature { plane: PlaneRef::Face(FaceRef { body, tag: top }), sketch: sk }), None)
        .unwrap();
    let reg = first_region(&s, st, skf);
    let mut cut = extrude(vec![reg], "2 mm", OpKind::Remove);
    if let FeatureKind::Extrude(e) = &mut cut {
        e.flip = true;
    }
    s.add_feature(st, cut, None).unwrap();
    let res = s.result(st).unwrap();
    assert!(res.errors.is_empty(), "{:?}", res.errors);
    let expected = 300.0 - std::f64::consts::PI * 1.5 * 1.5 * 2.0;
    assert!((volume(&s, st) - expected).abs() < 0.5, "volume {}", volume(&s, st));
}
