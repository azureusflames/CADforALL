//! Hole feature: dimensions from the tables, volumes, tags per hole,
//! tapped threads, end conditions, placement, regeneration, serde.

mod common;
use cad_core::{DVec2, FaceTag, Role};
use cad_mech::hole::{face_index, part};
use cad_model::feature::*;
use cad_model::regen::features::hole::HoleRecord;
use cad_model::*;
use common::volume;
use std::f64::consts::PI;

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

/// Box plate x × y × z (centred in XY, z from 0 up); returns its top face.
fn plate(s: &mut Session, x: &str, y: &str, z: &str) -> FaceRef {
    let prim = PrimitiveFeature { shape: PrimitiveShape::Box { x: x.into(), y: y.into(), z: z.into() }, plane: PlaneRef::Top, op: BodyOp::default() };
    let id = add(s, FeatureKind::Primitive(prim));
    FaceRef { body: BodyId(id.0), tag: FaceTag::new(id.0, Role::Primitive, 5, 0) }
}

fn at(face: FaceRef, x: f64, y: f64) -> HoleLocation {
    HoleLocation::FacePoint { face, x: Expr::from(x), y: Expr::from(y) }
}

fn hole(locations: Vec<HoleLocation>) -> HoleFeature {
    HoleFeature { locations, ..HoleFeature::default() }
}

fn record(s: &Session) -> HoleRecord {
    s.result(studio(s)).unwrap().holes.last().cloned().expect("hole record")
}

fn has_face(s: &Session, feature: FeatureId, h: usize, p: u64) -> bool {
    let res = s.result(studio(s)).unwrap();
    res.bodies.iter().any(|b| b.solid.face(FaceTag::new(feature.0, Role::Side, face_index(h, p), 0)).is_some())
}

fn rel(a: f64, b: f64) -> f64 {
    (a - b).abs() / b
}

#[test]
fn clearance_simple_through_m3_m6_m10() {
    for (size, d) in [("M3", 3.4), ("M6", 6.6), ("M10", 11.0)] {
        let mut s = Session::default();
        let top = plate(&mut s, "60 mm", "40 mm", "10 mm");
        let v0 = volume(&s, studio(&s));
        let id = add(&mut s, FeatureKind::Hole(Box::new(HoleFeature { size: size.into(), ..hole(vec![at(top, 0.0, 0.0)]) })));
        let removed = v0 - volume(&s, studio(&s));
        let expect = PI * (d / 2.0f64).powi(2) * 10.0;
        assert!(rel(removed, expect) < 5e-3, "{size}: {removed} vs {expect}");
        assert_eq!(record(&s).callout(true), format!("⌀{} THRU", cad_mech::hole::fmt_len(d)));
        assert!(has_face(&s, id, 0, part::WALL));
        assert!(cad_kernel::is_watertight(&s.result(studio(&s)).unwrap().bodies[0].solid.mesh));
    }
}

#[test]
fn counterbore_m6_iso_4762() {
    let mut s = Session::default();
    let top = plate(&mut s, "60 mm", "40 mm", "10 mm");
    let v0 = volume(&s, studio(&s));
    let id = add(&mut s, FeatureKind::Hole(Box::new(HoleFeature { hole_type: HoleType::Counterbore, ..hole(vec![at(top, 10.0, 5.0)]) })));
    let removed = v0 - volume(&s, studio(&s));
    let expect = PI * (5.5f64.powi(2) * 6.5 + 3.3f64.powi(2) * 3.5);
    assert!(rel(removed, expect) < 5e-3, "{removed} vs {expect}");
    for p in [part::WALL, part::CBORE_FLOOR, part::CBORE_WALL] {
        assert!(has_face(&s, id, 0, p), "part {p}");
    }
    assert_eq!(record(&s).callout(true), "⌀6.6 THRU, ⌴ ⌀11 ↧ 6.5");
    // Counterbore floor sits 6.5 below the top, wall is an exact Ø11 cylinder.
    let res = s.result(studio(&s)).unwrap();
    let solid = &res.bodies[0].solid;
    let wall = cad_kernel::face_info(solid, FaceTag::new(id.0, Role::Side, face_index(0, part::CBORE_WALL), 0)).unwrap();
    assert!(matches!(wall.kind, cad_kernel::FaceKind::Cylinder { radius, .. } if (radius - 5.5).abs() < 1e-9));
    let floor = cad_kernel::face_info(solid, FaceTag::new(id.0, Role::Side, face_index(0, part::CBORE_FLOOR), 0)).unwrap();
    assert!((floor.centroid.z - 3.5).abs() < 1e-6, "{:?}", floor.centroid);
}

#[test]
fn countersink_m6_iso_10642() {
    let mut s = Session::default();
    let top = plate(&mut s, "60 mm", "40 mm", "10 mm");
    let v0 = volume(&s, studio(&s));
    let h = HoleFeature { hole_type: HoleType::Countersink, head: ScrewHead::Countersunk, ..hole(vec![at(top, 0.0, 0.0)]) };
    let id = add(&mut s, FeatureKind::Hole(Box::new(h)));
    let removed = v0 - volume(&s, studio(&s));
    let hc = 6.2 - 3.3; // 90°: cone height = radius difference
    let expect = PI * hc / 3.0 * (6.2f64.powi(2) + 6.2 * 3.3 + 3.3f64.powi(2)) + PI * 3.3f64.powi(2) * (10.0 - hc);
    assert!(rel(removed, expect) < 5e-3, "{removed} vs {expect}");
    assert!(has_face(&s, id, 0, part::CSINK));
    assert_eq!(record(&s).callout(true), "⌀6.6 THRU, ⌵ ⌀12.4 X 90°");
}

#[test]
fn blind_with_drill_point_and_flat() {
    let mut s = Session::default();
    let top = plate(&mut s, "60 mm", "40 mm", "20 mm");
    let v0 = volume(&s, studio(&s));
    let mut h = HoleFeature { end: HoleEnd::Blind, depth: "8 mm".into(), purpose: HolePurpose::Custom, diameter: "6 mm".into(), ..hole(vec![at(top, 0.0, 0.0)]) };
    let id = add(&mut s, FeatureKind::Hole(Box::new(h.clone())));
    let tip = 3.0 / 59f64.to_radians().tan();
    let expect = PI * 9.0 * 8.0 + PI * 9.0 * tip / 3.0;
    assert!(rel(v0 - volume(&s, studio(&s)), expect) < 5e-3);
    assert!(has_face(&s, id, 0, part::TIP));
    assert_eq!(record(&s).callout(true), "⌀6 ↧ 8");
    h.flat_bottom = true;
    assert!(s.update_feature(studio(&s), id, FeatureKind::Hole(Box::new(h))));
    assert!(rel(v0 - volume(&s, studio(&s)), PI * 9.0 * 8.0) < 5e-3);
    assert!(has_face(&s, id, 0, part::BOTTOM));
}

#[test]
fn several_holes_in_one_feature() {
    let mut s = Session::default();
    let top = plate(&mut s, "80 mm", "50 mm", "10 mm");
    let v0 = volume(&s, studio(&s));
    let pts = vec![at(top, -30.0, -15.0), at(top, 30.0, -15.0), at(top, 30.0, 15.0), at(top, -30.0, 15.0)];
    let id = add(&mut s, FeatureKind::Hole(Box::new(HoleFeature { hole_type: HoleType::Counterbore, ..hole(pts) })));
    let one = PI * (5.5f64.powi(2) * 6.5 + 3.3f64.powi(2) * 3.5);
    assert!(rel(v0 - volume(&s, studio(&s)), 4.0 * one) < 5e-3);
    for i in 0..4 {
        assert!(has_face(&s, id, i, part::WALL) && has_face(&s, id, i, part::CBORE_FLOOR), "hole {i}");
    }
    let r = record(&s);
    assert_eq!(r.sites.len(), 4);
    assert!(r.callout(true).starts_with("4X ⌀6.6 THRU"));
}

#[test]
fn tapped_hole_modeled_and_cosmetic() {
    let mut s = Session::default();
    let top = plate(&mut s, "40 mm", "40 mm", "20 mm");
    let st = studio(&s);
    let v0 = volume(&s, st);
    let mut h = HoleFeature { purpose: HolePurpose::Tapped, end: HoleEnd::Blind, depth: "15 mm".into(), tap_depth: "12 mm".into(), ..hole(vec![at(top, 0.0, 0.0)]) };
    let id = add(&mut s, FeatureKind::Hole(Box::new(h.clone())));
    let res = s.result(st).unwrap();
    assert_eq!(res.cosmetic_threads.len(), 1);
    let ct = &res.cosmetic_threads[0];
    assert!(ct.internal && (ct.root_radius - 3.0).abs() < 1e-9 && (ct.radius - 2.5).abs() < 1e-9 && (ct.length - 12.0).abs() < 1e-9);
    assert_eq!(record(&s).callout(true), "⌀5 ↧ 15, M6x1.0 - 6H ↧ 12");
    let drilled = v0 - volume(&s, st);
    let tip = 2.5 / 59f64.to_radians().tan();
    assert!(rel(drilled, PI * 6.25 * 15.0 + PI * 6.25 * tip / 3.0) < 5e-3);
    // Modeled: the thread groove removes extra material, faces carry the THREAD bit.
    h.thread_mode = ThreadMode::Modeled;
    assert!(s.update_feature(st, id, FeatureKind::Hole(Box::new(h))));
    let res = s.result(st).unwrap();
    assert!(res.errors.is_empty(), "{:?}", res.errors);
    assert!(res.cosmetic_threads.is_empty());
    let extra = v0 - volume(&s, st) - drilled;
    // Groove between Ø4.92 and Ø6 over 12 mm: roughly half the annulus.
    let annulus = PI * (9.0 - 2.459f64.powi(2)) * 12.0;
    assert!(extra > 0.2 * annulus && extra < 0.8 * annulus, "{extra} of {annulus}");
    let solid = &res.bodies[0].solid;
    assert!(solid.faces.iter().any(|f| f.tag.feature == id.0 && f.tag.index & part::THREAD != 0 && f.tag.index >> 8 == 1));
    assert!(cad_kernel::is_watertight(&solid.mesh));
}

#[test]
fn through_all_on_a_stepped_part() {
    let mut s = Session::default();
    let st = studio(&s);
    plate(&mut s, "60 mm", "40 mm", "10 mm");
    // Second, narrower step on top (z 10..25), merged.
    let base = s.result(st).unwrap().bodies[0].id;
    let top = FaceRef { body: base, tag: FaceTag::new(base.0, Role::Primitive, 5, 0) };
    let step = PrimitiveFeature { shape: PrimitiveShape::Box { x: "30 mm".into(), y: "40 mm".into(), z: "15 mm".into() }, plane: PlaneRef::Face(top), op: BodyOp::new(OpKind::Add) };
    let sid = add(&mut s, FeatureKind::Primitive(step));
    assert_eq!(s.result(st).unwrap().bodies.len(), 1);
    let body = s.result(st).unwrap().bodies[0].id;
    let step_top = FaceRef { body, tag: FaceTag::new(sid.0, Role::Primitive, 5, 0) };
    let v0 = volume(&s, st);
    // Hole on the step top (z = 25) goes through both levels: 25 mm of material.
    add(&mut s, FeatureKind::Hole(Box::new(HoleFeature { purpose: HolePurpose::Custom, diameter: "8 mm".into(), ..hole(vec![at(step_top, 0.0, 0.0)]) })));
    assert!(rel(v0 - volume(&s, st), PI * 16.0 * 25.0) < 5e-3);
}

#[test]
fn up_to_next_stops_at_the_first_exit() {
    let mut s = Session::default();
    let st = studio(&s);
    let top = plate(&mut s, "40 mm", "40 mm", "10 mm");
    // A second, separate body below the plate (z -10 ... 0), touching it.
    let mut sk = cad_sketch::Sketch::default();
    cad_sketch::ops::rectangle(&mut sk, DVec2::new(-20.0, -20.0), DVec2::new(20.0, 20.0));
    let skid = add(&mut s, FeatureKind::Sketch(SketchFeature { plane: PlaneRef::Top, sketch: sk }));
    let region = common::first_region(&s, st, skid);
    let ext = ExtrudeFeature { regions: vec![region], faces: vec![], end: EndCondition::Blind("10 mm".into()), second: None, flip: true, draft: None, op: BodyOp::new(OpKind::New) };
    add(&mut s, FeatureKind::Extrude(ext));
    assert_eq!(s.result(st).unwrap().bodies.len(), 2);
    let v0 = volume(&s, st);
    let mut h = HoleFeature { end: HoleEnd::UpToNext, purpose: HolePurpose::Custom, diameter: "6 mm".into(), ..hole(vec![at(top, 0.0, 0.0)]) };
    let id = add(&mut s, FeatureKind::Hole(Box::new(h.clone())));
    assert!(rel(v0 - volume(&s, st), PI * 9.0 * 10.0) < 5e-3);
    h.end = HoleEnd::ThroughAll;
    assert!(s.update_feature(st, id, FeatureKind::Hole(Box::new(h))));
    assert!(rel(v0 - volume(&s, st), PI * 9.0 * 20.0) < 5e-3);
}

#[test]
fn hole_follows_the_face_when_it_moves() {
    let mut s = Session::default();
    let st = studio(&s);
    s.set_variable("t", "10 mm").unwrap();
    let top = plate(&mut s, "60 mm", "40 mm", "#t");
    let id = add(&mut s, FeatureKind::Hole(Box::new(HoleFeature { hole_type: HoleType::Counterbore, ..hole(vec![at(top, 5.0, 5.0)]) })));
    s.set_variable("t", "16 mm").unwrap();
    let res = s.result(st).unwrap();
    assert!(res.errors.is_empty(), "{:?}", res.errors);
    let solid = &res.bodies[0].solid;
    let floor = cad_kernel::face_info(solid, FaceTag::new(id.0, Role::Side, face_index(0, part::CBORE_FLOOR), 0)).unwrap();
    assert!((floor.centroid.z - 9.5).abs() < 1e-6 && (floor.centroid.x - 5.0).abs() < 0.1, "{:?}", floor.centroid);
    let expect = 60.0 * 40.0 * 16.0 - PI * (5.5f64.powi(2) * 6.5 + 3.3f64.powi(2) * 9.5);
    assert!(rel(volume(&s, st), expect) < 1e-3);
}

#[test]
fn sketch_points_drill_into_the_material() {
    let mut s = Session::default();
    let st = studio(&s);
    plate(&mut s, "60 mm", "40 mm", "10 mm");
    // Points on the Top plane (z = 0 = the plate's bottom): the hole must go +Z.
    let mut sk = cad_sketch::Sketch::default();
    let p1 = sk.add_point(DVec2::new(-15.0, 0.0));
    let c = sk.add_circle(DVec2::new(15.0, 0.0), 2.0);
    let skid = add(&mut s, FeatureKind::Sketch(SketchFeature { plane: PlaneRef::Top, sketch: sk }));
    let v0 = volume(&s, st);
    let locs = vec![
        HoleLocation::SketchPoint(SketchEntityRef { sketch: skid, entity: p1 }),
        HoleLocation::SketchPoint(SketchEntityRef { sketch: skid, entity: c }),
    ];
    let mut h = HoleFeature { end: HoleEnd::Blind, depth: "5 mm".into(), flat_bottom: true, ..hole(locs) };
    let id = add(&mut s, FeatureKind::Hole(Box::new(h.clone())));
    assert!(rel(v0 - volume(&s, st), 2.0 * PI * 3.3f64.powi(2) * 5.0) < 5e-3);
    let r = record(&s);
    assert!(r.sites.iter().all(|x| x.dir.z > 0.99), "{:?}", r.sites);
    assert!((r.sites[1].origin.x - 15.0).abs() < 1e-9);
    // Flip makes the hole point away from the part → error, nothing changes.
    h.flip = true;
    s.update_feature(st, id, FeatureKind::Hole(Box::new(h)));
    assert!(s.result(st).unwrap().errors.contains_key(&id) || (volume(&s, st) - v0).abs() < 1e-6);
}

#[test]
fn serde_round_trip_and_lenient_json() {
    let mut s = Session::default();
    let top = plate(&mut s, "60 mm", "40 mm", "10 mm");
    let f = FeatureKind::Hole(Box::new(HoleFeature { hole_type: HoleType::Countersink, purpose: HolePurpose::Tapped, standard: ThreadStandard::Unc, size: "1/4-20".into(), ..hole(vec![at(top, 1.0, 2.0)]) }));
    let json = serde_json::to_string(&f).unwrap();
    let back: FeatureKind = serde_json::from_str(&json).unwrap();
    assert_eq!(back, f);
    let partial: FeatureKind = serde_json::from_str(r#"{"Hole": {"size": "M8", "hole_type": "Counterbore"}}"#).unwrap();
    let FeatureKind::Hole(h) = partial else { panic!() };
    assert_eq!((h.size.as_str(), h.hole_type, h.end), ("M8", HoleType::Counterbore, HoleEnd::ThroughAll));
    assert_eq!(f.referenced_features(), vec![FeatureId(top.body.0)]);
}
