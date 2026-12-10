//! Arc-length resampling of closed polylines (for lofts).

use cad_core::DVec3;

/// `n` points equally spaced by arc length along an open polyline from its
/// first point (included) to its last point (excluded).
pub fn resample_open(p: &[DVec3], n: usize) -> Vec<DVec3> {
    let lens: Vec<f64> = p.windows(2).map(|w| (w[1] - w[0]).length()).collect();
    let total: f64 = lens.iter().sum();
    let mut out = Vec::with_capacity(n);
    let (mut seg, mut acc) = (0usize, 0.0);
    for i in 0..n {
        let target = total * i as f64 / n as f64;
        while seg + 1 < lens.len() && acc + lens[seg] < target {
            acc += lens[seg];
            seg += 1;
        }
        let f = if lens.is_empty() || lens[seg] <= 0.0 { 0.0 } else { ((target - acc) / lens[seg]).clamp(0.0, 1.0) };
        out.push(if lens.is_empty() { p[0] } else { p[seg].lerp(p[seg + 1], f) });
    }
    out
}

/// Rotate `b` (cyclically) to best match `a` point by point after removing
/// both centroids.
pub fn best_shift(a: &[DVec3], b: &[DVec3]) -> usize {
    let ca = a.iter().copied().sum::<DVec3>() / a.len() as f64;
    let cb = b.iter().copied().sum::<DVec3>() / b.len() as f64;
    let n = a.len();
    (0..n)
        .min_by(|&s, &t| {
            let cost = |sh: usize| (0..n).map(|i| ((a[i] - ca) - (b[(i + sh) % n] - cb)).length_squared()).sum::<f64>();
            cost(s).total_cmp(&cost(t))
        })
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resample_square() {
        let sq = [DVec3::ZERO, DVec3::X, DVec3::new(1.0, 1.0, 0.0), DVec3::Y, DVec3::ZERO];
        let r = resample_open(&sq, 8);
        assert_eq!(r.len(), 8);
        assert!(r[2].abs_diff_eq(DVec3::X, 1e-12));
        assert!(r[5].abs_diff_eq(DVec3::new(0.5, 1.0, 0.0), 1e-12));
        let shifted: Vec<DVec3> = (0..8).map(|i| r[(i + 3) % 8]).collect();
        assert_eq!(best_shift(&r, &shifted), 5);
    }
}
