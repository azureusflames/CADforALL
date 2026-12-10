//! Small geometric fits used to infer mate connectors from display meshes:
//! planes from triangle sets, cylinders from triangle sets, circles from
//! edge polylines.

use cad_core::{any_perpendicular, DMat3, DVec2, DVec3};

/// Triangle as three positions.
pub type Tri = [DVec3; 3];

/// Relative tolerance for "all normals equal" / "on the circle".
const NORMAL_TOL: f64 = 1e-3;
const CIRCLE_TOL: f64 = 0.02;

fn area_normal(t: &Tri) -> DVec3 {
    (t[1] - t[0]).cross(t[2] - t[0]) * 0.5
}

/// Area-weighted centroid and unit normal if all triangles are coplanar
/// (same normal and same plane offset within tolerance).
pub fn fit_plane(tris: &[Tri]) -> Option<(DVec3, DVec3)> {
    let mut n_sum = DVec3::ZERO;
    let mut c_sum = DVec3::ZERO;
    let mut a_sum = 0.0;
    for t in tris {
        let an = area_normal(t);
        let a = an.length();
        n_sum += an;
        c_sum += (t[0] + t[1] + t[2]) / 3.0 * a;
        a_sum += a;
    }
    if a_sum <= 1e-18 || n_sum.length() < 1e-18 {
        return None;
    }
    let n = n_sum.normalize();
    let c = c_sum / a_sum;
    let size = tris.iter().flat_map(|t| t.iter()).map(|p| (*p - c).length()).fold(0.0, f64::max).max(1e-9);
    for t in tris {
        let an = area_normal(t);
        if an.length() > 1e-18 * a_sum && an.normalize().dot(n) < 1.0 - NORMAL_TOL {
            return None;
        }
        if t.iter().any(|p| (*p - c).dot(n).abs() > NORMAL_TOL * size) {
            return None;
        }
    }
    Some((c, n))
}

/// Algebraic (Kåsa) circle fit in 2D: returns (center, radius).
pub fn fit_circle_2d(pts: &[DVec2]) -> Option<(DVec2, f64)> {
    if pts.len() < 3 {
        return None;
    }
    // Shift to the mean for conditioning.
    let m = pts.iter().copied().sum::<DVec2>() / pts.len() as f64;
    let (mut sxx, mut sxy, mut syy, mut sx, mut sy) = (0.0, 0.0, 0.0, 0.0, 0.0);
    let (mut bx, mut by, mut b1) = (0.0, 0.0, 0.0);
    for p in pts {
        let q = *p - m;
        let z = q.length_squared();
        sxx += q.x * q.x;
        sxy += q.x * q.y;
        syy += q.y * q.y;
        sx += q.x;
        sy += q.y;
        bx -= z * q.x;
        by -= z * q.y;
        b1 -= z;
    }
    let n = pts.len() as f64;
    let a = DMat3::from_cols(DVec3::new(sxx, sxy, sx), DVec3::new(sxy, syy, sy), DVec3::new(sx, sy, n));
    if a.determinant().abs() < 1e-24 * (sxx + syy).powi(3).max(1e-300) {
        return None;
    }
    let sol = a.inverse() * DVec3::new(bx, by, b1);
    let c = DVec2::new(-sol.x / 2.0, -sol.y / 2.0);
    let r2 = c.length_squared() - sol.z;
    if r2 <= 0.0 || !r2.is_finite() {
        return None;
    }
    Some((c + m, r2.sqrt()))
}

/// Max relative deviation of points from a circle.
fn circle_error(pts: &[DVec2], c: DVec2, r: f64) -> f64 {
    pts.iter().map(|p| ((*p - c).length() - r).abs() / r).fold(0.0, f64::max)
}

/// Orthonormal basis (u, v) perpendicular to `n`.
pub fn basis(n: DVec3) -> (DVec3, DVec3) {
    let u = any_perpendicular(n).normalize();
    (u, n.cross(u))
}

/// Circle through a 3D polyline: (center, unit axis, radius). The axis follows
/// the polyline's winding (right-hand rule). `None` for lines or non-circles.
pub fn fit_circle_3d(pts: &[DVec3]) -> Option<(DVec3, DVec3, f64)> {
    if pts.len() < 3 {
        return None;
    }
    let c0 = pts.iter().copied().sum::<DVec3>() / pts.len() as f64;
    // Newell-style normal from consecutive cross products about the centroid.
    let mut n = DVec3::ZERO;
    for w in pts.windows(2) {
        n += (w[0] - c0).cross(w[1] - c0);
    }
    let size = pts.iter().map(|p| (*p - c0).length()).fold(0.0, f64::max);
    if size < 1e-12 || n.length() < 1e-9 * size * size {
        return None;
    }
    let n = n.normalize();
    if pts.iter().any(|p| (*p - c0).dot(n).abs() > CIRCLE_TOL * size) {
        return None;
    }
    let (u, v) = basis(n);
    let p2: Vec<DVec2> = pts.iter().map(|p| DVec2::new((*p - c0).dot(u), (*p - c0).dot(v))).collect();
    let (c, r) = fit_circle_2d(&p2)?;
    if circle_error(&p2, c, r) > CIRCLE_TOL || r > 1e3 * size {
        return None;
    }
    Some((c0 + u * c.x + v * c.y, n, r))
}

/// Cylinder through a triangle set: (point on axis, unit axis, radius, axial
/// extent [min, max] measured from the point). `None` if not a cylinder.
pub fn fit_cylinder(tris: &[Tri]) -> Option<(DVec3, DVec3, f64, [f64; 2])> {
    let normals: Vec<DVec3> = tris.iter().map(area_normal).filter(|n| n.length() > 1e-18).map(|n| n.normalize()).collect();
    if normals.len() < 3 {
        return None;
    }
    // Axis = cross of the first normal with the one most perpendicular to it.
    let first = normals[0];
    let far = normals.iter().copied().max_by(|a, b| a.cross(first).length().total_cmp(&b.cross(first).length()))?;
    let axis = first.cross(far);
    if axis.length() < 1e-3 {
        return None;
    }
    let axis = axis.normalize();
    if normals.iter().any(|n| n.dot(axis).abs() > 0.02) {
        return None;
    }
    let pts: Vec<DVec3> = tris.iter().flat_map(|t| t.iter().copied()).collect();
    let o = pts.iter().copied().sum::<DVec3>() / pts.len() as f64;
    let (u, v) = basis(axis);
    let p2: Vec<DVec2> = pts.iter().map(|p| DVec2::new((*p - o).dot(u), (*p - o).dot(v))).collect();
    let (c, r) = fit_circle_2d(&p2)?;
    if circle_error(&p2, c, r) > CIRCLE_TOL {
        return None;
    }
    let center = o + u * c.x + v * c.y;
    let (lo, hi) = pts.iter().map(|p| (*p - center).dot(axis)).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), t| (a.min(t), b.max(t)));
    Some((center, axis, r, [lo, hi]))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Open cylinder side triangles: axis Z through `c`, radius r, height h.
    pub fn cylinder_tris(c: DVec3, r: f64, h: f64, n: usize) -> Vec<Tri> {
        let p = |k: usize, z: f64| {
            let a = k as f64 / n as f64 * std::f64::consts::TAU;
            c + DVec3::new(r * a.cos(), r * a.sin(), z)
        };
        (0..n).flat_map(|k| [[p(k, 0.0), p(k + 1, 0.0), p(k + 1, h)], [p(k, 0.0), p(k + 1, h), p(k, h)]]).collect()
    }

    #[test]
    fn plane_fit() {
        let t = [[DVec3::ZERO, DVec3::X * 2.0, DVec3::new(2.0, 2.0, 0.0)], [DVec3::ZERO, DVec3::new(2.0, 2.0, 0.0), DVec3::Y * 2.0]];
        let (c, n) = fit_plane(&t).unwrap();
        assert!((c - DVec3::new(1.0, 1.0, 0.0)).length() < 1e-12);
        assert!((n - DVec3::Z).length() < 1e-12);
        let bent = [t[0], [DVec3::ZERO, DVec3::new(2.0, 2.0, 0.0), DVec3::new(0.0, 2.0, 1.0)]];
        assert!(fit_plane(&bent).is_none());
    }

    #[test]
    fn circle_fits() {
        let pts: Vec<DVec3> = (0..=24).map(|k| {
            let a = k as f64 / 24.0 * std::f64::consts::TAU;
            DVec3::new(3.0 + 5.0 * a.cos(), -1.0, 2.0 + 5.0 * a.sin())
        }).collect();
        let (c, n, r) = fit_circle_3d(&pts).unwrap();
        assert!((c - DVec3::new(3.0, -1.0, 2.0)).length() < 1e-9);
        assert!((r - 5.0).abs() < 1e-9);
        assert!((n.dot(DVec3::Y)).abs() > 1.0 - 1e-9);
        let line = [DVec3::ZERO, DVec3::X, DVec3::X * 2.0];
        assert!(fit_circle_3d(&line).is_none());
    }

    #[test]
    fn cylinder_fit() {
        let t = cylinder_tris(DVec3::new(1.0, 2.0, 3.0), 4.0, 10.0, 32);
        let (c, a, r, ext) = fit_cylinder(&t).unwrap();
        assert!((r - 4.0).abs() < 1e-9);
        assert!(a.dot(DVec3::Z).abs() > 1.0 - 1e-9);
        let foot = c + a * (ext[0] + ext[1]) * 0.5;
        assert!((foot - DVec3::new(1.0, 2.0, 8.0)).length() < 1e-9);
        assert!(fit_plane(&t).is_none());
    }
}
