mod common;
use cad_core::{DVec3, FaceTag, Plane, Role};
use cad_kernel::*;
use common::*;
use std::f64::consts::PI;

#[test]
fn split_box_and_cylinder() {
    let b = primitives::box_solid(1, 2.0, 2.0, 4.0).unwrap();
    let pl = Plane::from_normal(DVec3::new(0.0, 0.0, 1.0), DVec3::Z);
    let (top, bot) = split(&b, 2, &pl).unwrap();
    let (top, bot) = (top.unwrap(), bot.unwrap());
    assert_valid(&top);
    assert_valid(&bot);
    assert!(rel_eq(top.volume(), 12.0, 1e-12));
    assert!(rel_eq(bot.volume(), 4.0, 1e-12));
    assert!(top.face(FaceTag::new(2, Role::Split, 0, 0)).is_some());
    assert_eq!(top.faces.len(), 6);
    let c = primitives::cylinder(1, 1.0, 2.0).unwrap();
    let (a, b2) = split(&c, 2, &Plane::new(DVec3::ZERO, DVec3::new(1.0, 0.0, 1.0), DVec3::Y)).unwrap();
    let (a, b2) = (a.unwrap(), b2.unwrap());
    assert_valid(&a);
    assert_valid(&b2);
    assert!(rel_eq(a.volume() + b2.volume(), c.volume(), 1e-9));
    // Plane missing the body.
    let (f, k) = split(&c, 2, &Plane::from_normal(DVec3::new(0.0, 0.0, 10.0), DVec3::Z)).unwrap();
    assert!(f.is_none() && k.is_some());
    let _ = PI;
}

#[test]
fn split_through_hole_ring() {
    let r = cad_geom::Region2 { outer: circle_loop(0.0, 0.0, 3.0, 1), holes: vec![circle_loop(0.0, 0.0, 1.0, 2)] };
    let s = extrude(1, &Plane::XY, &[r], DVec3::Z, 0.0, 1.0, 0.0).unwrap();
    let (a, b) = split(&s, 2, &Plane::YZ).unwrap();
    let (a, b) = (a.unwrap(), b.unwrap());
    assert_valid(&a);
    assert_valid(&b);
    assert!(rel_eq(a.volume(), s.volume() / 2.0, 1e-3));
    // Two separate cut faces (component disambiguation keeps tags unique).
    assert_eq!(a.faces.iter().filter(|f| f.tag.role == Role::Split).count(), 2);
}
