//! Damped least-squares iteration: minimum-norm Gauss–Newton steps (SVD
//! pseudo-inverse) with Levenberg–Marquardt fallback and a trust radius.

use super::cluster::Cluster;
use super::system::System;
use crate::model::Sketch;
use nalgebra::{DMatrix, DVector};

#[derive(Clone, Copy, Debug)]
pub(crate) struct LmConfig {
    pub max_iterations: usize,
    /// Convergence threshold on the max-norm of the normalised residual.
    pub tolerance: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct LmOutcome {
    pub converged: bool,
    pub iterations: usize,
    pub max_residual: f64,
}

fn apply(x: &mut [f64], cols: &[usize], weights: &[f64], dy: &DVector<f64>, scale: f64) {
    for (j, &p) in cols.iter().enumerate() {
        x[p] += weights[j] * dy[j] * scale;
    }
}

/// Minimum-norm solution of `J dy = -r` (rank-truncated SVD).
fn gauss_newton(j: &DMatrix<f64>, r: &DVector<f64>) -> Option<DVector<f64>> {
    let svd = j.clone().svd(true, true);
    let smax = svd.singular_values.iter().cloned().fold(0.0, f64::max);
    svd.solve(&(-r), (1e-10 * smax).max(1e-14)).ok()
}

fn levenberg(j: &DMatrix<f64>, r: &DVector<f64>, lambda: f64) -> Option<DVector<f64>> {
    let n = j.ncols();
    let jt = j.transpose();
    let a = &jt * j + DMatrix::identity(n, n) * lambda;
    a.cholesky().map(|c| c.solve(&(-(&jt * r))))
}

/// Solve one cluster in place. `weights` scale the step of each column
/// (small weight = stiff parameter, used for dragging).
pub(crate) fn run(sys: &System, sk: &Sketch, cl: &Cluster, weights: &[f64], x: &mut [f64], cfg: LmConfig) -> LmOutcome {
    let mut out = LmOutcome::default();
    if cl.blocks.is_empty() {
        out.converged = true;
        return out;
    }
    let mut trust = 1.0;
    let mut lambda = 1e-3;
    loop {
        let r = sys.residuals(sk, &cl.blocks, x);
        out.max_residual = r.amax();
        if out.max_residual < cfg.tolerance {
            out.converged = true;
            return out;
        }
        if out.iterations >= cfg.max_iterations {
            return out;
        }
        out.iterations += 1;
        let cost = r.norm_squared();
        let mut j = sys.jacobian(sk, &cl.blocks, &cl.cols, x);
        for (c, w) in weights.iter().enumerate() {
            j.column_mut(c).scale_mut(*w);
        }
        let mut accepted = false;
        if let Some(mut dy) = gauss_newton(&j, &r) {
            let norm = dy.norm();
            if norm > trust {
                dy *= trust / norm;
            }
            if try_step(sys, sk, cl, weights, x, &dy, cost) {
                accepted = true;
                trust = (trust * 2.0).min(1e3);
            }
        }
        if !accepted {
            for _ in 0..12 {
                if let Some(dy) = levenberg(&j, &r, lambda)
                    && try_step(sys, sk, cl, weights, x, &dy, cost)
                {
                    accepted = true;
                    lambda = (lambda * 0.3).max(1e-12);
                    break;
                }
                lambda *= 10.0;
            }
            trust = (trust * 0.5).max(1e-6);
        }
        if !accepted {
            return out;
        }
    }
}

fn try_step(sys: &System, sk: &Sketch, cl: &Cluster, weights: &[f64], x: &mut [f64], dy: &DVector<f64>, cost: f64) -> bool {
    let mut trial = x.to_vec();
    apply(&mut trial, &cl.cols, weights, dy, 1.0);
    let c = sys.residuals(sk, &cl.blocks, &trial).norm_squared();
    if c.is_finite() && c < cost {
        x.copy_from_slice(&trial);
        true
    } else {
        false
    }
}
