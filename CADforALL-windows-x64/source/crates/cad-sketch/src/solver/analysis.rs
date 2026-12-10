//! Rank / degree-of-freedom analysis of a Jacobian.

use nalgebra::DMatrix;

/// Result of analysing a cluster Jacobian at the solution.
#[derive(Clone, Debug, Default)]
pub(crate) struct Analysis {
    pub rank: usize,
    /// Per column: does the parameter stay put under every infinitesimal motion?
    pub determined: Vec<bool>,
    /// Rows that take part in a linear dependency (redundant constraints).
    pub redundant_rows: Vec<usize>,
}

const RANK_TOL: f64 = 1e-8;

/// Singular values and the full (n x n) right singular basis of `m` (rows padded).
fn full_right_basis(m: &DMatrix<f64>) -> (Vec<f64>, DMatrix<f64>) {
    let (r, c) = m.shape();
    let padded = if r < c { m.clone().resize_vertically(c, 0.0) } else { m.clone() };
    let svd = padded.svd(false, true);
    let vt = svd.v_t.unwrap_or_else(|| DMatrix::zeros(c, c));
    (svd.singular_values.iter().copied().collect(), vt)
}

fn null_rows(sv: &[f64], tol: f64) -> Vec<usize> {
    sv.iter().enumerate().filter(|(_, s)| **s <= tol).map(|(i, _)| i).collect()
}

/// Analyse the Jacobian `j` (rows = residuals, columns = free parameters).
pub(crate) fn analyze(j: &DMatrix<f64>) -> Analysis {
    let (m, n) = j.shape();
    if n == 0 {
        return Analysis { rank: 0, determined: vec![], redundant_rows: vec![] };
    }
    if m == 0 {
        return Analysis { rank: 0, determined: vec![false; n], redundant_rows: vec![] };
    }
    let (sv, vt) = full_right_basis(j);
    let smax = sv.iter().cloned().fold(0.0, f64::max);
    let tol = RANK_TOL * smax.max(1.0);
    let rank = sv.iter().filter(|s| **s > tol).count();
    let null = null_rows(&sv, tol);
    let determined = (0..n).map(|c| null.iter().map(|&i| vt[(i, c)].powi(2)).sum::<f64>() < 1e-10).collect();
    // left null space: right null space of J^T
    let mut redundant_rows = Vec::new();
    if m > rank {
        let (svt, ut) = full_right_basis(&j.transpose());
        let lnull = null_rows(&svt, tol);
        for row in 0..m {
            if lnull.iter().map(|&i| ut[(i, row)].powi(2)).sum::<f64>() > 1e-10 {
                redundant_rows.push(row);
            }
        }
    }
    Analysis { rank, determined, redundant_rows }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rank_and_null_space() {
        // x0 fixed by row 0, x1 & x2 coupled, duplicated row 2
        let j = DMatrix::from_row_slice(3, 3, &[1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 2.0, 2.0]);
        let a = analyze(&j);
        assert_eq!(a.rank, 2);
        assert_eq!(a.determined, vec![true, false, false]);
        assert_eq!(a.redundant_rows, vec![1, 2]);
    }
}
