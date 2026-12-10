//! Near-degenerate inputs: rotated coplanar configurations (floating-point
//! noise), tiny offsets below / above tolerance, randomised sequences.

use super::check;
use crate::primitives::{cuboid, cylinder, sphere};
use crate::transform::{rotated, translated};
use crate::{boolean, topology, BoolOp, Mesh};
use cad_core::DVec3;

fn v(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x, y, z)
}

fn rot(m: &Mesh) -> Mesh {
    rotated(m, v(0.3, -0.2, 0.1), v(0.36, 0.48, 0.8), 0.913)
}

#[test]
fn rotated_coplanar_cases() {
    let a = rot(&cuboid(v(0., 0., 0.), v(2., 1., 1.)));
    let b = rot(&cuboid(v(1., 0., 0.), v(3., 1., 1.)));
    check(&a, &b, BoolOp::Union, 3.0, 1e-9);
    check(&a, &b, BoolOp::Intersection, 1.0, 1e-9);
    check(&a, &b, BoolOp::Difference, 1.0, 1e-9);
    let p = rot(&cuboid(v(0.5, 0.2, 0.4), v(1.5, 0.8, 1.0)));
    check(&a, &p, BoolOp::Difference, 2.0 - 0.36, 1e-9);
}

#[test]
fn offsets_below_and_above_tolerance() {
    let a = cuboid(v(0., 0., 0.), v(10., 10., 10.));
    // 1e-13 is far below tolerance (1e-9 * diag): treated as flush.
    let b = cuboid(v(2., 2., 5.), v(4., 4., 10.0 + 1e-13));
    check(&a, &b, BoolOp::Difference, 1000.0 - 20.0, 1e-9);
    let b = cuboid(v(10.0 - 1e-13, 2., 2.), v(12., 4., 4.));
    check(&a, &b, BoolOp::Union, 1000.0 + 8.0, 1e-9);
    // A clearly resolvable small offset (1e-4) must be honoured.
    let b = cuboid(v(2., 2., 5.), v(4., 4., 10.0 - 1e-4));
    check(&a, &b, BoolOp::Difference, 1000.0 - 4.0 * (5.0 - 1e-4), 1e-9);
}

#[test]
fn random_box_unions_and_cuts() {
    // Deterministic LCG; coordinates on a coarse grid force many coincidences.
    let mut s: u64 = 12345;
    let mut rnd = |n: u64| {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((s >> 33) % n) as f64
    };
    let mut acc = cuboid(v(0., 0., 0.), v(8., 8., 8.));
    for i in 0..25 {
        let lo = v(rnd(8), rnd(8), rnd(8)) - v(1., 1., 1.);
        let hi = lo + v(1.0 + rnd(4), 1.0 + rnd(4), 1.0 + rnd(4));
        let b = cuboid(lo, hi);
        let op = if i % 3 == 0 { BoolOp::Union } else { BoolOp::Difference };
        let inter = boolean(&acc, &b, BoolOp::Intersection).unwrap();
        let before = acc.volume();
        acc = boolean(&acc, &b, op).unwrap();
        assert!(topology::is_closed(&acc), "step {i} not closed");
        assert!(topology::is_closed(&inter), "step {i} intersection not closed");
        let expect = match op {
            BoolOp::Union => before + b.volume() - inter.volume(),
            _ => before - inter.volume(),
        };
        assert!((acc.volume() - expect).abs() < 1e-9, "step {i}: {} vs {expect}", acc.volume());
    }
}

#[test]
fn rotated_cylinder_cuts_accumulate() {
    let mut part = sphere(DVec3::ZERO, 5.0, 32, 16);
    let mut vol = part.volume();
    for i in 0..8 {
        let ang = i as f64 * 0.7;
        let c = rotated(&translated(&cylinder(v(1.5, 0., -6.), 1.0, 12.0, 18), v(0., 0., 0.)), DVec3::ZERO, v(ang.cos(), ang.sin(), 0.3).normalize(), 0.4 + i as f64 * 0.37);
        let inter = boolean(&part, &c, BoolOp::Intersection).unwrap();
        part = boolean(&part, &c, BoolOp::Difference).unwrap();
        assert!(topology::is_closed(&part), "cut {i} not closed");
        assert!(topology::is_closed(&inter), "cut {i} inter not closed");
        assert!((part.volume() + inter.volume() - vol).abs() < 1e-7, "cut {i}");
        vol = part.volume();
    }
}

/// Heavier randomised fuzz (run with `cargo test -p cad-mesh -- --ignored`).
#[test]
#[ignore]
fn fuzz_random_solids() {
    let mut s: u64 = 987654321;
    let mut rnd = move || {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (s >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut fails = Vec::new();
    for i in 0..600 {
        let a = rotated(&cuboid(v(0., 0., 0.), v(4., 3., 2.)), DVec3::ZERO, v(rnd(), rnd(), rnd() + 0.1).normalize(), rnd() * 3.0);
        let snap = |x: f64| (x * 4.0).round() / 4.0;
        let b = match i % 3 {
            0 => {
                let lo = v(snap(rnd() * 3.0), snap(rnd() * 3.0), snap(rnd() * 2.0)) - v(1., 1., 1.);
                cuboid(lo, lo + v(snap(rnd() * 3.0), snap(rnd() * 3.0), snap(rnd() * 3.0)) + v(0.25, 0.25, 0.25))
            }
            1 => cylinder(v(rnd() * 3.0, rnd() * 2.0, -2.0), 0.3 + rnd(), 3.0 + rnd() * 4.0, 7 + (rnd() * 20.0) as usize),
            _ => rotated(&a, v(2., 1.5, 1.), v(0., 0., 1.), std::f64::consts::FRAC_PI_2 * (rnd() * 4.0).floor()),
        };
        let (va, vb) = (a.volume(), b.volume());
        let res: Vec<_> = [BoolOp::Union, BoolOp::Intersection, BoolOp::Difference]
            .iter()
            .map(|&op| boolean(&a, &b, op).unwrap())
            .collect();
        let ok_closed = res.iter().all(topology::is_closed);
        let (u, it, d) = (res[0].volume(), res[1].volume(), res[2].volume());
        let ok_vol = (u + it - va - vb).abs() < 1e-7 && (d + it - va).abs() < 1e-7;
        if !(ok_closed && ok_vol) {
            fails.push((i, ok_closed, u, it, d, va, vb));
        }
    }
    assert!(fails.is_empty(), "{} failures: {:?}", fails.len(), &fails[..fails.len().min(10)]);
}

#[test]
fn nearly_coincident_surfaces() {
    // Every facet nearly coplanar with a facet of the other solid.
    for ang in [1e-12, 1e-8, 1e-5] {
        let a = cylinder(v(0., 0., 0.), 2.0, 3.0, 24);
        let b = rotated(&a, DVec3::ZERO, DVec3::Z, ang);
        for op in [BoolOp::Union, BoolOp::Intersection, BoolOp::Difference] {
            let r = boolean(&a, &b, op).unwrap();
            assert!(topology::is_closed(&r), "ang {ang} {op:?} not closed");
            let want = if op == BoolOp::Difference { 0.0 } else { a.volume() };
            assert!((r.volume() - want).abs() < 1e-3, "ang {ang} {op:?}: {}", r.volume());
        }
    }
}
