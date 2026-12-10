//! C¹ cubic B-spline interpolating points with given tangents (piecewise
//! cubic Hermite with chord-length parameters, written as a B-spline with
//! double interior knots).

use cad_core::DVec3;

/// A non-rational B-spline curve with the full knot vector.
#[derive(Clone, Debug, PartialEq)]
pub struct BSpline3 {
    pub degree: usize,
    pub control: Vec<DVec3>,
    pub knots: Vec<f64>,
}

impl BSpline3 {
    /// Point at parameter `t` (de Boor).
    pub fn eval(&self, t: f64) -> DVec3 {
        let p = self.degree;
        let n = self.control.len();
        let t = t.clamp(self.knots[p], self.knots[n]);
        let mut k = p;
        while k + 1 < n && self.knots[k + 1] <= t {
            k += 1;
        }
        let mut d: Vec<DVec3> = (0..=p).map(|j| self.control[j + k - p]).collect();
        for r in 1..=p {
            for j in (r..=p).rev() {
                let i = j + k - p;
                let den = self.knots[i + p + 1 - r] - self.knots[i];
                let a = if den.abs() < 1e-300 { 0.0 } else { (t - self.knots[i]) / den };
                d[j] = d[j - 1] * (1.0 - a) + d[j] * a;
            }
        }
        d[p]
    }

    pub fn domain(&self) -> (f64, f64) {
        (self.knots[self.degree], self.knots[self.control.len()])
    }
}

/// Unit tangents by Bessel's finite differences (one-sided at the ends).
pub fn bessel_tangents(p: &[DVec3]) -> Vec<DVec3> {
    let n = p.len();
    let h: Vec<f64> = p.windows(2).map(|w| (w[1] - w[0]).length().max(1e-300)).collect();
    let d: Vec<DVec3> = p.windows(2).zip(&h).map(|(w, h)| (w[1] - w[0]) / *h).collect();
    (0..n)
        .map(|i| {
            let t = if i == 0 {
                if n > 2 { d[0] * 2.0 - (d[0] * h[1] + d[1] * h[0]) / (h[0] + h[1]) } else { d[0] }
            } else if i == n - 1 {
                if n > 2 { d[i - 1] * 2.0 - (d[i - 2] * h[i - 1] + d[i - 1] * h[i - 2]) / (h[i - 2] + h[i - 1]) } else { d[i - 1] }
            } else {
                (d[i - 1] * h[i] + d[i] * h[i - 1]) / (h[i - 1] + h[i])
            };
            t.normalize_or(d[i.min(n - 2)])
        })
        .collect()
}

/// Interpolate `p` (≥ 2 points) with unit tangents `t` (same length).
pub fn hermite(p: &[DVec3], t: &[DVec3]) -> BSpline3 {
    let n = p.len() - 1;
    let mut s = vec![0.0];
    for i in 0..n {
        s.push(s[i] + (p[i + 1] - p[i]).length().max(1e-12));
    }
    let mut control = vec![p[0]];
    for i in 0..n {
        let h = s[i + 1] - s[i];
        control.push(p[i] + t[i] * (h / 3.0));
        control.push(p[i + 1] - t[i + 1] * (h / 3.0));
    }
    control.push(p[n]);
    let mut knots = vec![s[0]; 4];
    for &si in &s[1..n] {
        knots.push(si);
        knots.push(si);
    }
    knots.extend([s[n]; 4]);
    BSpline3 { degree: 3, control, knots }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolates_circle() {
        let pts: Vec<DVec3> = (0..=8).map(|i| {
            let a = i as f64 * 0.2;
            DVec3::new(a.cos(), a.sin(), 0.0)
        }).collect();
        let tans: Vec<DVec3> = (0..=8).map(|i| {
            let a = i as f64 * 0.2;
            DVec3::new(-a.sin(), a.cos(), 0.0)
        }).collect();
        let c = hermite(&pts, &tans);
        let (a, b) = c.domain();
        assert!(c.eval(a).abs_diff_eq(pts[0], 1e-12) && c.eval(b).abs_diff_eq(pts[8], 1e-12));
        for k in 0..=100 {
            let q = c.eval(a + (b - a) * k as f64 / 100.0);
            assert!((q.length() - 1.0).abs() < 2e-5, "{}", q.length());
        }
        // Interior knots: the curve passes through every point.
        let mut s = 0.0;
        for i in 0..8 {
            s += (pts[i + 1] - pts[i]).length();
            assert!(c.eval(s).abs_diff_eq(pts[i + 1], 1e-12));
        }
        assert_eq!(c.knots.len(), c.control.len() + 4);
        let bt = bessel_tangents(&pts);
        assert!(bt[4].abs_diff_eq(tans[4], 1e-2));
    }
}
