use super::{check, ngon_area};
use crate::primitives::{cuboid, cylinder, sphere};
use crate::{boolean, BoolOp, Mesh};
use cad_core::DVec3;

fn v(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x, y, z)
}

#[test]
fn overlapping_cubes_all_ops() {
    let a = cuboid(v(0., 0., 0.), v(2., 2., 2.));
    let b = cuboid(v(1., 1., 1.), v(3., 3., 3.));
    check(&a, &b, BoolOp::Union, 15.0, 1e-9);
    check(&a, &b, BoolOp::Intersection, 1.0, 1e-9);
    check(&a, &b, BoolOp::Difference, 7.0, 1e-9);
    check(&b, &a, BoolOp::Difference, 7.0, 1e-9);
}

#[test]
fn rotated_cubes() {
    let a = cuboid(v(-1., -1., -1.), v(1., 1., 1.));
    let b = crate::transform::rotated(&a, DVec3::ZERO, v(1., 2., 3.).normalize(), 0.7);
    let i = check(&a, &b, BoolOp::Intersection, 0.0, 10.0);
    let u = check(&a, &b, BoolOp::Union, 0.0, 100.0);
    let d = check(&a, &b, BoolOp::Difference, 0.0, 10.0);
    // Inclusion-exclusion.
    assert!((u.volume() + i.volume() - 16.0).abs() < 1e-9);
    assert!((d.volume() + i.volume() - 8.0).abs() < 1e-9);
}

#[test]
fn cube_minus_cylinder_through_hole() {
    let a = cuboid(v(-5., -5., -5.), v(5., 5., 5.));
    let c = cylinder(v(0., 0., -7.), 2.0, 14.0, 32);
    let hole = ngon_area(2.0, 32) * 10.0;
    let r = check(&a, &c, BoolOp::Difference, 1000.0 - hole, 1e-8);
    // Face ids preserved: box faces 0..5 plus the cylinder side (2 of B -> also id 2).
    assert!(r.face_ids.iter().all(|&f| f <= 5));
    check(&a, &c, BoolOp::Intersection, hole, 1e-8);
    check(&a, &c, BoolOp::Union, 1000.0 + ngon_area(2.0, 32) * 4.0, 1e-8);
}

#[test]
fn blind_hole_and_skew_cylinder() {
    let a = cuboid(v(-5., -5., -5.), v(5., 5., 5.));
    let c = cylinder(v(1., 0.5, 2.), 1.5, 10.0, 24);
    check(&a, &c, BoolOp::Difference, 1000.0 - ngon_area(1.5, 24) * 3.0, 1e-8);
    let s = crate::primitives::cylinder_between(v(-8., -1., -2.), v(8., 2., 1.5), 1.0, 20);
    let i = boolean(&a, &s, BoolOp::Intersection).unwrap();
    let d = check(&a, &s, BoolOp::Difference, 0.0, 2000.0);
    assert!(crate::topology::is_closed(&i));
    assert!((i.volume() + d.volume() - 1000.0).abs() < 1e-8);
}

#[test]
fn nested_and_disjoint() {
    let a = cuboid(v(0., 0., 0.), v(10., 10., 10.));
    let inner = cuboid(v(2., 2., 2.), v(4., 4., 4.));
    check(&a, &inner, BoolOp::Union, 1000.0, 1e-9);
    check(&a, &inner, BoolOp::Intersection, 8.0, 1e-9);
    let d = check(&a, &inner, BoolOp::Difference, 992.0, 1e-9);
    assert_eq!(crate::topology::split_components(&d).len(), 2);
    check(&inner, &a, BoolOp::Difference, 0.0, 1e-12);
    let far = cuboid(v(20., 0., 0.), v(21., 1., 1.));
    check(&a, &far, BoolOp::Union, 1001.0, 1e-9);
    check(&a, &far, BoolOp::Difference, 1000.0, 1e-9);
    let e = boolean(&a, &far, BoolOp::Intersection).unwrap();
    assert!(e.is_empty());
    // Bounding boxes overlap but solids do not.
    let s = sphere(v(9.9, 9.9, 15.0), 1.0, 16, 8);
    let e = boolean(&a, &s, BoolOp::Intersection).unwrap();
    assert!(e.is_empty());
}

#[test]
fn identical_inputs() {
    let a = cuboid(v(0., 0., 0.), v(1., 2., 3.));
    check(&a, &a, BoolOp::Union, 6.0, 1e-12);
    check(&a, &a, BoolOp::Intersection, 6.0, 1e-12);
    let d = boolean(&a, &a, BoolOp::Difference).unwrap();
    assert!(d.is_empty(), "{} tris left", d.triangles.len());
    let s = sphere(DVec3::ZERO, 1.0, 16, 8);
    check(&s, &s, BoolOp::Union, s.volume(), 1e-12);
}

#[test]
fn empty_inputs() {
    let a = cuboid(v(0., 0., 0.), v(1., 1., 1.));
    let e = Mesh::new();
    assert!((boolean(&a, &e, BoolOp::Union).unwrap().volume() - 1.0).abs() < 1e-12);
    assert!((boolean(&e, &a, BoolOp::Union).unwrap().volume() - 1.0).abs() < 1e-12);
    assert!(boolean(&e, &a, BoolOp::Difference).unwrap().is_empty());
    assert!(boolean(&a, &e, BoolOp::Intersection).unwrap().is_empty());
}

#[test]
fn open_input_rejected() {
    let mut a = cuboid(v(0., 0., 0.), v(1., 1., 1.));
    a.triangles.pop();
    a.face_ids.pop();
    assert!(matches!(boolean(&a, &a, BoolOp::Union), Err(crate::MeshError::NotClosed)));
}

#[test]
fn spheres() {
    let a = sphere(v(0., 0., 0.), 1.0, 32, 16);
    let b = sphere(v(0.7, 0.3, 0.1), 1.0, 28, 14);
    let u = check(&a, &b, BoolOp::Union, 0.0, 100.0);
    let i = check(&a, &b, BoolOp::Intersection, 0.0, 100.0);
    let d = check(&a, &b, BoolOp::Difference, 0.0, 100.0);
    assert!((u.volume() + i.volume() - a.volume() - b.volume()).abs() < 1e-9);
    assert!((d.volume() + i.volume() - a.volume()).abs() < 1e-9);
}
