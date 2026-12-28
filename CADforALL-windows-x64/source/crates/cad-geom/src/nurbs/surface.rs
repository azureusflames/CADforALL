//! Tensor-product (rational) B-spline surface.

use super::basis::{clamped_uniform_knots, ders_basis_funs, find_span};
use super::curve::binom;
use cad_core::{DMat4, DVec3, DVec4};
use serde::{Deserialize, Serialize};

/// Control net is row-major: `control[i * n_v + j]`, i along u, j along v.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NurbsSurface {
    pub degree_u: usize,
    pub degree_v: usize,
    pub n_u: usize,
    pub n_v: usize,
    pub control: Vec<DVec3>,
    /// Empty = non-rational.
    pub weights: Vec<f64>,
    pub knots_u: Vec<f64>,
    pub knots_v: Vec<f64>,
}

impl NurbsSurface {
    /// Bilinear (degree 1x1) surface interpolating a grid of points
    /// (`grid[i][j]`, i along u, j along v) with uniform knots.
    pub fn from_grid_bilinear(grid: &[Vec<DVec3>]) -> NurbsSurface {
        Self::from_grid(grid, 1, 1)
    }

    /// Clamped uniform surface using `grid` as control net.
    pub fn from_grid(grid: &[Vec<DVec3>], du: usize, dv: usize) -> NurbsSurface {
        let mut rows: Vec<Vec<DVec3>> = if grid.is_empty() || grid[0].is_empty() {
            vec![vec![DVec3::ZERO, DVec3::ZERO], vec![DVec3::ZERO, DVec3::ZERO]]
        } else {
            let cols = grid[0].len();
            grid.iter()
                .map(|r| {
                    let mut row: Vec<DVec3> = r.iter().copied().take(cols).collect();
                    let pad = row.last().copied().unwrap_or(DVec3::ZERO);
                    row.resize(cols.max(2), pad);
                    row
                })
                .collect()
        };
        if rows.len() == 1 {
            rows.push(rows[0].clone());
        }
        let n_u = rows.len();
        let n_v = rows[0].len();
        let du = du.min(n_u - 1).max(1);
        let dv = dv.min(n_v - 1).max(1);
        let control = rows.into_iter().flatten().collect();
        NurbsSurface {
            degree_u: du,
            degree_v: dv,
            n_u,
            n_v,
            control,
            weights: vec![],
            knots_u: clamped_uniform_knots(n_u, du),
            knots_v: clamped_uniform_knots(n_v, dv),
        }
    }

    pub fn domain_u(&self) -> (f64, f64) {
        (self.knots_u[self.degree_u], self.knots_u[self.knots_u.len() - 1 - self.degree_u])
    }
    pub fn domain_v(&self) -> (f64, f64) {
        (self.knots_v[self.degree_v], self.knots_v[self.knots_v.len() - 1 - self.degree_v])
    }
    fn is_rational(&self) -> bool {
        self.weights.len() == self.control.len()
    }

    /// `out[k][l]` = d^(k+l) S / du^k dv^l for k + l <= nd.
    pub fn derivs(&self, u: f64, v: f64, nd: usize) -> Vec<Vec<DVec3>> {
        let (pu, pv) = (self.degree_u, self.degree_v);
        let su = find_span(self.n_u, pu, u, &self.knots_u);
        let sv = find_span(self.n_v, pv, v, &self.knots_v);
        let nu = ders_basis_funs(su, u, pu, nd, &self.knots_u);
        let nv = ders_basis_funs(sv, v, pv, nd, &self.knots_v);
        let mut sw = vec![vec![DVec4::ZERO; nd + 1]; nd + 1];
        for k in 0..=nd.min(pu) {
            for l in 0..=(nd - k).min(pv) {
                let mut acc = DVec4::ZERO;
                for a in 0..=pu {
                    for b in 0..=pv {
                        let idx = (su - pu + a) * self.n_v + (sv - pv + b);
                        let w = if self.is_rational() { self.weights[idx] } else { 1.0 };
                        acc += (self.control[idx] * w).extend(w) * (nu[k][a] * nv[l][b]);
                    }
                }
                sw[k][l] = acc;
            }
        }
        let mut skl = vec![vec![DVec3::ZERO; nd + 1]; nd + 1];
        let w00 = sw[0][0].w;
        if w00.abs() < 1e-300 {
            return skl;
        }
        for k in 0..=nd {
            for l in 0..=(nd - k) {
                let mut v = sw[k][l].truncate();
                for j in 1..=l {
                    v -= skl[k][l - j] * (binom(l, j) * sw[0][j].w);
                }
                for i in 1..=k {
                    v -= skl[k - i][l] * (binom(k, i) * sw[i][0].w);
                    let mut v2 = DVec3::ZERO;
                    for j in 1..=l {
                        v2 += skl[k - i][l - j] * (binom(l, j) * sw[i][j].w);
                    }
                    v -= v2 * binom(k, i);
                }
                skl[k][l] = v / w00;
            }
        }
        skl
    }

    pub fn eval(&self, u: f64, v: f64) -> DVec3 {
        self.derivs(u, v, 0)[0][0]
    }
    pub fn transformed(&self, m: &DMat4) -> NurbsSurface {
        NurbsSurface { control: self.control.iter().map(|p| m.transform_point3(*p)).collect(), ..self.clone() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bilinear_patch() {
        let g = vec![vec![DVec3::ZERO, DVec3::Y], vec![DVec3::X, DVec3::new(1.0, 1.0, 1.0)]];
        let s = NurbsSurface::from_grid_bilinear(&g);
        assert!(s.eval(0.5, 0.5).abs_diff_eq(DVec3::new(0.5, 0.5, 0.25), 1e-12));
        let d = s.derivs(0.5, 0.5, 1);
        assert!(d[1][0].abs_diff_eq(DVec3::new(1.0, 0.0, 0.5), 1e-12));
        assert!(d[0][1].abs_diff_eq(DVec3::new(0.0, 1.0, 0.5), 1e-12));
    }
}
