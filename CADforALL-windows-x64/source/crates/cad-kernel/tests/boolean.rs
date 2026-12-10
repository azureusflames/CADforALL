mod common;
use cad_core::{DMat4, DVec3, FaceTag, Plane, Role};
use cad_geom::Surface;
use cad_kernel::*;
use common::*;
use std::f64::consts::PI;

#[test]
fn trivial_cases_without_mesh_boolean() {
    let a = primitives::box_solid(1, 1.0, 1.0, 1.0).unwrap();
    let far = a.transformed(&DMat4::from_translation(DVec3::X * 10.0));
    assert!(rel_eq(boolean(&a, &far, BoolOp::Difference).unwrap().volume(), 1.0, 1e-12));
    assert!(boolean(&a, &far, BoolOp::Intersection).is_err());
    assert!(boolean(&Solid::default(), &a, BoolOp::Difference).is_err());
}

#[test]
fn plate_with_hole_keeps_exact_surfaces() {
    if !booleans_available() {
        return;
    }
    let plate = primitives::box_solid(1, 20.0, 20.0, 5.0).unwrap();
    let pin = primitives::cylinder(2, 3.0, 20.0).unwrap().transformed(&DMat4::from_translation(DVec3::new(0.0, 0.0, -5.0)));
    let s = boolean(&plate, &pin, BoolOp::Difference).unwrap();
    assert_valid(&s);
    assert!(rel_eq(s.volume(), 2000.0 - PI * 9.0 * 5.0, 3e-3));
    let hole = s.face(FaceTag::new(2, Role::Primitive, 0, 0)).unwrap();
    assert!(matches!(hole.surface, Surface::Cylinder { radius, .. } if (radius - 3.0).abs() < 1e-12));
    assert!(hole.reversed);
    match face_info(&s, hole.tag).unwrap().kind {
        FaceKind::Cylinder { radius, .. } => assert!((radius - 3.0).abs() < 1e-12),
        k => panic!("{k:?}"),
    }
    // Hole edges are recognised as circles.
    let circles = s
        .edges
        .iter()
        .filter(|e| matches!(edge_info(&s, e.tag).unwrap().kind, EdgeKind::Circle { radius, .. } if (radius - 3.0).abs() < 1e-6))
        .count();
    assert_eq!(circles, 2);
    assert!(!s.exact);
}

#[test]
fn union_merges_coplanar_faces() {
    if !booleans_available() {
        return;
    }
    let a = primitives::box_solid(1, 2.0, 2.0, 2.0).unwrap();
    let b = primitives::box_solid(2, 2.0, 2.0, 2.0).unwrap().transformed(&DMat4::from_translation(DVec3::X));
    let u = boolean(&a, &b, BoolOp::Union).unwrap();
    assert_valid(&u);
    assert!(rel_eq(u.volume(), 12.0, 1e-9));
    assert_eq!(u.faces.len(), 6, "{:?}", u.faces.iter().map(|f| f.tag).collect::<Vec<_>>());
    assert_eq!(u.edges.len(), 12);
    let i = boolean(&a, &b, BoolOp::Intersection).unwrap();
    assert!(rel_eq(i.volume(), 4.0, 1e-9));
}

#[test]
fn tags_stable_across_regeneration() {
    if !booleans_available() {
        return;
    }
    // Same model at two dimensions: face and edge tag sets must match.
    let model = |w: f64, r: f64| {
        let base = extrude(1, &Plane::XY, &[rect(0.0, 0.0, w, 10.0)], DVec3::Z, 0.0, 5.0, 0.0).unwrap();
        let hole = extrude(2, &Plane::XY, &[circle(w / 2.0, 5.0, r)], DVec3::Z, -1.0, 6.0, 0.0).unwrap();
        boolean(&base, &hole, BoolOp::Difference).unwrap()
    };
    let (m1, m2) = (model(20.0, 2.0), model(30.0, 3.0));
    let tags = |s: &Solid| {
        let mut f: Vec<_> = s.faces.iter().map(|f| f.tag).collect();
        f.sort();
        let mut e: Vec<_> = s.edges.iter().map(|e| e.tag).collect();
        e.sort();
        (f, e)
    };
    assert_eq!(tags(&m1), tags(&m2));
}
