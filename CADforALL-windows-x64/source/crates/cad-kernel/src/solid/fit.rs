//! Recognise exact lines and circular arcs in edge polylines.

use cad_core::DVec3;
use cad_geom::Curve3;
use std::f64::consts::TAU;

/// Fit a polyline with a line, circular arc / circle, or keep it as a polyline.
pub(crate) fn fit_curve(pts: &[DVec3], closed: bool) -> Curve3 {
    let n = pts.len();
    let scale = pts.iter().fold(0.0f64, |m, p| m.max((*p - pts[0]).length())).max(1e-9);
    let tol = scale * 1e-6 + 1e-9;
    if !closed && n >= 2 {
        let (a, b) = (pts[0], pts[n - 1]);
        let d = b - a;
        if d.length() > tol && pts.iter().all(|p| dist_to_line(*p, a, d) < tol) {
            return Curve3::Line { a, b };
        }
    }
    if (n >= 4 || (n == 3 && !closed))
        && let Some(c) = fit_arc(pts, closed, tol)
    {
        return c;
    }
    Curve3::Polyline(pts.to_vec())
}

fn dist_to_line(p: DVec3, a: DVec3, d: DVec3) -> f64 {
    (p - a).cross(d).length() / d.length()
}

fn circumcenter(a: DVec3, b: DVec3, c: DVec3) -> Option<(DVec3, DVec3)> {
    let ab = b - a;
    let ac = c - a;
    let n = ab.cross(ac);
    let nn = n.length_squared();
    if nn < 1e-24 * ab.length_squared().max(1e-300) * ac.length_squared().max(1e-300) {
        return None;
    }
    let center = a + (n.cross(ab) * ac.length_squared() + ac.cross(n) * ab.length_squared()) / (2.0 * nn);
    Some((center, n / nn.sqrt()))
}

fn fit_arc(pts: &[DVec3], closed: bool, tol: f64) -> Option<Curve3> {
    let n = pts.len() - if closed { 1 } else { 0 };
    if n < 3 {
        return None;
    }
    let (center, normal, r) = if n >= 5 { lsq_circle(&pts[..n], tol)? } else { exact_circle(pts, n, tol)? };
    finish_arc(pts, closed, center, normal, r)
}

/// Strict circle through few points (all must lie on it).
fn exact_circle(pts: &[DVec3], n: usize, tol: f64) -> Option<(DVec3, DVec3, f64)> {
    let (a, b, c) = (pts[0], pts[n / 3], pts[(2 * n) / 3]);
    let (center, normal) = circumcenter(a, b, c)?;
    let r = (a - center).length();
    if pts.iter().any(|p| ((*p - center).length() - r).abs() > tol || (*p - center).dot(normal).abs() > tol) {
        return None;
    }
    Some((center, normal, r))
}

/// Least-squares circle for polygonal approximations: points must be
/// coplanar; the radius is the largest distance (inscribed polygon vertices
/// lie on the true circle) and every point may sag inward by a chord error
/// of at most 0.4% of the radius (boolean cuts through facet diagonals).
fn lsq_circle(pts: &[DVec3], tol: f64) -> Option<(DVec3, DVec3, f64)> {
    let mean = pts.iter().copied().sum::<DVec3>() / pts.len() as f64;
    let mut normal = DVec3::ZERO;
    for i in 0..pts.len() {
        let (p, q) = (pts[i] - mean, pts[(i + 1) % pts.len()] - mean);
        normal += p.cross(q);
    }
    let normal = normal.try_normalize()?;
    if pts.iter().any(|p| (*p - mean).dot(normal).abs() > tol) {
        return None;
    }
    let x = cad_core::any_perpendicular(normal);
    let y = normal.cross(x);
    let center = kasa(pts, mean, x, y)?;
    let r = pts.iter().map(|p| (*p - center).length()).fold(0.0, f64::max);
    let sag = r * 4e-3 + tol;
    if pts.iter().any(|p| (*p - center).length() < r - sag) {
        return None;
    }
    // Refit through the vertices lying on the true circle (outermost ones),
    // tightening the selection band each round.
    let (mut center, mut r) = (center, r);
    for band in [r * 1e-3, r * 1e-4, r * 1e-6 + tol] {
        let outer: Vec<DVec3> = pts.iter().copied().filter(|p| (*p - center).length() > r - band).collect();
        if outer.len() < 3 {
            break;
        }
        center = kasa(&outer, mean, x, y).unwrap_or(center);
        r = pts.iter().map(|p| (*p - center).length()).fold(0.0, f64::max);
    }
    let final_sag = r * 4e-3 + tol;
    if !center.is_finite() || !r.is_finite() || r <= tol || pts.iter().any(|p| (*p - center).length() < r - final_sag) {
        return None;
    }
    Some((center, normal, r))
}

/// Algebraic (Kåsa) circle fit in the plane spanned by `x`, `y` through `mean`.
pub(crate) fn kasa(pts: &[DVec3], mean: DVec3, x: DVec3, y: DVec3) -> Option<DVec3> {
    let mut m = cad_core::DMat3::ZERO;
    let mut rhs = DVec3::ZERO;
    for p in pts {
        let d = *p - mean;
        let (u, v) = (d.dot(x), d.dot(y));
        let row = DVec3::new(u, v, 1.0);
        m += cad_core::DMat3::from_cols(row * u, row * v, row);
        rhs -= row * (u * u + v * v);
    }
    if m.determinant().abs() < 1e-300 {
        return None;
    }
    let sol = m.inverse() * rhs;
    Some(mean + x * (-sol.x / 2.0) + y * (-sol.y / 2.0))
}

fn finish_arc(pts: &[DVec3], closed: bool, center: DVec3, normal: DVec3, r: f64) -> Option<Curve3> {
    let mut normal = normal;
    let a = pts[0];
    let x = (a - center).try_normalize()?;
    let mut sweep = 0.0;
    for w in pts.windows(2) {
        let (p, q) = (w[0] - center, w[1] - center);
        sweep += p.cross(q).dot(normal).atan2(p.dot(q));
    }
    if sweep < 0.0 {
        normal = -normal;
        sweep = -sweep;
    }
    if closed {
        if sweep < TAU * 0.99 {
            return None;
        }
        sweep = TAU;
    } else if sweep > TAU - 1e-9 {
        return None;
    }
    // Open arcs: end point must match.
    let c = Curve3::Arc { center, normal, x_dir: x, radius: r, sweep };
    if !closed && (c.end() - pts[pts.len() - 1]).length() > r * 5e-3 {
        return None;
    }
    Some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_line_arc_circle() {
        let line = fit_curve(&[DVec3::ZERO, DVec3::X, DVec3::X * 3.0], false);
        assert!(matches!(line, Curve3::Line { .. }));
        let circ = Curve3::circle(DVec3::new(1.0, 2.0, 3.0), DVec3::new(0.0, 1.0, 1.0), 2.5);
        let pts = circ.tessellate(0.01, 0.2);
        match fit_curve(&pts, true) {
            Curve3::Arc { radius, sweep, center, .. } => {
                assert!((radius - 2.5).abs() < 1e-9 && (sweep - TAU).abs() < 1e-12);
                assert!(center.abs_diff_eq(DVec3::new(1.0, 2.0, 3.0), 1e-9));
            }
            c => panic!("{c:?}"),
        }
        let arc_pts: Vec<DVec3> = pts[..10].to_vec();
        match fit_curve(&arc_pts, false) {
            c @ Curve3::Arc { .. } => {
                assert!(c.start().abs_diff_eq(arc_pts[0], 1e-9));
                assert!(c.end().abs_diff_eq(arc_pts[9], 1e-9));
            }
            c => panic!("{c:?}"),
        }
        let wobbly = vec![DVec3::ZERO, DVec3::X, DVec3::new(1.0, 1.0, 0.0), DVec3::new(3.0, 1.0, 0.5)];
        assert!(matches!(fit_curve(&wobbly, false), Curve3::Polyline(_)));
    }
}
