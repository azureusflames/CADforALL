//! Least-squares fitting of dense point sequences (involute flanks, root
//! trochoids, thread spirals) with clamped cubic B-splines.

use cad_core::DVec2;
use cad_geom::Curve2;

/// Fit `pts` (at least 2, in order) with a clamped cubic B-spline whose end
/// points interpolate the first/last point. The number of control points
/// grows until the maximum deviation at the input points is <= `tol`
/// (capped at 40 control points). Two points give a line.
pub fn fit_curve(pts: &[DVec2], tol: f64) -> Curve2 {
    let pts = dedup(pts);
    if pts.len() < 2 {
        let p = pts.first().copied().unwrap_or_default();
        return Curve2::Line { a: p, b: p };
    }
    if pts.len() == 2 || is_straight(&pts, tol) {
        return Curve2::Line { a: pts[0], b: pts[pts.len() - 1] };
    }
    let u = chord_params(&pts);
    let max_n = 40.min(pts.len().max(4));
    let mut n = 4;
    loop {
        let (control, knots) = solve(&pts, &u, n);
        let c = Curve2::BSpline { degree: 3, control, weights: vec![], knots };
        if n >= max_n || max_dev(&c, &pts, &u) <= tol {
            return c;
        }
        n = (n + n / 2).min(max_n);
    }
}

fn dedup(pts: &[DVec2]) -> Vec<DVec2> {
    let mut out: Vec<DVec2> = Vec::with_capacity(pts.len());
    for p in pts {
        if out.last().is_none_or(|q| (*q - *p).length() > 1e-9) {
            out.push(*p);
        }
    }
    out
}

fn is_straight(pts: &[DVec2], tol: f64) -> bool {
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    let d = (b - a).normalize_or_zero();
    pts.iter().all(|p| cad_core::cross2(d, *p - a).abs() <= tol * 0.1)
}

/// Normalised chord-length parameters in [0, 1].
fn chord_params(pts: &[DVec2]) -> Vec<f64> {
    let mut u = vec![0.0];
    for i in 1..pts.len() {
        u.push(u[i - 1] + (pts[i] - pts[i - 1]).length());
    }
    let total = u[u.len() - 1].max(1e-12);
    u.iter().map(|x| x / total).collect()
}

fn clamped_knots(n: usize) -> Vec<f64> {
    let spans = n - 3;
    let mut k = vec![0.0; 4];
    for i in 1..spans {
        k.push(i as f64 / spans as f64);
    }
    k.extend([1.0; 4]);
    k
}

/// Cubic B-spline basis values N_{i,3}(u) for all i (Cox–de Boor).
fn basis(knots: &[f64], n: usize, u: f64) -> Vec<f64> {
    let mut span = 3;
    while span + 1 < n && u >= knots[span + 1] {
        span += 1;
    }
    let mut nb = [0.0f64; 4];
    nb[0] = 1.0;
    let (mut left, mut right) = ([0.0f64; 4], [0.0f64; 4]);
    for j in 1..=3 {
        left[j] = u - knots[span + 1 - j];
        right[j] = knots[span + j] - u;
        let mut saved = 0.0;
        for r in 0..j {
            let den = right[r + 1] + left[j - r];
            let t = if den.abs() < 1e-14 { 0.0 } else { nb[r] / den };
            nb[r] = saved + right[r + 1] * t;
            saved = left[j - r] * t;
        }
        nb[j] = saved;
    }
    let mut out = vec![0.0; n];
    for j in 0..=3 {
        out[span - 3 + j] = nb[j];
    }
    out
}

/// Least squares with fixed end control points.
fn solve(pts: &[DVec2], u: &[f64], n: usize) -> (Vec<DVec2>, Vec<f64>) {
    let knots = clamped_knots(n);
    let (p0, pn) = (pts[0], pts[pts.len() - 1]);
    let m = n - 2; // unknown interior control points
    let mut ata = vec![vec![0.0; m]; m];
    let mut atb = vec![DVec2::ZERO; m];
    for (p, &t) in pts.iter().zip(u) {
        let b = basis(&knots, n, t);
        let r = *p - p0 * b[0] - pn * b[n - 1];
        for i in 0..m {
            if b[i + 1] == 0.0 {
                continue;
            }
            atb[i] += r * b[i + 1];
            for j in 0..m {
                ata[i][j] += b[i + 1] * b[j + 1];
            }
        }
    }
    for (i, row) in ata.iter_mut().enumerate() {
        row[i] += 1e-12; // keep the system regular for sparse data
    }
    let x = gauss(ata, atb);
    let mut control = vec![p0];
    control.extend(x);
    control.push(pn);
    (control, knots)
}

fn gauss(mut a: Vec<Vec<f64>>, mut b: Vec<DVec2>) -> Vec<DVec2> {
    let n = b.len();
    for c in 0..n {
        let piv = (c..n).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs())).unwrap();
        a.swap(c, piv);
        b.swap(c, piv);
        let d = a[c][c];
        if d.abs() < 1e-300 {
            continue;
        }
        for r in c + 1..n {
            let f = a[r][c] / d;
            if f == 0.0 {
                continue;
            }
            for k in c..n {
                a[r][k] -= f * a[c][k];
            }
            let bc = b[c];
            b[r] -= bc * f;
        }
    }
    let mut x = vec![DVec2::ZERO; n];
    for r in (0..n).rev() {
        let mut s = b[r];
        for k in r + 1..n {
            s -= x[k] * a[r][k];
        }
        x[r] = if a[r][r].abs() < 1e-300 { s } else { s / a[r][r] };
    }
    x
}

fn max_dev(c: &Curve2, pts: &[DVec2], u: &[f64]) -> f64 {
    // Deviation measured against a dense sampling of the fitted curve.
    let dense = c.tessellate(1e-4);
    let _ = u;
    pts.iter()
        .map(|p| {
            dense
                .windows(2)
                .map(|w| seg_dist(*p, w[0], w[1]))
                .fold(f64::INFINITY, f64::min)
        })
        .fold(0.0, f64::max)
}

fn seg_dist(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-300)).clamp(0.0, 1.0);
    (a + ab * t - p).length()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_quarter_circle_within_tolerance() {
        let pts: Vec<DVec2> = (0..=50).map(|i| {
            let a = i as f64 / 50.0 * std::f64::consts::FRAC_PI_2;
            DVec2::new(10.0 * a.cos(), 10.0 * a.sin())
        }).collect();
        let c = fit_curve(&pts, 1e-3);
        assert!((c.start() - pts[0]).length() < 1e-9);
        assert!((c.end() - pts[50]).length() < 1e-9);
        for i in 0..=20 {
            let p = c.point_at(i as f64 / 20.0);
            assert!((p.length() - 10.0).abs() < 2e-3, "{}", p.length());
        }
    }

    #[test]
    fn straight_points_give_a_line() {
        let pts: Vec<DVec2> = (0..5).map(|i| DVec2::new(i as f64, 2.0 * i as f64)).collect();
        assert!(matches!(fit_curve(&pts, 1e-3), Curve2::Line { .. }));
    }
}
