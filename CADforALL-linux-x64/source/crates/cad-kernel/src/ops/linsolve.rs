//! Minimum-norm solution of small linear systems `N d = c` (k <= 3 rows of
//! 3D normals), used to offset vertices against several face planes.

use cad_core::DVec3;

/// Find the smallest `d` with `n_i . d = c_i` for every constraint. Nearly
/// parallel normals are merged first. For more than three independent
/// constraints a least-squares solution is returned.
pub fn min_norm_offset(cons: &[(DVec3, f64)]) -> DVec3 {
    let mut uniq: Vec<(DVec3, f64)> = Vec::new();
    for &(n, c) in cons {
        if !uniq.iter().any(|(m, _)| m.dot(n) > 1.0 - 1e-6) {
            uniq.push((n, c));
        }
    }
    match uniq.len() {
        0 => DVec3::ZERO,
        1 => uniq[0].0 * uniq[0].1,
        2 => {
            // d = a n1 + b n2.
            let (n1, c1) = uniq[0];
            let (n2, c2) = uniq[1];
            let g = n1.dot(n2);
            let det = 1.0 - g * g;
            if det.abs() < 1e-12 {
                return n1 * c1;
            }
            let a = (c1 - g * c2) / det;
            let b = (c2 - g * c1) / det;
            n1 * a + n2 * b
        }
        _ => {
            // Least squares: (N^T N) d = N^T c.
            let mut ata = cad_core::DMat3::ZERO;
            let mut atc = DVec3::ZERO;
            for (n, c) in &uniq {
                ata += cad_core::DMat3::from_cols(*n * n.x, *n * n.y, *n * n.z);
                atc += *n * *c;
            }
            if ata.determinant().abs() < 1e-12 {
                return uniq[0].0 * uniq[0].1;
            }
            ata.inverse() * atc
        }
    }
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
}
