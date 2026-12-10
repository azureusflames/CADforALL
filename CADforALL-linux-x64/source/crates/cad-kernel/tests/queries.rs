mod common;
use cad_core::{Axis, DVec3, FaceTag, Plane, Role};
use cad_kernel::*;
use common::*;
use std::f64::consts::PI;

#[test]
fn face_and_edge_info() {
    let c = primitives::cylinder(1, 2.0, 5.0).unwrap();
    let side = face_info(&c, FaceTag::new(1, Role::Primitive, 0, 0)).unwrap();
    match side.kind {
        FaceKind::Cylinder { axis, radius } => {
            assert!((radius - 2.0).abs() < 1e-12 && axis.dir.cross(DVec3::Z).length() < 1e-12)
        }
        k => panic!("{k:?}"),
    }
    assert!(rel_eq(side.area, 2.0 * PI * 2.0 * 5.0, 3e-3));
    let top = face_info(&c, FaceTag::new(1, Role::Primitive, 2, 0)).unwrap();
    match top.kind {
        FaceKind::Plane { plane } => assert!(plane.normal.abs_diff_eq(DVec3::Z, 1e-12)),
        k => panic!("{k:?}"),
    }
    let bottom = face_info(&c, FaceTag::new(1, Role::Primitive, 1, 0)).unwrap();
    assert!(bottom.normal.abs_diff_eq(DVec3::NEG_Z, 1e-9));
    assert!(bottom.centroid.abs_diff_eq(DVec3::ZERO, 1e-9));
    assert_eq!(c.edges.len(), 2);
    for e in &c.edges {
        let info = edge_info(&c, e.tag).unwrap();
        match info.kind {
            EdgeKind::Circle { radius, .. } => assert!((radius - 2.0).abs() < 1e-9),
            k => panic!("{k:?}"),
        }
        assert!(rel_eq(info.length, 4.0 * PI, 1e-9));
    }
}

#[test]
fn mass_properties_of_box() {
    let b = primitives::box_solid(1, 2.0, 4.0, 6.0).unwrap();
    let mp = mass_properties(&b, 0.5);
    assert!(rel_eq(mp.volume, 48.0, 1e-12));
    assert!(rel_eq(mp.mass, 24.0, 1e-12));
    assert!(rel_eq(mp.area, 2.0 * (8.0 + 12.0 + 24.0), 1e-12));
    assert!(mp.centroid.abs_diff_eq(DVec3::new(0.0, 0.0, 3.0), 1e-12));
    let ixx = 24.0 / 12.0 * (16.0 + 36.0);
    assert!(rel_eq(mp.inertia.x_axis.x, ixx, 1e-9));
    assert!(rel_eq(mp.inertia.z_axis.z, 24.0 / 12.0 * (4.0 + 16.0), 1e-9));
    assert!(mp.inertia.x_axis.y.abs() < 1e-9);
}

#[test]
fn tangent_chain_of_slot_top() {
    use cad_core::DVec2;
    use cad_geom::{Curve2, Loop2, Region2, Segment2};
    let seg = |c: Curve2, s| Segment2 { curve: c, source: s };
    let outer = Loop2 {
        segments: vec![
            seg(Curve2::Line { a: DVec2::new(0.0, -1.0), b: DVec2::new(4.0, -1.0) }, 1),
            seg(Curve2::Arc { center: DVec2::new(4.0, 0.0), radius: 1.0, start_angle: -PI / 2.0, end_angle: PI / 2.0, ccw: true }, 2),
            seg(Curve2::Line { a: DVec2::new(4.0, 1.0), b: DVec2::new(0.0, 1.0) }, 3),
            seg(Curve2::Arc { center: DVec2::new(0.0, 0.0), radius: 1.0, start_angle: PI / 2.0, end_angle: 1.5 * PI, ccw: true }, 4),
        ],
    };
    let s = extrude(5, &Plane::XY, &[Region2 { outer, holes: vec![] }], DVec3::Z, 0.0, 1.0, 0.0).unwrap();
    let top = FaceTag::new(5, Role::EndCap, 0, 0);
    let e = s.edges.iter().find(|e| e.tag.a == top || e.tag.b == top).unwrap();
    assert_eq!(tangent_chain(&s, e.tag).len(), 4);
    // A box edge has no tangent neighbours.
    let b = primitives::box_solid(1, 1.0, 1.0, 1.0).unwrap();
    assert_eq!(tangent_chain(&b, b.edges[0].tag).len(), 1);
}

#[test]
fn planar_face_region_roundtrip() {
    let r = cad_geom::Region2 { outer: rect_loop(0.0, 0.0, 10.0, 10.0, 1), holes: vec![circle_loop(5.0, 5.0, 2.0, 9)] };
    let s = extrude(7, &Plane::XY, &[r], DVec3::Z, 0.0, 4.0, 0.0).unwrap();
    let top = FaceTag::new(7, Role::EndCap, 0, 0);
    let info = face_info(&s, top).unwrap();
    let FaceKind::Plane { plane } = info.kind else { panic!() };
    let reg = planar_face_region(&s, top, &plane).unwrap();
    assert!(rel_eq(reg.area(0.01), 100.0 - PI * 4.0, 2e-3));
    assert_eq!(reg.holes.len(), 1);
    let again = extrude(8, &plane, &[reg], plane.normal, 0.0, 1.0, 0.0).unwrap();
    assert_valid(&again);
}

#[test]
fn mirror_and_patterns() {
    let b = primitives::box_solid(1, 1.0, 1.0, 1.0).unwrap().transformed(&cad_core::DMat4::from_translation(DVec3::X * 3.0));
    let m = mirror(&b, &Plane::YZ, 1);
    assert_valid(&m);
    assert!(rel_eq(m.volume(), 1.0, 1e-12));
    assert!((m.bbox().center().x + 3.0).abs() < 1e-12);
    assert!(m.faces.iter().all(|f| f.tag.role == Role::Copy && f.tag.sub == 1));
    // Deterministic copy tags.
    assert_eq!(mirror(&b, &Plane::YZ, 1).faces[0].tag, m.faces[0].tag);
    let lp = linear_pattern(&b, DVec3::Y, 2.0, 3);
    assert_eq!(lp.len(), 3);
    assert!((lp[2].bbox().center().y - 4.0).abs() < 1e-12);
    let cp = circular_pattern(&b, &Axis::Z, 4, 2.0 * PI);
    assert!((cp[2].bbox().center().x + 3.0).abs() < 1e-9);
    for s in &cp {
        assert_valid(s);
    }
}

#[test]
fn import_groups_planar_faces() {
    let b = primitives::box_solid(1, 2.0, 2.0, 2.0).unwrap();
    let s = from_mesh(9, &b.mesh);
    assert_valid(&s);
    assert_eq!(s.faces.len(), 6);
    assert_eq!(s.edges.len(), 12);
    let c = primitives::cylinder(1, 2.0, 2.0).unwrap();
    let s = from_mesh(9, &c.mesh);
    assert_valid(&s);
    assert_eq!(s.faces.len(), 3);
}
