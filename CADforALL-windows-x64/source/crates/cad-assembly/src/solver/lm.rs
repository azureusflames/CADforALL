//! Dense Levenberg–Marquardt least squares with a numeric Jacobian.
//!
//! Damping uses `λ·I` (not `λ·diag(JᵀJ)`) so that parameters no residual
//! depends on never move and under-determined systems take minimum-norm steps,
//! which gives the "minimal movement from current positions" behaviour.

use nalgebra::{DMatrix, DVector};

#[derive(Clone, Copy, Debug)]
pub struct LmOptions {
    pub max_iterations: usize,
    /// Stop when every residual is below this magnitude.
    pub tolerance: f64,
}

impl Default for LmOptions {
    fn default() -> Self {
        LmOptions { max_iterations: 100, tolerance: 1e-10 }
    }
}

#[derive(Clone, Debug)]
pub struct LmResult {
    pub x: Vec<f64>,
    pub cost: f64,
    pub iterations: usize,
}

fn cost_of(r: &[f64]) -> f64 {
    r.iter().map(|v| v * v).sum()
}

fn max_abs(r: &[f64]) -> f64 {
    r.iter().fold(0.0, |m, v| m.max(v.abs()))
}

/// Central-difference Jacobian (rows = residuals, columns = parameters).
pub fn numeric_jacobian<F: Fn(&[f64]) -> Vec<f64>>(f: &F, x: &[f64], m: usize) -> DMatrix<f64> {
    numeric_jacobian_ref(&|xe, _| f(xe), x, m)
}

/// Central-difference Jacobian where `f(x_eval, x_ref)` can unwrap cyclic
/// quantities smoothly around the nominal point `x_ref`.
pub fn numeric_jacobian_ref<F: Fn(&[f64], &[f64]) -> Vec<f64>>(f: &F, x: &[f64], m: usize) -> DMatrix<f64> {
    let n = x.len();
    let mut j = DMatrix::zeros(m, n);
    let mut xp = x.to_vec();
    for c in 0..n {
        let h = 1e-7 * (1.0 + x[c].abs());
        xp[c] = x[c] + h;
        let rp = f(&xp, x);
        xp[c] = x[c] - h;
        let rm = f(&xp, x);
        xp[c] = x[c];
        for r in 0..m {
            j[(r, c)] = (rp[r] - rm[r]) / (2.0 * h);
        }
    }
    j
}

/// Minimise `|f(x)|²` starting at `x0`.
pub fn minimize<F: Fn(&[f64]) -> Vec<f64>>(f: F, x0: Vec<f64>, opts: &LmOptions) -> LmResult {
    minimize_with_ref(|xe, _| f(xe), x0, opts)
}

/// Minimise `|f(x, x)|²` starting at `x0`, passing `(x_eval, x_ref)` during
/// Jacobian evaluation so cyclic angle residuals never straddle a `±π` jump.
pub fn minimize_with_ref<F: Fn(&[f64], &[f64]) -> Vec<f64>>(f: F, x0: Vec<f64>, opts: &LmOptions) -> LmResult {
    let mut x = x0;
    let mut r = f(&x, &x);
    let mut cost = cost_of(&r);
    let n = x.len();
    let mut lambda: Option<f64> = None;
    let mut iterations = 0;
    while iterations < opts.max_iterations && n > 0 && max_abs(&r) > opts.tolerance {
        iterations += 1;
        let j = numeric_jacobian_ref(&f, &x, r.len());
        let jt = j.transpose();
        let jtj = &jt * &j;
        let g = &jt * DVector::from_column_slice(&r);
        let max_diag = (0..n).fold(0.0f64, |m, i| m.max(jtj[(i, i)]));
        let lam = lambda.get_or_insert(1e-4 * max_diag.max(1e-9));
        let mut accepted = None;
        for _ in 0..30 {
            let a = &jtj + DMatrix::identity(n, n) * *lam;
            let Some(ch) = a.cholesky() else {
                *lam *= 10.0;
                continue;
            };
            let delta = ch.solve(&(-&g));
            let xn: Vec<f64> = x.iter().zip(delta.iter()).map(|(a, b)| a + b).collect();
            let rn = f(&xn, &xn);
            let cn = cost_of(&rn);
            if cn < cost {
                *lam = (*lam * 0.3).max(1e-15);
                accepted = Some((xn, rn, cn, delta.norm()));
                break;
            }
            *lam *= 10.0;
        }
        let Some((xn, rn, cn, step)) = accepted else { break };
        let improvement = cost - cn;
        x = xn;
        r = rn;
        cost = cn;
        let xnorm = x.iter().map(|v| v * v).sum::<f64>().sqrt();
        if step < 1e-15 * (1.0 + xnorm) || improvement < 1e-20 + 1e-14 * cost {
            break;
        }
    }
    LmResult { x, cost, iterations }
}

/// Scale-invariant numerical rank of a Jacobian via column-equilibrated SVD.
pub fn rank(j: &DMatrix<f64>) -> usize {
    if j.nrows() == 0 || j.ncols() == 0 {
        return 0;
    }
    let col_norms: Vec<f64> = j.column_iter().map(|c| c.norm()).collect();
    let max_col = col_norms.iter().copied().fold(0.0f64, f64::max);
    if !max_col.is_finite() || max_col <= 1e-12 {
        return 0;
    }
    let col_tol = 1e-9 * max_col;
    let mut scaled = j.clone();
    for (mut col, &norm) in scaled.column_iter_mut().zip(&col_norms) {
        if norm > col_tol {
            col /= norm;
        } else {
            col.fill(0.0);
        }
    }
    let sv = scaled.svd(false, false).singular_values;
    let smax = sv.iter().fold(0.0f64, |m, v| m.max(*v));
    if smax <= 1e-12 {
        return 0;
    }
    let tol = 1e-6 * smax;
    sv.iter().filter(|s| **s > tol).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rosenbrock_like() {
        let f = |x: &[f64]| vec![10.0 * (x[1] - x[0] * x[0]), 1.0 - x[0]];
        let r = minimize(f, vec![-1.2, 1.0], &LmOptions { max_iterations: 500, tolerance: 1e-12 });
        assert!((r.x[0] - 1.0).abs() < 1e-6 && (r.x[1] - 1.0).abs() < 1e-6);
    }
    #[test]
    fn unconstrained_params_do_not_move() {
        let f = |x: &[f64]| vec![x[0] - 2.0];
        let r = minimize(f, vec![0.0, 5.0], &LmOptions::default());
        assert!((r.x[0] - 2.0).abs() < 1e-9);
        assert_eq!(r.x[1], 5.0);
    }
    #[test]
    fn rank_rejects_fd_noise_columns_but_keeps_lever_arms() {
        let noise = DMatrix::from_row_slice(2, 2, &[1.0, 0.0, 0.0, 1e-11]);
        assert_eq!(rank(&noise), 1);
        let lever = DMatrix::from_row_slice(2, 2, &[1e6, 0.0, 0.0, 1.0]);
        assert_eq!(rank(&lever), 2);
    }
}
