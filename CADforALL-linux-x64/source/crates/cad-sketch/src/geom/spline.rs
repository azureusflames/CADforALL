//! B-spline construction (control-point and interpolating) and splitting.

use cad_core::DVec2;
use cad_geom::Curve2;
use nalgebra::{DMatrix, DVector};

/// Clamped knot vector with uniformly spaced interior knots.
pub fn clamped_uniform_knots(n_ctrl: usize, degree: usize) -> Vec<f64> {
    let m = n_ctrl + degree + 1;
    let interior = n_ctrl - degree - 1;
    (0..m)
        .map(|i| {
            if i <= degree {
                0.0
            } else if i >= n_ctrl {
                1.0
            } else {
                (i - degree) as f64 / (interior + 1) as f64
            }
        })
        .collect()
}

/// Clamped B-spline with the given control points.
pub fn control_point_spline(pts: &[DVec2], degree: usize) -> Curve2 {
    let p = degree.clamp(1, pts.len() - 1);
    Curve2::BSpline { degree: p, control: pts.to_vec(), weights: vec![], knots: clamped_uniform_knots(pts.len(), p) }
}

/// Knot span index containing `u` (Piegl & Tiller A2.1).
pub fn find_span(n_ctrl: usize, p: usize, u: f64, knots: &[f64]) -> usize {
    if u >= knots[n_ctrl] {
        return n_ctrl - 1;
    }
    let mut span = p;
    while span + 1 < n_ctrl && u >= knots[span + 1] {
        span += 1;
    }
    span
}

/// Non-zero basis functions at `u` (Piegl & Tiller A2.2).
pub fn basis_funs(span: usize, u: f64, p: usize, knots: &[f64]) -> Vec<f64> {
    let mut n = vec![0.0; p + 1];
    let mut left = vec![0.0; p + 1];
    let mut right = vec![0.0; p + 1];
    n[0] = 1.0;
    for j in 1..=p {
        left[j] = u - knots[span + 1 - j];
        right[j] = knots[span + j] - u;
        let mut saved = 0.0;
        for r in 0..j {
            let denom = right[r + 1] + left[j - r];
            let tmp = if denom.abs() < 1e-300 { 0.0 } else { n[r] / denom };
            n[r] = saved + right[r + 1] * tmp;
            saved = left[j - r] * tmp;
        }
        n[j] = saved;
    }
    n
}

/// Global interpolation through `pts` with chord-length parameters and averaged knots.
pub fn interpolating_spline(pts: &[DVec2], degree: usize) -> Curve2 {
    let n = pts.len();
    let p = degree.clamp(1, n - 1);
    if p == 1 {
        return control_point_spline(pts, 1);
    }
    let mut params = vec![0.0; n];
    let total: f64 = pts.windows(2).map(|w| (w[1] - w[0]).length().max(1e-12)).sum();
    for i in 1..n {
        params[i] = params[i - 1] + (pts[i] - pts[i - 1]).length().max(1e-12) / total;
    }
    params[n - 1] = 1.0;
    let mut knots = vec![0.0; n + p + 1];
    for k in knots.iter_mut().skip(n) {
        *k = 1.0;
    }
    for j in 1..n - p {
        knots[j + p] = params[j..j + p].iter().sum::<f64>() / p as f64;
    }
    let mut a = DMatrix::<f64>::zeros(n, n);
    for (k, &u) in params.iter().enumerate() {
        let span = find_span(n, p, u, &knots);
        for (j, b) in basis_funs(span, u, p, &knots).into_iter().enumerate() {
            a[(k, span - p + j)] = b;
        }
    }
    let lu = a.lu();
    let bx = DVector::from_iterator(n, pts.iter().map(|q| q.x));
    let by = DVector::from_iterator(n, pts.iter().map(|q| q.y));
    match (lu.solve(&bx), lu.solve(&by)) {
        (Some(x), Some(y)) => {
            let control = (0..n).map(|i| DVec2::new(x[i], y[i])).collect();
            Curve2::BSpline { degree: p, control, weights: vec![], knots }
        }
        _ => control_point_spline(pts, p),
    }
}

/// Homogeneous control point.
type HPoint = (DVec2, f64);

fn insert_knot(p: usize, knots: &mut Vec<f64>, ctrl: &mut Vec<HPoint>, u: f64) {
    let n = ctrl.len();
    let k = find_span(n, p, u, knots);
    let mut q = Vec::with_capacity(n + 1);
    for i in 0..=n {
        if i + p <= k {
            q.push(ctrl[i]);
        } else if i > k {
            q.push(ctrl[i - 1]);
        } else {
            let denom = knots[i + p] - knots[i];
            let a = if denom.abs() < 1e-300 { 0.0 } else { (u - knots[i]) / denom };
            let (p0, w0) = ctrl[i - 1];
            let (p1, w1) = ctrl[i];
            q.push((p0 * (1.0 - a) + p1 * a, w0 * (1.0 - a) + w1 * a));
        }
    }
    knots.insert(k + 1, u);
    *ctrl = q;
}

/// Split a B-spline at knot-space parameter `u` (strictly inside the domain).
pub fn split_bspline(curve: &Curve2, u: f64) -> Option<(Curve2, Curve2)> {
    let Curve2::BSpline { degree, control, weights, knots } = curve else { return None };
    let p = *degree;
    let (k0, k1) = (knots[p], knots[knots.len() - 1 - p]);
    let eps = 1e-12 * (k1 - k0).abs().max(1e-300);
    if u <= k0 + eps || u >= k1 - eps {
        return None;
    }
    let rational = weights.len() == control.len();
    let mut ctrl: Vec<HPoint> =
        control.iter().enumerate().map(|(i, c)| if rational { (*c * weights[i], weights[i]) } else { (*c, 1.0) }).collect();
    let mut kn = knots.clone();
    let mult = kn.iter().filter(|k| (**k - u).abs() <= eps).count();
    for _ in mult..p {
        insert_knot(p, &mut kn, &mut ctrl, u);
    }
    let a = kn.iter().position(|k| (*k - u).abs() <= eps)?;
    let mut lk: Vec<f64> = kn[..a + p].to_vec();
    lk.push(u);
    let mut rk = vec![u];
    rk.extend_from_slice(&kn[a..]);
    let make = |c: &[HPoint], k: Vec<f64>| {
        let control = c.iter().map(|(q, w)| *q / *w).collect();
        let weights = if rational { c.iter().map(|(_, w)| *w).collect() } else { vec![] };
        Curve2::BSpline { degree: p, control, weights, knots: k }
    };
    Some((make(&ctrl[..a], lk), make(&ctrl[a - 1..], rk)))
}

/// Knot-space parameter for normalised `t` in [0, 1].
pub fn knot_param(curve: &Curve2, t: f64) -> f64 {
    match curve {
        Curve2::BSpline { degree, knots, .. } => {
            let (k0, k1) = (knots[*degree], knots[knots.len() - 1 - degree]);
            k0 + (k1 - k0) * t
        }
        _ => t,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolation_passes_through_points() {
        let pts = [DVec2::new(0.0, 0.0), DVec2::new(1.0, 2.0), DVec2::new(3.0, 1.0), DVec2::new(4.0, 3.0), DVec2::new(6.0, 0.0)];
        let c = interpolating_spline(&pts, 3);
        assert!((c.start() - pts[0]).length() < 1e-9);
        assert!((c.end() - pts[4]).length() < 1e-9);
        // every interior point is hit at some parameter
        for q in &pts[1..4] {
            let d = (0..=4000).map(|i| (c.point_at(i as f64 / 4000.0) - *q).length()).fold(f64::MAX, f64::min);
            assert!(d < 1e-2, "{d}");
        }
    }

    #[test]
    fn split_preserves_shape() {
        let pts = [DVec2::new(0.0, 0.0), DVec2::new(1.0, 2.0), DVec2::new(3.0, 1.0), DVec2::new(4.0, 3.0)];
        let c = control_point_spline(&pts, 3);
        let (l, r) = split_bspline(&c, 0.3).unwrap();
        let mid = c.point_at(0.3);
        assert!((l.end() - mid).length() < 1e-9);
        assert!((r.start() - mid).length() < 1e-9);
        assert!((l.point_at(0.5) - c.point_at(0.15)).length() < 1e-9);
        assert!((r.point_at(0.5) - c.point_at(0.65)).length() < 1e-9);
    }
}
