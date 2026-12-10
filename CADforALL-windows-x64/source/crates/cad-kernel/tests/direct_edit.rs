//! Direct face edits: offset / move / replace / draft / delete-with-heal.
mod common;
use cad_core::{DMat4, DVec3, EdgeTag, FaceTag, Plane, Role};
use cad_geom::{Region2, Surface};
use cad_kernel::*;
use common::*;
use std::f64::consts::PI;

fn pt(i: u64) -> FaceTag {
    FaceTag::new(1, Role::Primitive, i, 0)
}

fn box_edge(b: &Solid, f1: u64, f2: u64) -> EdgeTag {
    let (a, c) = (pt(f1), pt(f2));
    b.edges.iter().find(|e| (e.tag.a == a && e.tag.b == c) || (e.tag.a == c && e.tag.b == a)).unwrap().tag
}

/// 40 x 30 x 10 block (corner at origin) with a through hole r=4 at (cx, cy).
fn holed_block(cx: f64, cy: f64) -> Solid {
    let r = Region2 { outer: rect_loop(0.0, 0.0, 40.0, 30.0, 1), holes: vec![circle_loop(cx, cy, 4.0, 10)] };
    extrude(1, &Plane::XY, &[r], DVec3::Z, 0.0, 10.0, 0.0).unwrap()
}

fn hole_face(s: &Solid) -> FaceTag {
    s.faces.iter().find(|f| matches!(f.surface, Surface::Cylinder { .. })).unwrap().tag
}

fn tags(s: &Solid) -> Vec<FaceTag> {
    let mut t: Vec<_> = s.faces.iter().map(|f| f.tag).collect();
    t.sort();
    t
}

#[test]
fn offset_box_face_volume() {
    let b = primitives::box_solid(1, 10.0, 20.0, 30.0).unwrap();
    let o = offset_faces(&b, 2, &[pt(5)], 5.0).unwrap();
    assert_valid(&o);
    assert!(rel_eq(o.volume(), 10.0 * 20.0 * 35.0, 1e-9), "{}", o.volume());
    assert!((o.bbox().max.z - 35.0).abs() < 1e-9);
    assert_eq!(tags(&o), tags(&b), "tags stable");
    let i = offset_faces(&b, 2, &[pt(5), pt(1)], -2.0).unwrap();
    assert_valid(&i);
    assert!(rel_eq(i.volume(), 8.0 * 20.0 * 28.0, 1e-9), "{}", i.volume());
    assert!(offset_faces(&b, 2, &[pt(5)], -31.0).is_err(), "offset through the body must fail");
}

#[test]
fn offset_hole_radius() {
    let s = holed_block(20.0, 15.0);
    let h = hole_face(&s);
    // Positive offset adds material: the hole shrinks to r = 3.
    let o = offset_faces(&s, 2, &[h], 1.0).unwrap();
    assert_valid(&o);
    match &o.face(h).unwrap().surface {
        Surface::Cylinder { radius, .. } => assert!((radius - 3.0).abs() < 1e-12),
        x => panic!("{x:?}"),
    }
    let full = 40.0 * 30.0 * 10.0;
    let want = full - PI * 9.0 * 10.0;
    assert!(rel_eq(o.volume(), want, 2e-3), "{} vs {want}", o.volume());
    let g = offset_faces(&s, 2, &[h], -2.0).unwrap();
    assert_valid(&g);
    assert!(rel_eq(g.volume(), full - PI * 36.0 * 10.0, 2e-3));
    assert_eq!(tags(&o), tags(&s));
    // Growing the hole beyond the block edge changes the topology: error.
    assert!(offset_faces(&s, 2, &[h], -12.0).is_err());
}

#[test]
fn move_a_hole() {
    let s = holed_block(20.0, 15.0);
    let h = hole_face(&s);
    let m = move_faces(&s, 2, &[h], DMat4::from_translation(DVec3::new(8.0, -3.0, 0.0))).unwrap();
    assert_valid(&m);
    assert!(rel_eq(m.volume(), s.volume(), 1e-9));
    match &m.face(h).unwrap().surface {
        Surface::Cylinder { axis, .. } => {
            assert!((axis.distance(DVec3::new(28.0, 12.0, 0.0))) < 1e-9);
        }
        x => panic!("{x:?}"),
    }
    let c = m.mesh.positions.iter().filter(|p| ((p.truncate() - cad_core::DVec2::new(28.0, 12.0)).length() - 4.0).abs() < 1e-6).count();
    assert!(c > 16, "hole vertices on the moved circle: {c}");
    assert!(move_faces(&s, 2, &[h], DMat4::from_translation(DVec3::new(18.0, 0.0, 0.0))).is_err());
}

#[test]
fn delete_through_hole_heals() {
    let s = holed_block(20.0, 15.0);
    let d = delete_faces(&s, 2, &[hole_face(&s)]).unwrap();
    assert_valid(&d);
    assert!(rel_eq(d.volume(), 12000.0, 1e-9), "{}", d.volume());
    assert_eq!(d.faces.len(), 6);
}

#[test]
fn delete_fillet_restores_sharp_edge() {
    let b = primitives::box_solid(1, 20.0, 20.0, 20.0).unwrap();
    let e = box_edge(&b, 1, 5);
    let f = fillet(&b, 9, &[e], 3.0).unwrap();
    let ff = FaceTag::new(9, Role::Fillet, e.hash64(), 0);
    let d = delete_faces(&f, 10, &[ff]).unwrap();
    assert_valid(&d);
    assert!(rel_eq(d.volume(), 8000.0, 1e-6), "{}", d.volume());
    assert!(d.face(ff).is_none());
    assert_eq!(d.faces.len(), 6);
}

#[test]
fn delete_chamfer_and_closed_fillet() {
    let b = primitives::box_solid(1, 20.0, 20.0, 20.0).unwrap();
    let e = box_edge(&b, 1, 5);
    let c = chamfer(&b, 9, &[e], 2.0, 2.0).unwrap();
    let d = delete_faces(&c, 10, &[FaceTag::new(9, Role::Chamfer, e.hash64(), 0)]).unwrap();
    assert_valid(&d);
    assert!(rel_eq(d.volume(), 8000.0, 1e-6), "{}", d.volume());
    // Torus fillet around the top of a cylinder.
    let cyl = primitives::cylinder(1, 10.0, 10.0).unwrap();
    let top = cyl.edges.iter().find(|e| e.points.iter().all(|p| (p.z - 10.0).abs() < 1e-9)).unwrap().tag;
    let f = fillet(&cyl, 9, &[top], 2.0).unwrap();
    let tf = f.faces.iter().find(|x| x.tag.role == Role::Fillet && matches!(x.surface, Surface::Torus { .. })).unwrap().tag;
    let d = delete_faces(&f, 10, &[tf]).unwrap();
    assert_valid(&d);
    assert!(rel_eq(d.volume(), cyl.volume(), 2e-3), "{} vs {}", d.volume(), cyl.volume());
}

#[test]
fn replace_face_flush() {
    // Two-level block: replace the low top with the high top's plane.
    let low = primitives::box_solid(1, 10.0, 10.0, 5.0).unwrap();
    let r = replace_with_surface(&low, 2, &[pt(5)], &Surface::Plane(Plane::from_normal(DVec3::new(0.0, 0.0, 8.0), DVec3::Z))).unwrap();
    assert_valid(&r);
    assert!(rel_eq(r.volume(), 800.0, 1e-9));
    // Replace the top with the bottom offset: z = 0 + 3 (inward offset of the bottom = -3 along its outward normal).
    let r2 = replace_face(&low, 2, &[pt(5)], pt(4), -3.0).unwrap();
    assert_valid(&r2);
    assert!(rel_eq(r2.volume(), 300.0, 1e-9), "{}", r2.volume());
}

#[test]
fn draft_box_sides() {
    let b = primitives::box_solid(1, 20.0, 20.0, 10.0).unwrap();
    let a = 5f64.to_radians();
    let d = draft_faces(&b, 2, &[pt(0), pt(1), pt(2), pt(3)], &Plane::XY, a).unwrap();
    assert_valid(&d);
    for i in 0..4 {
        let got = draft_angle_of(&d, pt(i), DVec3::Z).unwrap();
        assert!((got - a).abs() < 1e-9, "face {i}: {}", got.to_degrees());
    }
    // Frustum volume: bottom 20x20, top (20 - 2 h tan a)^2.
    let t = 20.0 - 2.0 * 10.0 * a.tan();
    let want = 10.0 / 3.0 * (400.0 + t * t + 20.0 * t);
    assert!(rel_eq(d.volume(), want, 1e-9), "{} vs {want}", d.volume());
    assert_eq!(tags(&d), tags(&b));
}

#[test]
fn draft_cylinder_to_cone() {
    let c = primitives::cylinder(1, 10.0, 10.0).unwrap();
    let side = c.faces.iter().find(|f| matches!(f.surface, Surface::Cylinder { .. })).unwrap().tag;
    let a = 3f64.to_radians();
    let d = draft_faces(&c, 2, &[side], &Plane::XY, a).unwrap();
    assert_valid(&d);
    assert!(matches!(d.face(side).unwrap().surface, Surface::Cone { .. }));
    let r2 = 10.0 - 10.0 * a.tan();
    let want = PI * 10.0 / 3.0 * (100.0 + r2 * r2 + 10.0 * r2);
    assert!(rel_eq(d.volume(), want, 3e-3), "{} vs {want}", d.volume());
}
