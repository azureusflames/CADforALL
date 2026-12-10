mod common;
use cad_core::{DVec3, Plane};
use cad_geom::Curve3;
use cad_kernel::*;
use common::*;
use std::f64::consts::PI;

#[test]
fn sweep_square_along_l_path() {
    let path = vec![
        Curve3::Line { a: DVec3::ZERO, b: DVec3::new(0.0, 0.0, 10.0) },
        Curve3::Line { a: DVec3::new(0.0, 0.0, 10.0), b: DVec3::new(10.0, 0.0, 10.0) },
    ];
    let s = sweep(4, &Plane::XY, &[rect(-1.0, -1.0, 1.0, 1.0)], &path, false, 0.0).unwrap();
    assert_valid(&s);
    assert!(rel_eq(s.volume(), 4.0 * 20.0, 1e-9), "{}", s.volume());
    let bb = s.bbox();
    assert!((bb.max.x - 10.0).abs() < 1e-9 && (bb.max.z - 11.0).abs() < 1e-9);
    // Reversed / unordered path input gives the same body.
    let rev = vec![path[1].reversed(), path[0].reversed()];
    let s2 = sweep(4, &Plane::XY, &[rect(-1.0, -1.0, 1.0, 1.0)], &rev, false, 0.0);
    assert!(s2.is_ok());
}

#[test]
fn sweep_circle_along_arc_is_torus_segment() {
    // Quarter circle path of radius 10 in the XZ plane starting at origin going +Z.
    let path = vec![Curve3::Arc { center: DVec3::new(10.0, 0.0, 0.0), normal: DVec3::Y, x_dir: DVec3::NEG_X, radius: 10.0, sweep: PI / 2.0 }];
    assert!(path[0].tangent_at(0.0).abs_diff_eq(DVec3::Z, 1e-9));
    let s = sweep(4, &Plane::XY, &[circle(0.0, 0.0, 1.0)], &path, false, 0.0).unwrap();
    assert_valid(&s);
    let expect = PI * 1.0 * 10.0 * PI / 2.0;
    assert!(rel_eq(s.volume(), expect, 6e-3), "{} vs {expect}", s.volume());
}

#[test]
fn sweep_with_twist_and_straight_path() {
    let path = vec![Curve3::Line { a: DVec3::ZERO, b: DVec3::new(0.0, 0.0, 10.0) }];
    let s = sweep(4, &Plane::XY, &[rect(-1.0, -1.0, 1.0, 1.0)], &path, false, 0.0).unwrap();
    assert!(rel_eq(s.volume(), 40.0, 1e-12));
    assert!(s.exact);
    let path2 = vec![
        Curve3::Line { a: DVec3::ZERO, b: DVec3::new(0.0, 0.0, 5.0) },
        Curve3::Line { a: DVec3::new(0.0, 0.0, 5.0), b: DVec3::new(0.0, 0.0, 10.0) },
    ];
    let t = sweep(4, &Plane::XY, &[circle(0.0, 0.0, 1.0)], &path2, false, PI).unwrap();
    assert_valid(&t);
    assert!(rel_eq(t.volume(), PI * 10.0, 3e-3));
}

#[test]
fn closed_path_ring() {
    let path = vec![Curve3::circle(DVec3::new(5.0, 0.0, 0.0), DVec3::Y, 5.0)];
    // Profile on XY plane at origin: the circle passes through origin with tangent along Z.
    let s = sweep(4, &Plane::XY, &[circle(0.0, 0.0, 1.0)], &path, false, 0.0).unwrap();
    assert_valid(&s);
    assert!(rel_eq(s.volume(), 2.0 * PI * PI * 5.0, 8e-3), "{}", s.volume());
    assert!(sweep(4, &Plane::XY, &[circle(0.0, 0.0, 1.0)], &[], false, 0.0).is_err());
}
