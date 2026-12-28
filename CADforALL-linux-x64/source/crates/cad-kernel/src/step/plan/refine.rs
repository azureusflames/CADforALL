//! Moving mesh points onto the exact surfaces.
//!
//! Boolean intersection vertices lie on the *facets* of both operands, not
//! on their exact surfaces (deviation up to the build chord tolerance).
//! Before an edge curve is fitted its points are projected onto the
//! intersection of the adjacent exact surfaces.

use cad_core::DVec3;
use cad_geom::Surface;

/// Closest point on `s` and the unit normal there.
pub fn foot(s: &Surface, p: DVec3) -> Option<(DVec3, DVec3)> {
    let (u, v) = s.project(p)?;
    let q = s.eval(u, v);
    let mut n = s.normal(u, v);
    if n.length_squared() < 0.5 {
        // Singular point (pole / apex): use the direction to the point.
        n = (p - q).normalize_or_zero();
    }
    Some((q, n))
}

/// Distance from `p` to `s` (infinite for faceted surfaces).
pub fn dist(s: &Surface, p: DVec3) -> f64 {
    s.distance(p).unwrap_or(f64::INFINITY)
}

/// Project `p` onto the intersection of all `surfs` (one or more).
/// Transverse pairs use the linearised constraint step (Newton-like),
/// near-tangent ones alternate projections. Returns the refined point and
/// the largest remaining distance to any surface.
pub fn onto_all(surfs: &[&Surface], p: DVec3) -> (DVec3, f64) {
    let mut x = p;
    for _ in 0..40 {
        let mut feet = Vec::with_capacity(surfs.len());
        for s in surfs {
            match foot(s, x) {
                Some(f) => feet.push(f),
                None => return (p, f64::INFINITY),
            }
        }
        let worst = feet.iter().map(|(q, _)| (*q - x).length()).fold(0.0, f64::max);
        if worst < 1e-12 * (1.0 + x.length()) {
            break;
        }
        x = step(x, &feet);
    }
    let err = surfs.iter().map(|s| dist(s, x)).fold(0.0, f64::max);
    (x, err)
}

/// One step: minimal-norm move satisfying the linearised constraints
/// n_i · (x' − q_i) = 0 via rank-aware Moore-Penrose solve.
fn step(x: DVec3, feet: &[(DVec3, DVec3)]) -> DVec3 {
    let cons: Vec<(DVec3, f64)> = feet.iter().map(|(q, n)| (*n, n.dot(*q - x))).collect();
    // Relative threshold 2.5e-3 matches ~0.05 rad near-tangent angle cutoff.
    let (d, rank) = crate::ops::linsolve::min_norm_offset_ranked(&cons, 2.5e-3);
    if rank <= 1 && feet.len() > 1 {
        // Near-tangent surfaces: plain averaging of the feet converges
        // cleanly where the linearisation is nearly rank-1.
        return feet.iter().map(|(q, _)| *q).sum::<DVec3>() / feet.len() as f64;
    }
    x + d
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_core::{Axis, Plane};

    #[test]
    fn sphere_cylinder_intersection() {
        let sph = Surface::sphere(DVec3::ZERO, 10.0);
        let cyl = Surface::cylinder(Axis::new(DVec3::ZERO, DVec3::Z), 6.0);
        let (x, err) = onto_all(&[&sph, &cyl], DVec3::new(6.1, 0.2, 7.9));
        assert!(err < 1e-10, "{err}");
        assert!((x.z - 8.0).abs() < 1e-9);
        let pl = Surface::Plane(Plane::XY);
        let (x, err) = onto_all(&[&sph, &cyl, &pl], DVec3::new(6.1, 0.2, 0.3));
        // Three surfaces without a common point: best effort, finite.
        assert!(x.is_finite() && err.is_finite());
    }
}
