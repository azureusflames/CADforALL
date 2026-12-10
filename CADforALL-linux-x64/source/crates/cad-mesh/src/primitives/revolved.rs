//! Cylinders and frustums (faceted).

use crate::Mesh;
use cad_core::{DMat4, DVec3, Plane};
use std::f64::consts::TAU;

/// Frustum along +Z from `base` with bottom radius `r0`, top radius `r1`.
/// Face ids: 0 = bottom cap, 1 = top cap, 2 = side. A zero radius gives an apex.
pub fn frustum(base: DVec3, r0: f64, r1: f64, height: f64, segments: usize) -> Mesh {
    let n = segments.max(3);
    let mut m = Mesh::new();
    let ring = |m: &mut Mesh, r: f64, z: f64| -> Vec<u32> {
        if r <= 0.0 {
            m.positions.push(base + DVec3::new(0.0, 0.0, z));
            return vec![(m.positions.len() - 1) as u32; n];
        }
        (0..n)
            .map(|i| {
                let a = TAU * i as f64 / n as f64;
                m.positions.push(base + DVec3::new(r * a.cos(), r * a.sin(), z));
                (m.positions.len() - 1) as u32
            })
            .collect()
    };
    let bot = ring(&mut m, r0, 0.0);
    let top = ring(&mut m, r1, height);
    let push = |m: &mut Mesh, t: [u32; 3], f: u32| {
        if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
            m.triangles.push(t);
            m.face_ids.push(f);
        }
    };
    if r0 > 0.0 {
        m.positions.push(base);
        let c = (m.positions.len() - 1) as u32;
        for i in 0..n {
            push(&mut m, [c, bot[(i + 1) % n], bot[i]], 0);
        }
    }
    if r1 > 0.0 {
        m.positions.push(base + DVec3::new(0.0, 0.0, height));
        let c = (m.positions.len() - 1) as u32;
        for i in 0..n {
            push(&mut m, [c, top[i], top[(i + 1) % n]], 1);
        }
    }
    for i in 0..n {
        let j = (i + 1) % n;
        push(&mut m, [bot[i], bot[j], top[j]], 2);
        push(&mut m, [bot[i], top[j], top[i]], 2);
    }
    m
}

/// Cylinder along +Z. Face ids: 0 = bottom, 1 = top, 2 = side.
pub fn cylinder(base: DVec3, radius: f64, height: f64, segments: usize) -> Mesh {
    frustum(base, radius, radius, height, segments)
}

/// Cylinder from `p0` to `p1` (face ids as [`cylinder`]).
pub fn cylinder_between(p0: DVec3, p1: DVec3, radius: f64, segments: usize) -> Mesh {
    let axis = p1 - p0;
    let len = axis.length();
    let local = cylinder(DVec3::ZERO, radius, len, segments);
    let pl = Plane::from_normal(p0, axis);
    let m: DMat4 = pl.to_matrix();
    local.transformed(&m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn polygon_area(r: f64, n: usize) -> f64 {
        0.5 * n as f64 * r * r * (TAU / n as f64).sin()
    }

    #[test]
    fn cylinder_volume() {
        let m = cylinder(DVec3::ZERO, 2.0, 3.0, 24);
        assert!((m.volume() - polygon_area(2.0, 24) * 3.0).abs() < 1e-9);
        assert!(crate::topology::is_closed(&m));
        let m2 = cylinder_between(DVec3::new(1.0, 1.0, 1.0), DVec3::new(4.0, 1.0, 1.0), 2.0, 24);
        assert!((m2.volume() - polygon_area(2.0, 24) * 3.0).abs() < 1e-9);
    }

    #[test]
    fn cone_closed() {
        let m = frustum(DVec3::ZERO, 1.0, 0.0, 2.0, 16);
        assert!(crate::topology::is_closed(&m));
        assert!((m.volume() - polygon_area(1.0, 16) * 2.0 / 3.0).abs() < 1e-9);
    }
}
