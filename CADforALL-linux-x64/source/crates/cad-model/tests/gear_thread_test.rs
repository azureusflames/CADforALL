//! Gear and Thread features: regeneration, variables, placement, ops,
//! persistent tags, serde compatibility.

mod common;
use cad_core::Role;
use cad_model::feature::*;
use cad_model::*;
use common::volume;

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

#[test]
fn default_gear_renders_and_is_driven_by_variables() {
    let mut s = Session::default();
    s.set_variable("z", "30").unwrap();
    let g = GearFeature { teeth: Expr::new("#z"), ..GearFeature::default() };
    let id = add(&mut s, FeatureKind::Gear(Box::new(g)));
    let st = studio(&s);
    let bb = s.result(st).unwrap().bodies[0].solid.bbox();
    assert!((bb.max.x - 32.0).abs() < 0.02, "{bb:?}"); // OD = m(z+2) = 64
    let v30 = volume(&s, st);
    s.set_variable("z", "20").unwrap();
    let v20 = volume(&s, st);
    assert!(v20 < v30 * 0.6, "{v20} {v30}");
    // Tooth flank faces are tagged per tooth.
    let res = s.result(st).unwrap();
    let solid = &res.bodies[0].solid;
    let flank = cad_mech::gear::part::index(5, cad_mech::gear::part::UPPER_FLANK);
    assert!(solid.faces.iter().any(|f| f.tag.feature == id.0 && f.tag.role == Role::Side && f.tag.index == flank));
}

#[test]
fn gear_placement_and_remove_op() {
    let mut s = Session::default();
    let prim = PrimitiveFeature { shape: PrimitiveShape::Box { x: "80 mm".into(), y: "80 mm".into(), z: "20 mm".into() }, plane: PlaneRef::Top, op: BodyOp::default() };
    add(&mut s, FeatureKind::Primitive(prim));
    let st = studio(&s);
    let v0 = volume(&s, st);
    let g = GearFeature {
        offset: "15 mm".into(),
        position: ["5 mm".into(), "0 mm".into()],
        rotation: "7.5 deg".into(),
        bore: "0 mm".into(),
        op: BodyOp::new(OpKind::Remove),
        ..GearFeature::default()
    };
    add(&mut s, FeatureKind::Gear(Box::new(g)));
    let v1 = volume(&s, st);
    // A 5 mm deep gear-shaped pocket (≈ π · 24² · 5).
    let pocket = v0 - v1;
    assert!(pocket > 7500.0 && pocket < 9800.0, "{pocket}");
}

#[test]
fn every_gear_type_regenerates() {
    for t in GearType::ALL {
        let mut s = Session::default();
        let g = GearFeature { gear_type: t, ..GearFeature::default() };
        add(&mut s, FeatureKind::Gear(Box::new(g)));
        assert!(volume(&s, studio(&s)) > 0.0, "{t:?}");
    }
}

#[test]
fn gear_json_is_lenient_and_round_trips() {
    let k: FeatureKind = serde_json::from_str(r#"{"Gear": {"gear_type": "Helical", "teeth": "18"}}"#).unwrap();
    let FeatureKind::Gear(g) = &k else { panic!() };
    assert_eq!(g.gear_type, GearType::Helical);
    assert_eq!(g.face_width, Expr::new("10 mm"));
    let txt = serde_json::to_string(&k).unwrap();
    assert_eq!(serde_json::from_str::<FeatureKind>(&txt).unwrap(), k);
}

fn cylinder(s: &mut Session, r: &str, h: &str) -> FaceRef {
    let prim = PrimitiveFeature { shape: PrimitiveShape::Cylinder { radius: r.into(), height: h.into() }, plane: PlaneRef::Top, op: BodyOp::default() };
    let id = add(s, FeatureKind::Primitive(prim));
    FaceRef { body: BodyId(id.0), tag: cad_core::FaceTag::new(id.0, Role::Primitive, 0, 0) }
}

#[test]
fn external_modeled_thread_cuts_the_groove() {
    let mut s = Session::default();
    let face = cylinder(&mut s, "4 mm", "12 mm");
    let st = studio(&s);
    let v0 = volume(&s, st);
    let t0 = std::time::Instant::now();
    add(&mut s, FeatureKind::Thread(ThreadFeature { face: Some(face), length: ThreadLength::Blind("8 mm".into()), ..ThreadFeature::default() }));
    eprintln!("M8 thread: {:.0} ms", t0.elapsed().as_secs_f64() * 1e3);
    let v1 = volume(&s, st);
    // Groove area per pitch ≈ (crest-root trapezoid) → roughly 15–25% of the outer ring removed.
    let removed = v0 - v1;
    assert!(removed > 20.0 && removed < 120.0, "{removed}");
    let res = s.result(st).unwrap();
    assert!(cad_kernel::is_watertight(&res.bodies[0].solid.mesh));
    assert!(res.warnings.is_empty(), "{:?}", res.warnings);
}

#[test]
fn internal_thread_in_a_hole_and_cosmetic() {
    let mut s = Session::default();
    let prim = PrimitiveFeature { shape: PrimitiveShape::Box { x: "20 mm".into(), y: "20 mm".into(), z: "10 mm".into() }, plane: PlaneRef::Top, op: BodyOp::default() };
    add(&mut s, FeatureKind::Primitive(prim));
    // 6.8 mm tap-drill hole through the block.
    let hole = PrimitiveFeature { shape: PrimitiveShape::Cylinder { radius: "3.4 mm".into(), height: "30 mm".into() }, plane: PlaneRef::Top, op: BodyOp::new(OpKind::Remove) };
    let st = studio(&s);
    let hid = add(&mut s, FeatureKind::Primitive(hole));
    let body = s.result(st).unwrap().bodies[0].id;
    let res = s.result(st).unwrap();
    let solid = &res.bodies[0].solid;
    let hole_face = solid.faces.iter().find(|f| f.tag.feature == hid.0 && f.tag.index == 0).expect("hole face").tag;
    let face = FaceRef { body, tag: hole_face };
    let v0 = volume(&s, st);
    let cos = add(&mut s, FeatureKind::Thread(ThreadFeature { face: Some(face), mode: ThreadMode::Cosmetic, ..ThreadFeature::default() }));
    let res = s.result(st).unwrap();
    assert_eq!(res.cosmetic_threads.len(), 1);
    let ct = &res.cosmetic_threads[0];
    assert!(ct.internal && ct.label.starts_with("M8"), "{}", ct.label);
    assert!((volume(&s, st) - v0).abs() < 1e-9);
    assert!(ct.helix_points().len() > 10);
    // Switch to modeled: material is removed from the hole wall.
    let FeatureKind::Thread(mut t) = s.doc.studios[0].features.iter().find(|f| f.id == cos).unwrap().kind.clone() else { panic!() };
    t.mode = ThreadMode::Modeled;
    t.chamfer = true;
    assert!(s.update_feature(st, cos, FeatureKind::Thread(t)));
    let res = s.result(st).unwrap();
    assert!(res.errors.is_empty(), "{:?}", res.errors);
    let removed = v0 - volume(&s, st);
    assert!(removed > 20.0 && removed < 150.0, "{removed}");
}

#[test]
fn gear_options_spline_relief_spiral() {
    let mut s = Session::default();
    let g = GearFeature {
        teeth: "40".into(),
        spline: Some(SplineDef { size: "W25x1.25x18".into(), ..SplineDef::default() }),
        tip_relief: Some(TipReliefDef { amount: "0.03 mm".into(), start_diameter: Expr::default(), parabolic: true }),
        ..GearFeature::default()
    };
    add(&mut s, FeatureKind::Gear(Box::new(g)));
    let custom = GearFeature {
        teeth: "40".into(),
        position: ["100 mm".into(), "0 mm".into()],
        spline: Some(SplineDef { size: String::new(), count: "8".into(), minor: "20 mm".into(), major: "25 mm".into(), width: "5 mm".into(), ..SplineDef::default() }),
        ..GearFeature::default()
    };
    add(&mut s, FeatureKind::Gear(Box::new(custom)));
    let spiral = GearFeature { gear_type: GearType::Bevel, spiral_angle: "35 deg".into(), position: ["0 mm".into(), "100 mm".into()], ..GearFeature::default() };
    add(&mut s, FeatureKind::Gear(Box::new(spiral)));
    let st = studio(&s);
    assert_eq!(s.result(st).unwrap().bodies.len(), 3);
    let bad = GearFeature { spline: Some(SplineDef { size: "W1x1x1".into(), ..SplineDef::default() }), ..GearFeature::default() };
    let id = s.add_feature(st, FeatureKind::Gear(Box::new(bad)), None).unwrap();
    assert!(s.result(st).unwrap().errors.contains_key(&id));
}

#[test]
fn thread_ending_inside_gets_a_runout() {
    let mut s = Session::default();
    let face = cylinder(&mut s, "4 mm", "12 mm");
    let st = studio(&s);
    let v0 = volume(&s, st);
    let t = ThreadFeature { face: Some(face), length: ThreadLength::Blind("8 mm".into()), ..ThreadFeature::default() };
    let id = add(&mut s, FeatureKind::Thread(t.clone()));
    let with_runout = v0 - volume(&s, st);
    let mut abrupt = t;
    abrupt.runout = "0 mm".into();
    assert!(s.update_feature(st, id, FeatureKind::Thread(abrupt)));
    let without = v0 - volume(&s, st);
    // The fade-out removes less material than a full-depth groove to the end.
    assert!(with_runout < without && with_runout > 0.7 * without, "{with_runout} {without}");
}
