mod common;
use cad_core::{DVec3, FaceTag, Plane, Role};
use cad_kernel::*;
use common::*;
use std::f64::consts::PI;

#[test]
fn loft_square_to_square_frustum() {
    let s = loft(3, &[(Plane::XY, rect(-2.0, -2.0, 2.0, 2.0)), (Plane::XY.offset(3.0), rect(-1.0, -1.0, 1.0, 1.0))], false).unwrap();
    assert_valid(&s);
    let expect = 3.0 / 3.0 * (16.0 + 4.0 + 8.0);
    assert!(rel_eq(s.volume(), expect, 1e-9), "{} vs {expect}", s.volume());
    assert_eq!(s.faces.len(), 6);
    assert!(s.face(FaceTag::new(3, Role::Side, 2, 0)).is_some());
}

#[test]
fn loft_square_to_circle_is_closed() {
    let s = loft(3, &[(Plane::XY, rect(-1.0, -1.0, 1.0, 1.0)), (Plane::XY.offset(4.0), circle(0.0, 0.0, 1.0))], false).unwrap();
    assert_valid(&s);
    // Ruled loft volume lies between the prism of the circle and of the square.
    assert!(s.volume() > PI * 4.0 * 0.99 && s.volume() < 16.0);
    assert_eq!(s.faces.len(), 3);
}

#[test]
fn loft_closed_ring_of_sections() {
    // Eight squares around the Z axis form a closed (torus-like) ring.
    let mut secs = Vec::new();
    for k in 0..8 {
        let a = k as f64 * PI / 4.0;
        let pl = Plane::new(DVec3::ZERO, DVec3::new(-a.sin(), a.cos(), 0.0), DVec3::new(a.cos(), a.sin(), 0.0));
        secs.push((pl, rect(4.0, -1.0, 6.0, 1.0)));
    }
    let s = loft(3, &secs, true).unwrap();
    assert_valid(&s);
    assert!(rel_eq(s.volume(), 4.0 * 2.0 * PI * 5.0, 0.03), "{}", s.volume());
    assert!(s.faces.iter().all(|f| f.tag.role == Role::Side));
}

#[test]
fn loft_rejects_bad_input() {
    assert!(loft(1, &[(Plane::XY, rect(0.0, 0.0, 1.0, 1.0))], false).is_err());
    let holed = cad_geom::Region2 { outer: rect_loop(0.0, 0.0, 4.0, 4.0, 1), holes: vec![circle_loop(2.0, 2.0, 1.0, 9)] };
    assert!(loft(1, &[(Plane::XY, holed.clone()), (Plane::XY.offset(1.0), holed)], false).is_err());
}

#[test]
fn loft_downward_and_flipped_plane_stays_watertight() {
    // Downward loft opposite +Plane::XY.normal (z = 3 -> z = 0).
    let s_down = loft(
        5,
        &[(Plane::XY.offset(3.0), rect(-2.0, -2.0, 2.0, 2.0)), (Plane::XY, rect(-1.0, -1.0, 1.0, 1.0))],
        false,
    )
    .unwrap();
    assert_valid(&s_down);
    let expect = 3.0 / 3.0 * (16.0 + 4.0 + 8.0);
    assert!(rel_eq(s_down.volume(), expect, 1e-9), "{} vs {expect}", s_down.volume());

    // Loft where the second section lies on a flipped plane (normal -Z).
    let s_flip = loft(
        6,
        &[(Plane::XY, rect(-2.0, -2.0, 2.0, 2.0)), (Plane::XY.offset(3.0).flipped(), rect(-1.0, -1.0, 1.0, 1.0))],
        false,
    )
    .unwrap();
    assert_valid(&s_flip);
    assert!(rel_eq(s_flip.volume(), expect, 1e-9), "{} vs {expect}", s_flip.volume());
}
