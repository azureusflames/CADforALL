mod common;
use cad_core::{Axis, DVec2, DVec3, FaceTag, Plane, Role};
use cad_geom::{Curve2, Loop2, Region2, Segment2, Surface};
use cad_kernel::revolve;
use common::*;
use std::f64::consts::{PI, TAU};

#[test]
fn rectangle_to_cylinder() {
    // Rectangle [0,2]x[0,5] on XZ revolved about Z -> cylinder r=2 h=5.
    let s = revolve(3, &Plane::XZ, &[rect(0.0, 0.0, 2.0, 5.0)], &Axis::Z, 0.0, TAU).unwrap();
    assert_valid(&s);
    assert!(rel_eq(s.volume(), PI * 4.0 * 5.0, 2e-3), "{}", s.volume());
    // Faces: outer cylinder (source 2), top (3), bottom (1); axis segment (4) vanishes.
    assert_eq!(s.faces.len(), 3);
    let cyl = s.face(FaceTag::new(3, Role::Side, 2, 0)).unwrap();
    assert!(matches!(cyl.surface, Surface::Cylinder { radius, .. } if (radius - 2.0).abs() < 1e-12));
    assert!(!cyl.reversed);
    assert_eq!(s.edges.len(), 2);
}

#[test]
fn circle_to_torus() {
    let s = revolve(3, &Plane::XZ, &[circle(5.0, 0.0, 1.0)], &Axis::Z, 0.0, TAU).unwrap();
    assert_valid(&s);
    let expect = 2.0 * PI * PI * 5.0 * 1.0;
    assert!(rel_eq(s.volume(), expect, 6e-3), "{} vs {expect}", s.volume());
    assert_eq!(s.faces.len(), 1);
    assert!(matches!(s.faces[0].surface, Surface::Torus { major, minor, .. } if (major - 5.0).abs() < 1e-9 && (minor - 1.0).abs() < 1e-12));
    assert!(s.edges.is_empty());
}

#[test]
fn partial_revolve_has_caps() {
    let s = revolve(3, &Plane::XZ, &[rect(1.0, 0.0, 2.0, 1.0)], &Axis::Z, 0.0, PI / 2.0).unwrap();
    assert_valid(&s);
    let expect = PI / 4.0 * (4.0 - 1.0);
    assert!(rel_eq(s.volume(), expect, 2e-3));
    assert!(s.face(FaceTag::new(3, Role::StartCap, 0, 0)).is_some());
    assert!(s.face(FaceTag::new(3, Role::EndCap, 0, 0)).is_some());
    assert_eq!(s.faces.len(), 6);
    let inner = s.face(FaceTag::new(3, Role::Side, 4, 0)).unwrap();
    assert!(inner.reversed);
}

#[test]
fn semicircle_to_sphere_and_cone() {
    let seg = |c, s| Segment2 { curve: c, source: s };
    let outer = Loop2 {
        segments: vec![
            seg(Curve2::Arc { center: DVec2::ZERO, radius: 3.0, start_angle: -PI / 2.0, end_angle: PI / 2.0, ccw: true }, 1),
            seg(Curve2::Line { a: DVec2::new(0.0, 3.0), b: DVec2::new(0.0, -3.0) }, 2),
        ],
    };
    let s = revolve(1, &Plane::XZ, &[Region2 { outer, holes: vec![] }], &Axis::Z, 0.0, TAU).unwrap();
    assert_valid(&s);
    assert!(rel_eq(s.volume(), 4.0 / 3.0 * PI * 27.0, 6e-3));
    assert!(matches!(s.faces[0].surface, Surface::Sphere { .. }));
    // Triangle -> cone.
    let tri = Loop2 {
        segments: vec![
            seg(Curve2::Line { a: DVec2::new(0.0, 0.0), b: DVec2::new(2.0, 0.0) }, 1),
            seg(Curve2::Line { a: DVec2::new(2.0, 0.0), b: DVec2::new(0.0, 3.0) }, 2),
            seg(Curve2::Line { a: DVec2::new(0.0, 3.0), b: DVec2::new(0.0, 0.0) }, 3),
        ],
    };
    let c = revolve(1, &Plane::XZ, &[Region2 { outer: tri, holes: vec![] }], &Axis::Z, 0.0, TAU).unwrap();
    assert_valid(&c);
    assert!(rel_eq(c.volume(), PI * 4.0 * 3.0 / 3.0, 3e-3));
    assert!(c.faces.iter().any(|f| matches!(f.surface, Surface::Cone { .. })));
}

#[test]
fn axis_off_plane_or_crossing_rejected() {
    assert!(revolve(1, &Plane::XY, &[rect(0.0, 0.0, 1.0, 1.0)], &Axis::Z, 0.0, 1.0).is_err());
    assert!(revolve(1, &Plane::XZ, &[rect(-1.0, 0.0, 1.0, 1.0)], &Axis::Z, 0.0, 1.0).is_err());
    let off = Axis::new(DVec3::new(0.0, 0.0, 0.0), DVec3::Z);
    assert!(revolve(1, &Plane::XZ, &[rect(1.0, 0.0, 2.0, 1.0)], &off, 0.0, 0.0).is_err());
}
