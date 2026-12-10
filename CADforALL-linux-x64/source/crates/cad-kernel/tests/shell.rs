mod common;
use cad_core::{FaceTag, Role};
use cad_geom::Surface;
use cad_kernel::*;
use common::*;
use std::f64::consts::PI;

#[test]
fn shell_box_open_top() {
    let b = primitives::box_solid(1, 10.0, 10.0, 10.0).unwrap();
    let top = FaceTag::new(1, Role::Primitive, 5, 0);
    let s = shell(&b, 2, &[top], 1.0, false).unwrap();
    assert_valid(&s);
    assert!(rel_eq(s.volume(), 1000.0 - 8.0 * 8.0 * 9.0, 1e-9), "{}", s.volume());
    assert!(s.face(top).is_none());
    // Inner bottom is an offset plane.
    let inner = s.faces.iter().filter(|f| f.tag.role == Role::ShellInner && f.tag.sub == 0).count();
    assert_eq!(inner, 5);
    let outward = shell(&b, 2, &[top], 1.0, true).unwrap();
    assert_valid(&outward);
    assert!(rel_eq(outward.volume(), 12.0 * 12.0 * 11.0 - 1000.0, 1e-9), "{}", outward.volume());
}

#[test]
fn shell_closed_hollow() {
    let b = primitives::box_solid(1, 4.0, 4.0, 4.0).unwrap();
    let s = shell(&b, 2, &[], 0.5, false).unwrap();
    assert_valid(&s);
    assert!(rel_eq(s.volume(), 64.0 - 27.0, 1e-9));
}

#[test]
fn shell_cylinder_cup() {
    let c = primitives::cylinder(1, 5.0, 10.0).unwrap();
    let s = shell(&c, 2, &[FaceTag::new(1, Role::Primitive, 2, 0)], 1.0, false).unwrap();
    assert_valid(&s);
    let expect = c.volume() * (1.0 - (16.0 * 9.0) / (25.0 * 10.0));
    assert!(rel_eq(s.volume(), expect, 2e-3), "{} vs {expect}", s.volume());
    let inner = s.faces.iter().find(|f| matches!(f.surface, Surface::Cylinder { radius, .. } if (radius - 4.0).abs() < 1e-9));
    assert!(inner.is_some());
    let _ = PI;
}

#[test]
fn shell_rejects_bad_input() {
    let b = primitives::box_solid(1, 1.0, 1.0, 1.0).unwrap();
    assert!(shell(&b, 2, &[], 0.0, false).is_err());
    assert!(shell(&b, 2, &[FaceTag::new(99, Role::Side, 0, 0)], 0.1, false).is_err());
}
