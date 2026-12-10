use super::{check, ngon_area};
use crate::primitives::{cuboid, cylinder};
use crate::{boolean, BoolOp};
use cad_core::DVec3;

fn v(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x, y, z)
}

#[test]
fn boxes_side_by_side_union() {
    let a = cuboid(v(0., 0., 0.), v(1., 1., 1.));
    let b = cuboid(v(1., 0., 0.), v(2., 1., 1.));
    let u = check(&a, &b, BoolOp::Union, 2.0, 1e-12);
    // The shared wall disappears: area of a 2x1x1 box.
    assert!((u.area() - 10.0).abs() < 1e-12);
    let i = boolean(&a, &b, BoolOp::Intersection).unwrap();
    assert!(i.volume().abs() < 1e-12 && crate::topology::is_closed(&i));
    check(&a, &b, BoolOp::Difference, 1.0, 1e-12);
}

#[test]
fn boxes_partial_shared_face() {
    // B's -X face partially overlaps A's +X face, offset in y and z.
    let a = cuboid(v(0., 0., 0.), v(2., 2., 2.));
    let b = cuboid(v(2., 1., 0.5), v(3., 3., 1.5));
    let u = check(&a, &b, BoolOp::Union, 10.0, 1e-12);
    // 24 (A) + 10 (B) - 2 x 1 (shared unit square removed from both).
    assert!((u.area() - 32.0).abs() < 1e-9, "{}", u.area());
    check(&a, &b, BoolOp::Difference, 8.0, 1e-12);
}

#[test]
fn coplanar_overlapping_boxes() {
    // Same bottom and top planes, overlapping in x.
    let a = cuboid(v(0., 0., 0.), v(2., 1., 1.));
    let b = cuboid(v(1., 0., 0.), v(3., 1., 1.));
    check(&a, &b, BoolOp::Union, 3.0, 1e-12);
    check(&a, &b, BoolOp::Intersection, 1.0, 1e-12);
    check(&a, &b, BoolOp::Difference, 1.0, 1e-12);
    // Fully flush on four sides (a slab cut).
    let c = cuboid(v(0.5, 0., 0.), v(1.5, 1., 1.));
    let d = check(&a, &c, BoolOp::Difference, 1.0, 1e-12);
    assert_eq!(crate::topology::split_components(&d).len(), 2);
}

#[test]
fn flush_pocket_cut() {
    // Pocket whose top is flush with the part's top.
    let a = cuboid(v(0., 0., 0.), v(10., 10., 5.));
    let p = cuboid(v(2., 2., 3.), v(6., 7., 5.));
    let r = check(&a, &p, BoolOp::Difference, 500.0 - 40.0, 1e-9);
    // Top face loses the pocket opening (the pocket floor carries B's id).
    let top = crate::props::face_area(&r, 5);
    assert!((top - 80.0).abs() < 1e-9, "top area {top}");
    // Flush cylinder hole from the top.
    let c = cylinder(v(5., 5., 1.), 1.0, 4.0, 16);
    check(&a, &c, BoolOp::Difference, 500.0 - ngon_area(1.0, 16) * 4.0, 1e-9);
    // Union of a boss sitting exactly on the top face.
    let boss = cylinder(v(5., 5., 5.), 1.0, 2.0, 16);
    check(&a, &boss, BoolOp::Union, 500.0 + ngon_area(1.0, 16) * 2.0, 1e-9);
}

#[test]
fn coplanar_keeps_a_face_ids() {
    let a = cuboid(v(0., 0., 0.), v(2., 1., 1.));
    let mut b = cuboid(v(1., 0., 0.), v(3., 1., 1.));
    for f in &mut b.face_ids {
        *f += 100;
    }
    let u = boolean(&a, &b, BoolOp::Union).unwrap();
    // Overlap region of the bottom (z = 0, x in 1..2) must carry A's id 4.
    let fa = crate::props::area_by_face_id(&u);
    assert!((fa[&4] - 2.0).abs() < 1e-12, "{fa:?}");
    assert!((fa[&104] - 1.0).abs() < 1e-12, "{fa:?}");
}

#[test]
fn edge_on_edge_and_vertex_on_face() {
    let a = cuboid(v(0., 0., 0.), v(2., 2., 2.));
    // Shares the edge x=2,z=2 line region, touching only along an edge.
    let b = cuboid(v(2., 0., 2.), v(3., 2., 3.));
    // Touching along an edge: closed but inherently non-manifold.
    let u = boolean(&a, &b, BoolOp::Union).unwrap();
    assert!(crate::topology::is_closed(&u));
    assert!((u.volume() - 10.0).abs() < 1e-12);
    // Tetra-like: a rotated cube whose vertex pokes into A's top face centre exactly.
    let c = crate::transform::rotated(&cuboid(v(-0.5, -0.5, -0.5), v(0.5, 0.5, 0.5)), DVec3::ZERO, DVec3::X, std::f64::consts::FRAC_PI_4);
    let c = crate::transform::translated(&c, v(1., 1., 2.0 + 0.5f64.sqrt() - 0.3));
    let i = check(&a, &c, BoolOp::Intersection, 0.0, 1.0);
    let d = check(&a, &c, BoolOp::Difference, 0.0, 10.0);
    assert!((i.volume() + d.volume() - 8.0).abs() < 1e-9);
    // Cone apex exactly on A's top face (vertex on face), and poking in.
    let cone = crate::primitives::frustum(v(1., 1., 2.), 0.0, 0.8, 1.0, 12);
    let u = boolean(&a, &cone, BoolOp::Union).unwrap();
    assert!(crate::topology::is_closed(&u));
    assert!((u.volume() - 8.0 - cone.volume()).abs() < 1e-9);
    let cone = crate::primitives::frustum(v(1., 1., 1.5), 0.0, 0.8, 1.0, 12);
    let i = check(&a, &cone, BoolOp::Intersection, cone.volume() / 8.0, 1e-9);
    let d = check(&a, &cone, BoolOp::Difference, 8.0 - i.volume(), 1e-9);
    assert!(!d.is_empty());
}

#[test]
fn cylinder_sharing_cap_plane_and_seam() {
    // Two cylinders with identical tessellation, offset along the axis.
    let a = cylinder(v(0., 0., 0.), 1.0, 2.0, 24);
    let b = cylinder(v(0., 0., 1.), 1.0, 2.0, 24);
    let s = ngon_area(1.0, 24);
    check(&a, &b, BoolOp::Union, 3.0 * s, 1e-9);
    check(&a, &b, BoolOp::Intersection, s, 1e-9);
    check(&a, &b, BoolOp::Difference, s, 1e-9);
}
