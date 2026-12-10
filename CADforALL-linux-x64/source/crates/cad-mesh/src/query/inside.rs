//! Point containment: generalized winding number (robust, O(n)) and BVH ray
//! parity voting (fast).

use crate::geom::{ray_triangle, solid_angle};
use crate::{Bvh, Mesh};
use cad_core::DVec3;
use std::f64::consts::PI;

/// Generalized winding number of `p` w.r.t. the mesh (≈1 inside, ≈0
/// outside, ≈0.5 on the surface for closed outward meshes).
pub fn winding_number(mesh: &Mesh, p: DVec3) -> f64 {
    let mut s = 0.0;
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
        s += solid_angle(p, a, b, c);
    }
    s / (4.0 * PI)
}

/// True if `p` is inside the closed mesh (winding number > 0.5).
pub fn point_in_mesh(mesh: &Mesh, p: DVec3) -> bool {
    winding_number(mesh, p) > 0.5
}

const DIRS: [DVec3; 5] = [
    DVec3::new(0.5773, 0.5774, 0.5771),
    DVec3::new(-0.3411, 0.8217, 0.4566),
    DVec3::new(0.7121, -0.2337, -0.6620),
    DVec3::new(-0.6253, -0.4418, 0.6433),
    DVec3::new(0.1193, -0.9172, 0.3801),
];

/// Ray-parity containment test (majority over several skew rays).
pub fn point_in_mesh_fast(mesh: &Mesh, bvh: &Bvh, p: DVec3) -> bool {
    let mut votes = 0;
    for (i, d) in DIRS.iter().enumerate() {
        let mut n = 0u32;
        bvh.ray_visit(p, *d, f64::INFINITY, |t, tmax| {
            let [a, b, c] = mesh.triangle(t as usize);
            if let Some((dist, _, _)) = ray_triangle(p, *d, a, b, c)
                && dist > 0.0 {
                    n += 1;
                }
            tmax
        });
        if n % 2 == 1 {
            votes += 1;
        }
        // Early exit once a majority of 5 is decided.
        let left = DIRS.len() - i - 1;
        if votes >= 3 || votes + left < 3 {
            break;
        }
    }
    votes >= 3
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::{cuboid, sphere};

    #[test]
    fn inside_outside() {
        let m = cuboid(DVec3::ZERO, DVec3::ONE);
        assert!((winding_number(&m, DVec3::splat(0.5)) - 1.0).abs() < 1e-9);
        assert!(winding_number(&m, DVec3::splat(2.0)).abs() < 1e-9);
        let s = sphere(DVec3::ZERO, 1.0, 24, 12);
        let bvh = Bvh::from_mesh(&s);
        assert!(point_in_mesh_fast(&s, &bvh, DVec3::new(0.1, 0.2, 0.3)));
        assert!(!point_in_mesh_fast(&s, &bvh, DVec3::new(1.1, 0.2, 0.3)));
        assert!(point_in_mesh(&s, DVec3::ZERO));
    }
}
