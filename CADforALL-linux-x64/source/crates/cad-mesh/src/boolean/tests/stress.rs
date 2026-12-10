use super::ngon_area;
use crate::primitives::{cuboid, cylinder, cylinder_between};
use crate::{boolean, topology, BoolOp};
use cad_core::DVec3;

#[test]
fn drill_twenty_holes_sequentially() {
    let mut part = cuboid(DVec3::ZERO, DVec3::new(50.0, 40.0, 10.0));
    let mut expected = 50.0 * 40.0 * 10.0;
    let segs = 20;
    for i in 0..20 {
        let (ix, iy) = (i % 5, i / 5);
        let c = DVec3::new(6.0 + ix as f64 * 9.5, 6.0 + iy as f64 * 9.3, -1.0);
        let r = 2.0 + 0.1 * (i % 3) as f64;
        let drill = cylinder(c, r, 12.0, segs);
        part = boolean(&part, &drill, BoolOp::Difference).expect("drill");
        expected -= ngon_area(r, segs) * 10.0;
        assert!(topology::is_closed(&part), "hole {i}: not closed");
        assert!(topology::is_manifold(&part), "hole {i}: not manifold");
        assert!((part.volume() - expected).abs() < 1e-6, "hole {i}: {} vs {expected}", part.volume());
    }
}

#[test]
fn overlapping_holes_and_cross_drills() {
    let mut part = cuboid(DVec3::ZERO, DVec3::new(20.0, 20.0, 20.0));
    let tools = [
        cylinder(DVec3::new(10.0, 10.0, -1.0), 4.0, 22.0, 32),
        cylinder_between(DVec3::new(-1.0, 10.0, 10.0), DVec3::new(21.0, 10.0, 10.0), 3.0, 28),
        cylinder_between(DVec3::new(10.0, -1.0, 10.0), DVec3::new(10.0, 21.0, 10.0), 3.0, 28),
        cylinder(DVec3::new(13.0, 10.0, -1.0), 4.0, 22.0, 32),
        cuboid(DVec3::new(-1.0, -1.0, 15.0), DVec3::new(21.0, 5.0, 21.0)),
    ];
    let mut prev = part.volume();
    for (i, t) in tools.iter().enumerate() {
        let inter = boolean(&part, t, BoolOp::Intersection).expect("inter");
        part = boolean(&part, t, BoolOp::Difference).expect("diff");
        assert!(topology::is_closed(&part), "tool {i} not closed");
        assert!(topology::is_closed(&inter), "tool {i} intersection not closed");
        assert!((part.volume() + inter.volume() - prev).abs() < 1e-6, "tool {i}");
        prev = part.volume();
    }
}

#[test]
fn repeated_unions_of_grid_boxes() {
    // Boxes touching / overlapping on shared planes: lots of coplanar work.
    let mut acc = cuboid(DVec3::ZERO, DVec3::ONE);
    for i in 1..8 {
        let x = i as f64 * 0.5;
        let b = cuboid(DVec3::new(x, 0.0, 0.0), DVec3::new(x + 1.0, 1.0, 1.0));
        acc = boolean(&acc, &b, BoolOp::Union).unwrap();
        assert!(topology::is_closed(&acc), "step {i}");
        assert!((acc.volume() - (x + 1.0)).abs() < 1e-9, "step {i}: {}", acc.volume());
    }
    assert!((acc.area() - (4.5 * 4.0 + 2.0)).abs() < 1e-9);
}
