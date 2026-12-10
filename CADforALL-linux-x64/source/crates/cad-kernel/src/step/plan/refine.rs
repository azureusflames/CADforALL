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
/// n_i · (x' − q_i) = 0 (Gram system over the well-conditioned normals).
fn step(x: DVec3, feet: &[(DVec3, DVec3)]) -> DVec3 {
    // Keep a well-conditioned subset of normals (≤ 3, pairwise not parallel).
    let mut sel: Vec<(DVec3, f64)> = Vec::new();
    for (q, n) in feet {
        let r = n.dot(*q - x);
        let ok = sel.iter().all(|(m, _)| m.cross(*n).length() > 0.05);
        if ok && sel.len() < 3 {
            sel.push((*n, r));
        }
    }
    if sel.len() < feet.len() {
        // Near-tangent surfaces: plain averaging of the feet converges
        // (slowly) where the linearisation is singular.
        let avg = feet.iter().map(|(q, _)| *q).sum::<DVec3>() / feet.len() as f64;
        if sel.len() <= 1 {
            return avg;
        }
    }
    let k = sel.len();
    let mut g = [[0.0f64; 3]; 3];
    let mut b = [0.0f64; 3];
    for i in 0..k {
        for j in 0..k {
            g[i][j] = sel[i].0.dot(sel[j].0);
        }
        b[i] = sel[i].1;
    }
    let lam = solve(&g, &b, k);
    let mut d = DVec3::ZERO;
    for i in 0..k {
        d += sel[i].0 * lam[i];
    }
    x + d
}

/// Solve the k×k system (k ≤ 3) by Gaussian elimination with pivoting.
fn solve(g: &[[f64; 3]; 3], b: &[f64; 3], k: usize) -> [f64; 3] {
    let mut a = *g;
    let mut r = *b;
    for c in 0..k {
        let p = (c..k).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs())).unwrap_or(c);
        a.swap(c, p);
        r.swap(c, p);
        if a[c][c].abs() < 1e-300 {
            return [0.0; 3];
        }
        for i in c + 1..k {
            let f = a[i][c] / a[c][c];
            for j in c..k {
                a[i][j] -= f * a[c][j];
            }
            r[i] -= f * r[c];
        }
    }
    let mut x = [0.0; 3];
    for i in (0..k).rev() {
        let s: f64 = (i + 1..k).map(|j| a[i][j] * x[j]).sum();
        x[i] = (r[i] - s) / a[i][i];
    }
    x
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
