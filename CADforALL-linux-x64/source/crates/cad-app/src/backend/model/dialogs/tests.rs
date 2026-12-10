use super::*;
use crate::backend::model::demo_model;
use cad_model::feature::*;
use cad_model::{Expr, PlaneRef, RegionRef};

fn ctx(s: &cad_model::Session) -> (cad_model::regen::RegenState, cad_model::PartStudio) {
    let st = &s.doc.studios[0];
    (s.result(st.id).unwrap().clone(), st.clone())
}

#[test]
fn every_demo_feature_roundtrips_through_its_dialog() {
    let s = demo_model::build();
    let (state, studio) = ctx(&s);
    for f in &studio.features {
        let c = ConvCtx { state: &state, studio: &studio, editing: Some(f.id) };
        let Some(b) = for_feature(&f.kind, &c) else {
            assert!(matches!(f.kind, FeatureKind::Sketch(_)));
            continue;
        };
        assert_eq!(b.dialog.kind, kind_of(&f.kind).unwrap());
        let back = to_kind(&b.dialog, &b.refs, &c).unwrap();
        assert_eq!(back, f.kind, "{}", f.name);
    }
}

#[test]
fn other_kinds_roundtrip() {
    let s = demo_model::build();
    let (state, studio) = ctx(&s);
    let c = ConvCtx { state: &state, studio: &studio, editing: None };
    let e = Expr::new;
    let body = state.bodies[0].id;
    let kinds = vec![
        FeatureKind::Primitive(PrimitiveFeature { shape: PrimitiveShape::Cone { r1: e("5 mm"), r2: e("2 mm"), height: e("#width / 3") }, plane: PlaneRef::Front, op: BodyOp::new(OpKind::Add) }),
        FeatureKind::Plane(PlaneFeature { def: PlaneDef::Offset { base: PlaneRef::Top, distance: e("12 mm") }, flip: true }),
        FeatureKind::Mirror(MirrorFeature { bodies: vec![body], plane: PlaneRef::Right, merge: false }),
        FeatureKind::Split(SplitFeature { bodies: vec![body], plane: PlaneRef::Front, keep_both: true }),
        FeatureKind::CircularPattern(CircularPatternFeature { bodies: vec![body], axis: cad_model::AxisRef::Z, count: e("6"), angle: e("360 deg"), flip: false, merge: true }),
        FeatureKind::LinearPattern(LinearPatternFeature { bodies: vec![body], direction: cad_model::AxisRef::X, count: e("3"), spacing: e("70 mm"), flip: false, second: Some((cad_model::AxisRef::Y, e("2"), e("50 mm"))), merge: false }),
        FeatureKind::Transform(TransformFeature { bodies: vec![body], translate: [e("1 mm"), e("2 mm"), e("3 mm")], rotate: Some((cad_model::AxisRef::Z, e("45 deg"))), copy: true }),
        FeatureKind::DeleteBodies(DeleteBodiesFeature { bodies: vec![body] }),
        FeatureKind::Shell(ShellFeature { faces: vec![], body: Some(body), thickness: e("2 mm"), outward: true }),
        FeatureKind::Revolve(RevolveFeature { regions: vec![RegionRef { sketch: studio.features[0].id, region: state.sketches[&studio.features[0].id].regions[0].id }], axis: cad_model::AxisRef::Y, extent: RevolveExtent::TwoSides(e("10 deg"), e("20 deg")), flip: true, op: BodyOp::new(OpKind::New) }),
    ];
    for k in kinds {
        let b = for_feature(&k, &c).unwrap();
        assert_eq!(to_kind(&b.dialog, &b.refs, &c).unwrap(), k);
    }
}

#[test]
fn chamfer_kinds_and_visibility() {
    let s = demo_model::build();
    let (state, studio) = ctx(&s);
    let c = ConvCtx { state: &state, studio: &studio, editing: None };
    let edge = cad_model::EdgeRef { body: state.bodies[0].id, tag: state.bodies[0].solid.edges[0].tag };
    for kind in [ChamferKind::Equal(Expr::new("1 mm")), ChamferKind::TwoDistances(Expr::new("1 mm"), Expr::new("2 mm")), ChamferKind::DistanceAngle(Expr::new("1 mm"), Expr::new("30 deg"))] {
        let k = FeatureKind::Chamfer(ChamferFeature { edges: vec![edge], kind: kind.clone(), tangent_propagation: false });
        let b = for_feature(&k, &c).unwrap();
        let two = matches!(kind, ChamferKind::TwoDistances(..));
        assert_eq!(b.dialog.field("d2").unwrap().visible, two);
        assert_eq!(to_kind(&b.dialog, &b.refs, &c).unwrap(), k);
    }
}

#[test]
fn extrude_defaults_and_validation() {
    let mut s = cad_model::Session::default();
    let st = s.doc.studios[0].id;
    let mut sk = cad_sketch::Sketch::default();
    sk.add_circle(cad_core::DVec2::ZERO, 5.0);
    s.add_feature(st, FeatureKind::Sketch(SketchFeature { plane: PlaneRef::Top, sketch: sk }), None);
    let (state, studio) = ctx(&s);
    let c = ConvCtx { state: &state, studio: &studio, editing: None };
    let b = for_action(crate::input::Action::Extrude, &[], &c).unwrap();
    assert_eq!(b.refs["profiles"].len(), 1, "single region of the last sketch is preselected");
    assert!(!b.dialog.field("up_to").unwrap().visible);
    let k = to_kind(&b.dialog, &b.refs, &c).unwrap();
    assert!(matches!(k, FeatureKind::Extrude(ExtrudeFeature { end: EndCondition::Blind(ref d), .. }) if d.as_str() == "25 mm"));
    assert!(to_kind(&b.dialog, &FieldRefs::new(), &c).is_err());
    let hole = for_action(crate::input::Action::Hole, &[], &c).unwrap();
    assert_eq!(hole.dialog.kind, "hole");
    assert!(to_kind(&hole.dialog, &hole.refs, &c).is_err(), "no hole locations yet");
}

#[test]
fn every_action_dialog_builds() {
    let s = demo_model::build();
    let (state, studio) = ctx(&s);
    let c = ConvCtx { state: &state, studio: &studio, editing: None };
    for a in crate::input::Action::ALL {
        if let Some(k) = kind_for_action(*a) {
            let b = for_action(*a, &[], &c).unwrap_or_else(|| panic!("{a:?}"));
            assert_eq!(b.dialog.kind, k);
        }
    }
}

#[test]
fn face_edit_and_variable_fillet_roundtrip() {
    use cad_model::feature::{FaceEditFeature, FaceEditOp, RadiusPoint};
    let s = demo_model::build();
    let (state, studio) = ctx(&s);
    let c = ConvCtx { state: &state, studio: &studio, editing: None };
    let e = Expr::new;
    let b0 = &state.bodies[0];
    let face = cad_model::FaceRef { body: b0.id, tag: b0.solid.faces[0].tag };
    let other = cad_model::FaceRef { body: b0.id, tag: b0.solid.faces[1].tag };
    let ops = [
        FaceEditOp::Offset { distance: e("2 mm") },
        FaceEditOp::Move { translate: [e("1 mm"), e("0 mm"), e("3 mm")], rotate: Some((cad_model::AxisRef::Z, e("5 deg"))) },
        FaceEditOp::Delete,
        FaceEditOp::Replace { target: other, offset: e("1 mm") },
        FaceEditOp::Draft { neutral: PlaneRef::Top, angle: e("3 deg"), flip: true },
    ];
    for op in ops {
        let k = FeatureKind::FaceEdit(FaceEditFeature { faces: vec![face], op });
        let b = for_feature(&k, &c).unwrap();
        assert_eq!(to_kind(&b.dialog, &b.refs, &c).unwrap(), k);
    }
    let edge = cad_model::EdgeRef { body: b0.id, tag: b0.solid.edges[0].tag };
    let mut f = FilletFeature::new(vec![edge], e("2 mm"));
    f.radius_points = vec![RadiusPoint { u: 0.0, radius: e("1 mm") }, RadiusPoint { u: 0.5, radius: e("4 mm") }];
    f.smooth = true;
    f.setback = 1.5;
    let k = FeatureKind::Fillet(f);
    let b = for_feature(&k, &c).unwrap();
    assert!(b.dialog.field("points").unwrap().visible);
    assert_eq!(to_kind(&b.dialog, &b.refs, &c).unwrap(), k);
}
