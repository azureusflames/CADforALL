//! UV sphere.

use crate::Mesh;
use cad_core::DVec3;
use std::f64::consts::{PI, TAU};

/// UV sphere with `segments` around and `rings` from pole to pole. Face id 0.
pub fn sphere(center: DVec3, radius: f64, segments: usize, rings: usize) -> Mesh {
    let (ns, nr) = (segments.max(3), rings.max(2));
    let mut m = Mesh::new();
    m.positions.push(center + DVec3::new(0.0, 0.0, -radius));
    for r in 1..nr {
        let phi = -PI / 2.0 + PI * r as f64 / nr as f64;
        for s in 0..ns {
            let th = TAU * s as f64 / ns as f64;
            m.positions.push(center + radius * DVec3::new(phi.cos() * th.cos(), phi.cos() * th.sin(), phi.sin()));
        }
    }
    m.positions.push(center + DVec3::new(0.0, 0.0, radius));
    let top = (m.positions.len() - 1) as u32;
    let idx = |r: usize, s: usize| (1 + (r - 1) * ns + s % ns) as u32;
    for s in 0..ns {
        m.triangles.push([0, idx(1, s + 1), idx(1, s)]);
        m.triangles.push([top, idx(nr - 1, s), idx(nr - 1, s + 1)]);
    }
    for r in 1..nr - 1 {
        for s in 0..ns {
            let (a, b, c, d) = (idx(r, s), idx(r, s + 1), idx(r + 1, s + 1), idx(r + 1, s));
            m.triangles.push([a, b, c]);
            m.triangles.push([a, c, d]);
        }
    }
    m.face_ids = vec![0; m.triangles.len()];
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sphere_is_closed_and_close_to_analytic() {
        let m = sphere(DVec3::ZERO, 1.0, 48, 24);
        assert!(crate::topology::is_closed(&m));
        let v = m.volume();
        assert!(v > 0.0 && (v - 4.0 / 3.0 * PI).abs() < 0.05, "{v}");
    }
}
