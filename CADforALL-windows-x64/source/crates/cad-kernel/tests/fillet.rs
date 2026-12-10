mod common;
use cad_core::{DVec3, EdgeTag, FaceTag, Plane, Role};
use cad_geom::Surface;
use cad_kernel::*;
use common::*;
use std::f64::consts::PI;

fn box_edge(b: &Solid, f1: u64, f2: u64) -> EdgeTag {
    let (a, c) = (FaceTag::new(1, Role::Primitive, f1, 0), FaceTag::new(1, Role::Primitive, f2, 0));
    b.edges.iter().find(|e| (e.tag.a == a && e.tag.b == c) || (e.tag.a == c && e.tag.b == a)).unwrap().tag
}

#[test]
fn fillet_box_edge_volume() {
    if !booleans_available() {
        return;
    }
    let b = primitives::box_solid(1, 10.0, 20.0, 30.0).unwrap();
    // Edge between right (+X, face 1) and top (5): length 20.
    let e = box_edge(&b, 1, 5);
    let r = 2.0;
    let f = fillet(&b, 9, &[e], r).unwrap();
    assert_valid(&f);
    let removed = (1.0 - PI / 4.0) * r * r * 20.0;
    let got = b.volume() - f.volume();
    assert!(rel_eq(got, removed, 0.02), "removed {got} vs {removed}");
    let ff = f.face(FaceTag::new(9, Role::Fillet, e.hash64(), 0)).unwrap();
    match &ff.surface {
        Surface::Cylinder { radius, .. } => assert!((radius - r).abs() < 1e-12),
        s => panic!("{s:?}"),
    }
    assert!(!ff.reversed, "convex fillet: outward normal points away from the ball centre");
}

#[test]
fn chamfer_box_edge_volume() {
    if !booleans_available() {
        return;
    }
    let b = primitives::box_solid(1, 10.0, 20.0, 30.0).unwrap();
    let e = box_edge(&b, 1, 5);
    let c = chamfer(&b, 9, &[e], 2.0, 3.0).unwrap();
    assert_valid(&c);
    assert!(rel_eq(b.volume() - c.volume(), 0.5 * 2.0 * 3.0 * 20.0, 1e-6), "{}", b.volume() - c.volume());
    let cf = c.face(FaceTag::new(9, Role::Chamfer, e.hash64(), 0)).unwrap();
    assert!(matches!(cf.surface, Surface::Plane(_)));
    let ca = chamfer_with(&b, 9, &[e], ChamferSpec::DistanceAngle(2.0, PI / 4.0)).unwrap();
    assert!(rel_eq(b.volume() - ca.volume(), 0.5 * 4.0 * 20.0, 1e-6));
}

#[test]
fn fillet_box_corner_three_edges() {
    if !booleans_available() {
        return;
    }
    let b = primitives::box_solid(1, 10.0, 10.0, 10.0).unwrap();
    let es = [box_edge(&b, 1, 5), box_edge(&b, 2, 5), box_edge(&b, 1, 2)];
    let r = 2.0;
    let f = fillet(&b, 9, &es, r).unwrap();
    assert_valid(&f);
    // Three edge fillets of length 10 overlap in the corner region where a
    // sphere octant replaces the corner cube.
    let edge = (1.0 - PI / 4.0) * r * r;
    let corner_cube = r * r * r;
    let expect = 3.0 * edge * (10.0 - r) + (corner_cube - PI / 6.0 * r * r * r);
    let got = b.volume() - f.volume();
    assert!(rel_eq(got, expect, 0.03), "removed {got} vs {expect}");
    assert!(f.faces.iter().any(|x| matches!(x.surface, Surface::Sphere { .. })));
}

#[test]
fn fillet_cylinder_top_edge_torus() {
    if !booleans_available() {
        return;
    }
    let c = primitives::cylinder(1, 5.0, 10.0).unwrap();
    let top = FaceTag::new(1, Role::Primitive, 2, 0);
    let e = c.edges.iter().find(|e| e.tag.a == top || e.tag.b == top).unwrap().tag;
    let r = 1.0;
    let f = fillet(&c, 9, &[e], r).unwrap();
    assert_valid(&f);
    // Pappus: removed area (1 - pi/4) r^2 with centroid at radius R - r + r*(10-3pi)/(12-3pi)... use ring estimate.
    let a = (1.0 - PI / 4.0) * r * r;
    let xbar = r * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI);
    let expect = 2.0 * PI * (5.0 - xbar) * a;
    let got = c.volume() - f.volume();
    assert!(rel_eq(got, expect, 0.05), "removed {got} vs {expect}");
    assert!(f.faces.iter().any(|x| matches!(x.surface, Surface::Torus { minor, .. } if (minor - r).abs() < 1e-9)));
}

#[test]
fn concave_fillet_adds_material() {
    if !booleans_available() {
        return;
    }
    // L-shaped profile extruded: concave edge along Z at (2, 2).
    let l = cad_geom::Region2 {
        outer: cad_geom::Loop2 {
            segments: vec![
                line((0.0, 0.0), (6.0, 0.0), 1),
                line((6.0, 0.0), (6.0, 2.0), 2),
                line((6.0, 2.0), (2.0, 2.0), 3),
                line((2.0, 2.0), (2.0, 6.0), 4),
                line((2.0, 6.0), (0.0, 6.0), 5),
                line((0.0, 6.0), (0.0, 0.0), 6),
            ],
        },
        holes: vec![],
    };
    let s = extrude(1, &Plane::XY, &[l], DVec3::Z, 0.0, 5.0, 0.0).unwrap();
    let (f3, f4) = (FaceTag::new(1, Role::Side, 3, 0), FaceTag::new(1, Role::Side, 4, 0));
    let e = s.edges.iter().find(|e| (e.tag.a == f3 && e.tag.b == f4) || (e.tag.a == f4 && e.tag.b == f3)).unwrap().tag;
    let f = fillet(&s, 9, &[e], 1.0).unwrap();
    assert_valid(&f);
    let added = f.volume() - s.volume();
    assert!(rel_eq(added, (1.0 - PI / 4.0) * 5.0, 0.02), "{added}");
}

#[test]
fn fillet_tangent_chain_of_rounded_slot() {
    if !booleans_available() {
        return;
    }
    use cad_core::DVec2;
    use cad_geom::{Curve2, Loop2, Region2, Segment2};
    let seg = |c: Curve2, s| Segment2 { curve: c, source: s };
    let outer = Loop2 {
        segments: vec![
            seg(Curve2::Line { a: DVec2::new(0.0, -3.0), b: DVec2::new(10.0, -3.0) }, 1),
            seg(Curve2::Arc { center: DVec2::new(10.0, 0.0), radius: 3.0, start_angle: -PI / 2.0, end_angle: PI / 2.0, ccw: true }, 2),
            seg(Curve2::Line { a: DVec2::new(10.0, 3.0), b: DVec2::new(0.0, 3.0) }, 3),
            seg(Curve2::Arc { center: DVec2::new(0.0, 0.0), radius: 3.0, start_angle: PI / 2.0, end_angle: 1.5 * PI, ccw: true }, 4),
        ],
    };
    let s = extrude(1, &Plane::XY, &[Region2 { outer, holes: vec![] }], DVec3::Z, 0.0, 4.0, 0.0).unwrap();
    let top = FaceTag::new(1, Role::EndCap, 0, 0);
    let e = s.edges.iter().find(|e| e.tag.a == top || e.tag.b == top).unwrap().tag;
    let f = fillet(&s, 9, &[e], 0.5).unwrap();
    assert_valid(&f);
    // Removed: (1 - pi/4) r^2 times the centroid path length (perimeter shrunk).
    let a = (1.0 - PI / 4.0) * 0.25;
    let xbar = 0.5 * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI);
    let path = 20.0 + 2.0 * PI * (3.0 - xbar);
    let got = s.volume() - f.volume();
    assert!(rel_eq(got, a * path, 0.05), "{got} vs {}", a * path);
    assert_eq!(f.faces.iter().filter(|x| x.tag.role == Role::Fillet && x.tag.sub == 0).count(), 4);
}

#[test]
fn fillet_errors() {
    let b = primitives::box_solid(1, 1.0, 1.0, 1.0).unwrap();
    assert!(fillet(&b, 9, &[], 1.0).is_err());
    assert!(fillet(&b, 9, &[b.edges[0].tag], -1.0).is_err());
    let bogus = EdgeTag::new(FaceTag::new(5, Role::Side, 0, 0), FaceTag::new(5, Role::Side, 1, 0), 0);
    assert!(matches!(fillet(&b, 9, &[bogus], 0.1), Err(KernelError::MissingReference(_))));
}

#[test]
fn fillet_and_chamfer_hole_edge() {
    if !booleans_available() {
        return;
    }
    let r = cad_geom::Region2 { outer: rect_loop(-10.0, -10.0, 10.0, 10.0, 1), holes: vec![circle_loop(0.0, 0.0, 3.0, 9)] };
    let s = extrude(1, &Plane::XY, &[r], DVec3::Z, 0.0, 5.0, 0.0).unwrap();
    let (top, hole) = (FaceTag::new(1, Role::EndCap, 0, 0), FaceTag::new(1, Role::Side, 9, 0));
    let e = s.edges.iter().find(|e| (e.tag.a == top && e.tag.b == hole) || (e.tag.a == hole && e.tag.b == top)).unwrap().tag;
    let f = fillet(&s, 9, &[e], 1.0).unwrap();
    assert_valid(&f);
    let a = 1.0 - PI / 4.0;
    let xbar = (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI);
    let expect = 2.0 * PI * (3.0 + xbar) * a;
    let got = s.volume() - f.volume();
    assert!(rel_eq(got, expect, 0.05), "{got} vs {expect}");
    let c = chamfer(&s, 9, &[e], 1.0, 1.0).unwrap();
    assert_valid(&c);
    let expect_c = 2.0 * PI * (3.0 + 1.0 / 3.0) * 0.5;
    assert!(rel_eq(s.volume() - c.volume(), expect_c, 0.02), "{}", s.volume() - c.volume());
    assert!(c.faces.iter().any(|x| x.tag.role == Role::Chamfer && matches!(x.surface, Surface::Cone { .. })));
}
