mod common;
use cad_core::{DVec2, DVec3, FaceTag, Plane, Role};
use cad_geom::{Curve2, Loop2, Region2, Segment2};
use cad_kernel::{extrude, Solid};
use common::*;
use std::f64::consts::PI;

fn ext(regions: &[Region2], h: f64) -> Solid {
    extrude(7, &Plane::XY, regions, DVec3::Z, 0.0, h, 0.0).unwrap()
}

#[test]
fn rectangle_volume_and_topology() {
    let s = ext(&[rect(0.0, 0.0, 10.0, 20.0)], 5.0);
    assert_valid(&s);
    assert!(rel_eq(s.volume(), 1000.0, 1e-12));
    assert_eq!(s.faces.len(), 6);
    assert_eq!(s.edges.len(), 12);
    assert_eq!(s.vertices.len(), 8);
    assert!(s.face(FaceTag::new(7, Role::StartCap, 0, 0)).is_some());
    assert!(s.face(FaceTag::new(7, Role::EndCap, 0, 0)).is_some());
    for src in 1..=4 {
        assert!(s.face(FaceTag::new(7, Role::Side, src, 0)).is_some());
    }
    for f in &s.faces {
        assert_eq!(f.loops.len(), 1);
        assert_eq!(f.loops[0].len(), 4);
    }
    assert!(s.edges.iter().all(|e| matches!(e.curve, cad_geom::Curve3::Line { .. })));
    let b = s.bbox();
    assert!(b.min.abs_diff_eq(DVec3::ZERO, 1e-12) && b.max.abs_diff_eq(DVec3::new(10.0, 20.0, 5.0), 1e-12));
}

#[test]
fn extrude_with_hole() {
    let r = Region2 { outer: rect_loop(0.0, 0.0, 10.0, 10.0, 1), holes: vec![circle_loop(5.0, 5.0, 2.0, 9)] };
    let s = ext(&[r], 4.0);
    assert_valid(&s);
    let expect = (100.0 - PI * 4.0) * 4.0;
    assert!(rel_eq(s.volume(), expect, 2e-3), "{} vs {expect}", s.volume());
    let hole = s.face(FaceTag::new(7, Role::Side, 9, 0)).unwrap();
    assert!(matches!(hole.surface, cad_geom::Surface::Cylinder { .. }));
    assert!(hole.reversed, "hole cylinder normal must point into the axis");
    // Two circular edges on the hole.
    let circles = s.edges.iter().filter(|e| matches!(e.curve, cad_geom::Curve3::Arc { .. })).count();
    assert_eq!(circles, 2);
    assert_eq!(s.faces.len(), 7);
}

#[test]
fn symmetric_and_flipped() {
    let s = extrude(1, &Plane::XY, &[rect(0.0, 0.0, 1.0, 1.0)], DVec3::NEG_Z, -2.0, 3.0, 0.0).unwrap();
    assert_valid(&s);
    assert!(rel_eq(s.volume(), 5.0, 1e-12));
    let b = s.bbox();
    assert!((b.min.z + 3.0).abs() < 1e-12 && (b.max.z - 2.0).abs() < 1e-12);
}

#[test]
fn oblique_direction() {
    let s = extrude(1, &Plane::XY, &[circle(0.0, 0.0, 1.0)], DVec3::new(1.0, 0.0, 1.0), 0.0, 2.0, 0.0).unwrap();
    assert_valid(&s);
    let area = s.volume() / (2.0 / 2f64.sqrt());
    assert!(rel_eq(area, PI, 3e-3), "{area}");
}

#[test]
fn drafted_square_is_frustum() {
    let a = 10.0;
    let h = 5.0;
    let ang = 5f64.to_radians();
    let s = extrude(1, &Plane::XY, &[rect(0.0, 0.0, a, a)], DVec3::Z, 0.0, h, ang).unwrap();
    assert_valid(&s);
    let b2 = a - 2.0 * h * ang.tan();
    let expect = h / 3.0 * (a * a + b2 * b2 + a * b2);
    assert!(rel_eq(s.volume(), expect, 1e-9), "{} vs {expect}", s.volume());
}

#[test]
fn drafted_circle_is_cone_frustum() {
    let ang = 10f64.to_radians();
    let s = extrude(1, &Plane::XY, &[circle(0.0, 0.0, 5.0)], DVec3::Z, 0.0, 4.0, ang).unwrap();
    assert_valid(&s);
    let side = s.face(FaceTag::new(1, Role::Side, 1, 0)).unwrap();
    match side.surface {
        cad_geom::Surface::Cone { half_angle, radius, .. } => {
            assert!((half_angle + ang).abs() < 1e-3 && (radius - 5.0).abs() < 1e-9)
        }
        ref s => panic!("{s:?}"),
    }
}

#[test]
fn adjacent_regions_share_wall() {
    // Two squares sharing the segment x = 1 (source 2 / 5 reversed).
    let r1 = rect(0.0, 0.0, 1.0, 1.0);
    let r2 = Region2 {
        outer: Loop2 {
            segments: vec![
                line((1.0, 0.0), (2.0, 0.0), 10),
                line((2.0, 0.0), (2.0, 1.0), 11),
                line((2.0, 1.0), (1.0, 1.0), 12),
                line((1.0, 1.0), (1.0, 0.0), 2),
            ],
        },
        holes: vec![],
    };
    let s = ext(&[r1, r2], 1.0);
    assert_valid(&s);
    assert!(rel_eq(s.volume(), 2.0, 1e-12));
    assert!(s.face(FaceTag::new(7, Role::Side, 2, 0)).is_none());
}

#[test]
fn arc_slot_profile() {
    // Stadium: two lines + two semicircles.
    let seg = |c: Curve2, s| Segment2 { curve: c, source: s };
    let outer = Loop2 {
        segments: vec![
            seg(Curve2::Line { a: DVec2::new(0.0, -1.0), b: DVec2::new(4.0, -1.0) }, 1),
            seg(Curve2::Arc { center: DVec2::new(4.0, 0.0), radius: 1.0, start_angle: -PI / 2.0, end_angle: PI / 2.0, ccw: true }, 2),
            seg(Curve2::Line { a: DVec2::new(4.0, 1.0), b: DVec2::new(0.0, 1.0) }, 3),
            seg(Curve2::Arc { center: DVec2::new(0.0, 0.0), radius: 1.0, start_angle: PI / 2.0, end_angle: 1.5 * PI, ccw: true }, 4),
        ],
    };
    let s = ext(&[Region2 { outer, holes: vec![] }], 2.0);
    assert_valid(&s);
    assert!(rel_eq(s.volume(), (8.0 + PI) * 2.0, 2e-3));
    assert_eq!(s.faces.len(), 6);
    assert_eq!(s.edges.len(), 12);
}

#[test]
fn cw_outer_loop_is_accepted() {
    let mut r = rect(0.0, 0.0, 2.0, 3.0);
    r.outer.reverse();
    let s = ext(&[r], 1.0);
    assert_valid(&s);
    assert!(rel_eq(s.volume(), 6.0, 1e-12));
}

#[test]
fn invalid_inputs() {
    assert!(extrude(1, &Plane::XY, &[], DVec3::Z, 0.0, 1.0, 0.0).is_err());
    assert!(extrude(1, &Plane::XY, &[rect(0.0, 0.0, 1.0, 1.0)], DVec3::Z, 1.0, 1.0, 0.0).is_err());
    assert!(extrude(1, &Plane::XY, &[rect(0.0, 0.0, 1.0, 1.0)], DVec3::X, 0.0, 1.0, 0.0).is_err());
}

#[test]
fn full_sweep_clockwise_arc_hole() {
    // Sketch output style: hole as full-sweep CW arc (start == end, ccw = false).
    let hole = Loop2 {
        segments: vec![Segment2 {
            curve: Curve2::Arc { center: DVec2::new(5.0, 5.0), radius: 2.0, start_angle: 0.3, end_angle: 0.3, ccw: false },
            source: 9,
        }],
    };
    let r = Region2 { outer: rect_loop(0.0, 0.0, 10.0, 10.0, 1), holes: vec![hole] };
    let s = ext(&[r], 1.0);
    assert_valid(&s);
    assert!(rel_eq(s.volume(), 100.0 - PI * 4.0, 2e-3));
    // And a circle given as a hole, and a full CCW arc as the outer loop.
    let r2 = Region2 {
        outer: Loop2 {
            segments: vec![Segment2 {
                curve: Curve2::Arc { center: DVec2::ZERO, radius: 5.0, start_angle: 1.0, end_angle: 1.0, ccw: true },
                source: 1,
            }],
        },
        holes: vec![circle_loop(0.0, 0.0, 1.0, 2)],
    };
    let s2 = ext(&[r2], 1.0);
    assert_valid(&s2);
    assert!(rel_eq(s2.volume(), PI * 24.0, 3e-3));
}

#[test]
fn tags_stable_when_dimensions_change() {
    let tags = |w: f64, h: f64| {
        let r = Region2 { outer: rect_loop(0.0, 0.0, w, 10.0, 1), holes: vec![circle_loop(w / 2.0, 5.0, 2.0, 9)] };
        let s = ext(&[r], h);
        let mut f: Vec<_> = s.faces.iter().map(|f| f.tag).collect();
        f.sort();
        let mut e: Vec<_> = s.edges.iter().map(|e| e.tag).collect();
        e.sort();
        (f, e)
    };
    assert_eq!(tags(20.0, 5.0), tags(35.0, 12.0));
}
