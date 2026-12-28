//! Variable-radius fillets and fillet options (corner setback).

use super::{apply_edge_tools, Profile};
use crate::error::{invalid, KResult};
use crate::solid::Solid;
use cad_core::{EdgeTag, Role};

/// Fillet parameters. `radius_points` are `(u, radius)` pairs with `u` the
/// normalised arc length along each tangent chain (0 = chain start, 1 =
/// chain end); between them the radius varies linearly (or with a smooth
/// cubic ease when `smooth`); outside the first / last point it is constant.
/// Without points the fillet has the constant `radius`.
#[derive(Clone, Debug, PartialEq)]
pub struct FilletSpec {
    pub radius: f64,
    pub radius_points: Vec<(f64, f64)>,
    pub smooth: bool,
    /// Corner setback factor (≥ 1): 1 = minimal (sphere patch for equal
    /// radii); larger values start the corner blend further from the vertex.
    pub setback: f64,
}

impl FilletSpec {
    pub fn constant(radius: f64) -> Self {
        FilletSpec { radius, radius_points: Vec::new(), smooth: false, setback: 1.0 }
    }

    /// Radius at normalised arc length `u`.
    pub fn radius_at(&self, u: f64) -> f64 {
        let pts = &self.radius_points;
        if pts.is_empty() {
            return self.radius;
        }
        if u <= pts[0].0 {
            return pts[0].1;
        }
        for w in pts.windows(2) {
            let ((u0, r0), (u1, r1)) = (w[0], w[1]);
            if u <= u1 {
                let mut t = if u1 > u0 { (u - u0) / (u1 - u0) } else { 1.0 };
                if self.smooth {
                    t = t * t * (3.0 - 2.0 * t);
                }
                return r0 + (r1 - r0) * t;
            }
        }
        pts[pts.len() - 1].1
    }
}

/// Fillet with a [`FilletSpec`] (variable radius, corner setback).
pub fn fillet_with(s: &Solid, feature: u64, edges: &[EdgeTag], spec: &FilletSpec) -> KResult<Solid> {
    let mut spec = spec.clone();
    spec.radius_points.sort_by(|a, b| a.0.total_cmp(&b.0));
    if spec.radius_points.iter().any(|(u, r)| !(0.0..=1.0).contains(u) || !r.is_finite() || *r <= 0.0) {
        return invalid("radius points need 0 <= u <= 1 and positive radii");
    }
    if spec.radius_points.is_empty() && (!spec.radius.is_finite() || spec.radius <= 0.0) {
        return invalid("fillet radius must be positive");
    }
    if !spec.setback.is_finite() || spec.setback < 1.0 {
        return invalid("corner setback factor must be >= 1");
    }
    apply_edge_tools(s, feature, edges, Role::Fillet, &|_, st| Ok(Profile::Round(spec.radius_at(st.u))), spec.setback)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radius_interpolation() {
        let s = FilletSpec { radius: 1.0, radius_points: vec![(0.0, 1.0), (1.0, 3.0)], smooth: false, setback: 1.0 };
        assert!((s.radius_at(0.5) - 2.0).abs() < 1e-12);
        assert!((s.radius_at(2.0) - 3.0).abs() < 1e-12);
        let sm = FilletSpec { smooth: true, ..s.clone() };
        assert!((sm.radius_at(0.25) - (1.0 + 2.0 * 0.15625)).abs() < 1e-12);
    }
}
