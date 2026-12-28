//! Minimum-norm least-squares solution of small 3D linear systems `N d = c`,
//! used to offset or project vertices against several face planes/surfaces.

use cad_core::{DMat3, DVec3};

/// Find the minimum-norm least-squares `d` satisfying `n_i · d = c_i` across
/// all constraints (Moore-Penrose pseudoinverse via 3×3 symmetric Jacobi
/// eigendecomposition of `N^T N`). Handles rank 0, 1, 2, and 3, anti-parallel
/// normals `(+n, -n)`, and coplanar multi-facet constraints uniformly.
pub fn min_norm_offset(cons: &[(DVec3, f64)]) -> DVec3 {
    let (d, _) = min_norm_offset_ranked(cons, 1e-10);
    d
}

/// Like [`min_norm_offset`], also returning the numerical rank (0..=3) under
/// relative eigenvalue threshold `rel_tol`.
pub fn min_norm_offset_ranked(cons: &[(DVec3, f64)], rel_tol: f64) -> (DVec3, usize) {
    if cons.is_empty() {
        return (DVec3::ZERO, 0);
    }
    let mut ata = [[0.0f64; 3]; 3];
    let mut atc = DVec3::ZERO;
    for &(n, c) in cons {
        let len2 = n.length_squared();
        if len2 <= 1e-30 || !c.is_finite() || !len2.is_finite() {
            continue;
        }
        let w = 1.0 / len2;
        let arr = n.to_array();
        for r in 0..3 {
            for col in 0..3 {
                ata[r][col] += arr[r] * arr[col] * w;
            }
        }
        atc += n * (c * w);
    }
    let (evals, evecs) = jacobi_3x3(ata);
    let emax = evals[0].max(evals[1]).max(evals[2]);
    if emax <= 1e-30 {
        return (DVec3::ZERO, 0);
    }
    let thresh = emax * rel_tol;
    let mut d = DVec3::ZERO;
    let mut rank = 0;
    for k in 0..3 {
        if evals[k] > thresh {
            rank += 1;
            let vk = evecs.col(k);
            d += vk * (vk.dot(atc) / evals[k]);
        }
    }
    (d, rank)
}

/// Symmetric 3×3 Jacobi eigendecomposition: returns `(eigenvalues, V)` where
/// columns of `V` are orthonormal eigenvectors.
fn jacobi_3x3(mut a: [[f64; 3]; 3]) -> ([f64; 3], DMat3) {
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..24 {
        let mut p = 0;
        let mut q = 1;
        let mut max_off = a[0][1].abs();
        for &(i, j) in &[(0, 2), (1, 2)] {
            if a[i][j].abs() > max_off {
                max_off = a[i][j].abs();
                p = i;
                q = j;
            }
        }
        if max_off <= 1e-15 * (a[0][0].abs() + a[1][1].abs() + a[2][2].abs()).max(1e-30) {
            break;
        }
        let tau = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
        let t = if tau >= 0.0 {
            1.0 / (tau + (1.0 + tau * tau).sqrt())
        } else {
            -1.0 / (-tau + (1.0 + tau * tau).sqrt())
        };
        let c = 1.0 / (1.0 + t * t).sqrt();
        let s = t * c;
        let app = a[p][p] - t * a[p][q];
        let aqq = a[q][q] + t * a[p][q];
        a[p][p] = app;
        a[q][q] = aqq;
        a[p][q] = 0.0;
        a[q][p] = 0.0;
        let r = 3 - p - q;
        let apr = c * a[p][r] - s * a[q][r];
        let aqr = s * a[p][r] + c * a[q][r];
        a[p][r] = apr;
        a[r][p] = apr;
        a[q][r] = aqr;
        a[r][q] = aqr;
        for row in &mut v {
            let vp = c * row[p] - s * row[q];
            let vq = s * row[p] + c * row[q];
            row[p] = vp;
            row[q] = vq;
        }
    }
    let cols = DMat3::from_cols(
        DVec3::new(v[0][0], v[1][0], v[2][0]),
        DVec3::new(v[0][1], v[1][1], v[2][1]),
        DVec3::new(v[0][2], v[1][2], v[2][2]),
    );
    ([a[0][0], a[1][1], a[2][2]], cols)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corner_of_box() {
        let d = min_norm_offset(&[(DVec3::X, -1.0), (DVec3::Y, -1.0), (DVec3::Z, 0.0)]);
        assert!(d.abs_diff_eq(DVec3::new(-1.0, -1.0, 0.0), 1e-12));
        let d = min_norm_offset(&[(DVec3::X, -1.0), (DVec3::Y, -2.0)]);
        assert!(d.abs_diff_eq(DVec3::new(-1.0, -2.0, 0.0), 1e-12));
    }

    #[test]
    fn handles_antiparallel_and_coplanar_rank2_systems() {
        // Anti-parallel coplanar normals (+Z and -Z) + transverse (+X).
        let d = min_norm_offset(&[(DVec3::Z, 2.0), (DVec3::NEG_Z, -2.0), (DVec3::X, -3.0)]);
        assert!(d.abs_diff_eq(DVec3::new(-3.0, 0.0, 2.0), 1e-12));

        // Three distinct coplanar normals in XY (rank 2) defining point (1, 2, 0).
        let target = DVec3::new(1.0, 2.0, 0.0);
        let n1 = DVec3::X;
        let n2 = DVec3::new(0.6, 0.8, 0.0);
        let n3 = DVec3::new(-0.8, 0.6, 0.0);
        let d = min_norm_offset(&[(n1, n1.dot(target)), (n2, n2.dot(target)), (n3, n3.dot(target))]);
        assert!(d.abs_diff_eq(target, 1e-12));
    }
}
