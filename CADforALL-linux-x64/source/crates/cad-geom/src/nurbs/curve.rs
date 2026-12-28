//! 3D (rational) B-spline curve.

use super::basis::{clamped_uniform_knots, ders_basis_funs, find_span};
use cad_core::{DMat4, DVec3, DVec4};
use serde::{Deserialize, Serialize};

/// A (rational) B-spline curve. `weights` empty = non-rational.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NurbsCurve3 {
    pub degree: usize,
    pub control: Vec<DVec3>,
    pub weights: Vec<f64>,
    pub knots: Vec<f64>,
}

impl NurbsCurve3 {
    /// Polyline as a degree-1 B-spline with chord-length parametrisation.
    pub fn from_polyline(pts: &[DVec3]) -> NurbsCurve3 {
        let control = match pts {
            [] => vec![DVec3::ZERO, DVec3::ZERO],
            [p] => vec![*p, *p],
            _ => pts.to_vec(),
        };
        let mut knots = vec![0.0, 0.0];
        let mut acc = 0.0;
        for i in 1..control.len() {
            acc += (control[i] - control[i - 1]).length().max(1e-12);
            knots.push(acc);
        }
        knots.push(acc);
        let total = acc.max(1e-12);
        for k in &mut knots {
            *k /= total;
        }
        NurbsCurve3 { degree: 1, control, weights: vec![], knots }
    }

    /// Clamped uniform B-spline through-control-points constructor.
    pub fn clamped(degree: usize, mut control: Vec<DVec3>) -> NurbsCurve3 {
        if control.is_empty() {
            control = vec![DVec3::ZERO, DVec3::ZERO];
        } else if control.len() == 1 {
            control.push(control[0]);
        }
        let degree = degree.min(control.len() - 1).max(1);
        let knots = clamped_uniform_knots(control.len(), degree);
        NurbsCurve3 { degree, control, weights: vec![], knots }
    }

    pub fn is_rational(&self) -> bool {
        self.weights.len() == self.control.len()
    }
    pub fn domain(&self) -> (f64, f64) {
        (self.knots[self.degree], self.knots[self.knots.len() - 1 - self.degree])
    }
    fn weight(&self, i: usize) -> f64 {
        if self.is_rational() { self.weights[i] } else { 1.0 }
    }

    /// Point and derivatives up to order `nd` at knot-space parameter `u`.
    pub fn derivs(&self, u: f64, nd: usize) -> Vec<DVec3> {
        let n = self.control.len();
        let p = self.degree;
        let span = find_span(n, p, u, &self.knots);
        let ders = ders_basis_funs(span, u, p, nd, &self.knots);
        let mut cw = vec![DVec4::ZERO; nd + 1];
        for (k, ck) in cw.iter_mut().enumerate() {
            if k > p {
                break;
            }
            for j in 0..=p {
                let i = span - p + j;
                let w = self.weight(i);
                *ck += (self.control[i] * w).extend(w) * ders[k][j];
            }
        }
        rational_derivs(&cw)
    }

    /// Evaluate at knot-space parameter `u`.
    pub fn eval(&self, u: f64) -> DVec3 {
        self.derivs(u, 0)[0]
    }
    /// Evaluate at normalised parameter t in [0, 1].
    pub fn eval_normalized(&self, t: f64) -> DVec3 {
        let (a, b) = self.domain();
        self.eval(a + (b - a) * t)
    }
    pub fn transformed(&self, m: &DMat4) -> NurbsCurve3 {
        NurbsCurve3 { control: self.control.iter().map(|p| m.transform_point3(*p)).collect(), ..self.clone() }
    }
    pub fn reversed(&self) -> NurbsCurve3 {
        let mut c = self.clone();
        c.control.reverse();
        c.weights.reverse();
        let (k0, k1) = (self.knots[0], self.knots[self.knots.len() - 1]);
        c.knots = self.knots.iter().rev().map(|k| k0 + k1 - k).collect();
        c
    }
}

/// Convert homogeneous derivatives (wx, wy, wz, w) into Euclidean ones.
pub(crate) fn rational_derivs(cw: &[DVec4]) -> Vec<DVec3> {
    let nd = cw.len() - 1;
    let w0 = cw[0].w;
    if w0.abs() < 1e-300 {
        return vec![DVec3::ZERO; nd + 1];
    }
    let mut out: Vec<DVec3> = Vec::with_capacity(nd + 1);
    for k in 0..=nd {
        let mut v = cw[k].truncate();
        for i in 1..=k {
            v -= out[k - i] * (binom(k, i) * cw[i].w);
        }
        out.push(v / w0);
    }
    out
}

pub(crate) fn binom(n: usize, k: usize) -> f64 {
    let mut r = 1.0;
    for i in 0..k {
        r = r * (n - i) as f64 / (i + 1) as f64;
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quarter_circle_rational() {
        let w = std::f64::consts::FRAC_1_SQRT_2;
        let c = NurbsCurve3 {
            degree: 2,
            control: vec![DVec3::X, DVec3::new(1.0, 1.0, 0.0), DVec3::Y],
            weights: vec![1.0, w, 1.0],
            knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        };
        for i in 0..=10 {
            let p = c.eval(i as f64 / 10.0);
            assert!((p.length() - 1.0).abs() < 1e-12);
        }
        let d = c.derivs(0.0, 1);
        assert!(d[1].normalize().abs_diff_eq(DVec3::Y, 1e-12));
    }

    #[test]
    fn polyline_endpoints() {
        let c = NurbsCurve3::from_polyline(&[DVec3::ZERO, DVec3::X, DVec3::new(1.0, 1.0, 0.0)]);
        assert!(c.eval_normalized(1.0).abs_diff_eq(DVec3::new(1.0, 1.0, 0.0), 1e-12));
        assert!(c.eval_normalized(0.5).abs_diff_eq(DVec3::X, 1e-12));
    }
}
