//! StandardPart and Fit features; standard parts in assemblies.

use cad_geom::Surface;
use cad_model::feature::*;
use cad_model::*;

fn studio(s: &Session) -> ItemId {
    s.doc.studios[0].id
}

fn add(s: &mut Session, kind: FeatureKind) -> FeatureId {
    let st = studio(s);
    let id = s.add_feature(st, kind, None).unwrap();
    let res = s.result(st).unwrap();
    assert!(res.errors.is_empty(), "{:?}", res.errors);
    id
}

fn prim(shape: PrimitiveShape, op: OpKind) -> FeatureKind {
    FeatureKind::Primitive(PrimitiveFeature { shape, plane: PlaneRef::Top, op: BodyOp::new(op) })
}

/// 40×40×10 plate on Top with a Ø`d` through hole at the origin.
fn plate_with_hole(s: &mut Session, d: f64) -> FaceRef {
    add(s, prim(PrimitiveShape::Box { x: "40 mm".into(), y: "40 mm".into(), z: "10 mm".into() }, OpKind::New));
    add(s, prim(PrimitiveShape::Cylinder { radius: Expr::new(format!("{} mm", d / 2.0)), height: "10 mm".into() }, OpKind::Remove));
    cyl_face(s, 0)
}

/// The cylindrical face of body index `bi`.
fn cyl_face(s: &Session, bi: usize) -> FaceRef {
    let b = &s.result(studio(s)).unwrap().bodies[bi];
    let f = b.solid.faces.iter().find(|f| matches!(f.surface, Surface::Cylinder { .. })).unwrap();
    FaceRef { body: b.id, tag: f.tag }
}

fn radius(s: &Session, f: &FaceRef) -> f64 {
    let b = s.result(studio(s)).unwrap().body(f.body).unwrap();
    match &b.solid.face(f.tag).unwrap().surface {
        Surface::Cylinder { radius, .. } => *radius,
        _ => panic!(),
    }
}

#[test]
fn standard_part_regenerates_with_cosmetic_thread() {
    let mut s = Session::default();
    let id = add(&mut s, FeatureKind::StandardPart(StandardPartFeature::default()));
    let st = studio(&s);
    let res = s.result(st).unwrap();
    assert_eq!(res.bodies.len(), 1);
    let bb = res.bodies[0].solid.bbox();
    assert!((bb.max.z - 6.0).abs() < 1e-6 && (bb.min.z + 16.0).abs() < 1e-6, "{bb:?}");
    assert!(cad_kernel::is_watertight(&res.bodies[0].solid.mesh));
    assert_eq!(res.cosmetic_threads.len(), 1);
    assert!(res.cosmetic_threads[0].label.starts_with("M6x1"));
    // Edit: M10 × 30 → bigger.
    let f = StandardPartFeature { size: "M10".into(), length: "30 mm".into(), ..Default::default() };
    assert!(s.update_feature(st, id, FeatureKind::StandardPart(f.clone())));
    let bb = s.result(st).unwrap().bodies[0].solid.bbox();
    assert!((bb.max.z - 10.0).abs() < 1e-6 && (bb.min.z + 30.0).abs() < 1e-6);
    // Unknown size → feature error, partial JSON → defaults.
    let bad = StandardPartFeature { size: "M7".into(), ..Default::default() };
    s.update_feature(st, id, FeatureKind::StandardPart(bad));
    assert!(s.result(st).unwrap().errors.get(&id).is_some_and(|e| e.contains("M7")));
    let k: FeatureKind = serde_json::from_str(r#"{"StandardPart": {"part": "HexNut", "size": "M8"}}"#).unwrap();
    let FeatureKind::StandardPart(n) = &k else { panic!() };
    assert_eq!(n.part, PartKind::HexNut);
    let back: FeatureKind = serde_json::from_str(&serde_json::to_string(&FeatureKind::StandardPart(f.clone())).unwrap()).unwrap();
    assert_eq!(back, FeatureKind::StandardPart(f));
}

#[test]
fn standard_part_seats_in_a_hole() {
    let mut s = Session::default();
    let hole = plate_with_hole(&mut s, 6.6);
    let f = StandardPartFeature { hole: Some(hole), length: "20 mm".into(), ..Default::default() };
    add(&mut s, FeatureKind::StandardPart(f));
    let res = s.result(studio(&s)).unwrap();
    assert_eq!(res.bodies.len(), 2);
    let bb = res.bodies[1].solid.bbox();
    // Head sits on the top face (z = 10), shank goes down to z = −10.
    assert!((bb.max.z - 16.0).abs() < 1e-6 && (bb.min.z + 10.0).abs() < 1e-6, "{bb:?}");
    assert!(bb.center().x.abs() < 0.01 && bb.center().y.abs() < 0.01, "{bb:?}");
}

#[test]
fn fit_offsets_hole_and_pin() {
    let mut s = Session::default();
    let hole = plate_with_hole(&mut s, 10.0);
    // Pin Ø10 as a separate body next to the plate.
    add(&mut s, FeatureKind::StandardPart(StandardPartFeature {
        part: PartKind::DowelPin,
        size: "10".into(),
        length: "30 mm".into(),
        position: ["40 mm".into(), "0 mm".into()],
        offset: "30 mm".into(),
        ..Default::default()
    }));
    let pin = cyl_face(&s, 1);
    let st = studio(&s);
    let v_plate = s.result(st).unwrap().bodies[0].solid.volume();
    let fit = FitFeature { hole_faces: vec![hole], shaft_faces: vec![pin], ..FitFeature::default() };
    let id = add(&mut s, FeatureKind::Fit(fit.clone()));
    assert!((radius(&s, &hole) - 5.15).abs() < 1e-9);
    assert!((radius(&s, &pin) - 5.0).abs() < 1e-9);
    let dv = v_plate - s.result(st).unwrap().bodies[0].solid.volume();
    let exact = std::f64::consts::PI * (5.15f64.powi(2) - 25.0) * 10.0;
    assert!((dv - exact).abs() / exact < 0.01, "{dv} {exact}");
    // Split.
    s.update_feature(st, id, FeatureKind::Fit(FitFeature { side: FitSide::Split, ..fit.clone() }));
    assert!((radius(&s, &hole) - 5.075).abs() < 1e-9 && (radius(&s, &pin) - 4.925).abs() < 1e-9);
    // ISO H7/g6 at Ø10: hole mid +0.0075, shaft mid −0.0095 (diameters).
    s.update_feature(st, id, FeatureKind::Fit(FitFeature { preset: FitPreset::Iso(IsoFit::H7g6), side: FitSide::Split, ..fit.clone() }));
    assert!((radius(&s, &hole) - 5.00375).abs() < 1e-9, "{}", radius(&s, &hole));
    assert!((radius(&s, &pin) - 4.99525).abs() < 1e-9);
    assert!(s.result(st).unwrap().bodies.iter().all(|b| cad_kernel::is_watertight(&b.solid.mesh)));
    // Driven by a variable.
    s.set_variable("gap", "0.3 mm").unwrap();
    s.update_feature(st, id, FeatureKind::Fit(FitFeature { gap: "#gap".into(), preset: FitPreset::Custom, ..fit }));
    assert!((radius(&s, &hole) - 5.3).abs() < 1e-9);
    let back: FeatureKind = serde_json::from_str(&serde_json::to_string(&s.doc.studios[0].feature(id).unwrap().kind).unwrap()).unwrap();
    assert_eq!(&back, &s.doc.studios[0].feature(id).unwrap().kind);
}

#[test]
fn assembly_insert_reuses_library_feature() {
    let mut s = Session::default();
    let asm = s.edit("asm", |d| d.add_assembly("Assembly 1"));
    let part = StandardPartFeature::of(PartKind::HexNut);
    let a = cad_model::parts::insert_into_assembly(&mut s, asm, &part, cad_core::DMat4::IDENTITY).unwrap();
    let b = cad_model::parts::insert_into_assembly(&mut s, asm, &part, cad_core::DMat4::from_translation(cad_core::DVec3::X * 20.0)).unwrap();
    assert_eq!(a.feature, b.feature);
    assert_eq!(a.studio, b.studio);
    let res = s.result(a.studio).unwrap();
    assert!(res.body(BodyId(a.feature.0)).is_some());
    let asm = &s.doc.assemblies[0].assembly;
    assert_eq!(asm.instances.len(), 2);
    assert_eq!(asm.mate_connectors.len(), 2);
    assert!(matches!(&asm.instances[0].part, cad_assembly::PartRef::Part(p) if *p == format!("{}/{}", a.studio.0, a.feature.0)));
    let bad = StandardPartFeature { size: "M99".into(), ..part };
    let aid = s.doc.assemblies[0].id;
    assert!(cad_model::parts::insert_into_assembly(&mut s, aid, &bad, cad_core::DMat4::IDENTITY).is_err());
}
