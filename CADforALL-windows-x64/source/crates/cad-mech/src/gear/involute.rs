//! Involute function helpers.

/// inv(α) = tan α − α.
pub fn inv(a: f64) -> f64 {
    a.tan() - a
}

/// Inverse of the involute function (Newton iteration), for 0 <= v < ~1.
pub fn inv_inverse(v: f64) -> f64 {
    if v <= 0.0 {
        return 0.0;
    }
    // Good start: Cheng's approximation.
    let mut a = (3.0 * v).cbrt() - 0.2 * v;
    for _ in 0..50 {
        let f = inv(a) - v;
        let df = a.tan().powi(2);
        if df.abs() < 1e-300 {
            break;
        }
        let step = f / df;
        a -= step;
        a = a.clamp(1e-9, 1.55);
        if step.abs() < 1e-15 {
            break;
        }
    }
    a
}

/// Tooth thickness (arc length) at radius `r` given thickness `s` on the
/// reference circle of radius `r_ref`, pressure angle `alpha` (transverse).
pub fn thickness_at(r: f64, s: f64, r_ref: f64, alpha: f64) -> f64 {
    let rb = r_ref * alpha.cos();
    if r < rb {
        return f64::NAN;
    }
    let ar = (rb / r).acos();
    2.0 * r * (s / (2.0 * r_ref) + inv(alpha) - inv(ar))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inverse_roundtrip() {
        for deg in [5.0f64, 14.5, 20.0, 25.0, 35.0, 50.0] {
            let a = deg.to_radians();
            assert!((inv_inverse(inv(a)) - a).abs() < 1e-12, "{deg}");
        }
        assert!((inv(20f64.to_radians()) - 0.014904).abs() < 1e-6);
    }
}
