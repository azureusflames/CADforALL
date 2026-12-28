//! Conservative axis-aligned bounding boxes of curves (for pair pre-filtering).

use cad_core::DVec2;
use cad_geom::Curve2;

/// `(min, max)` containing the whole curve (control-polygon hull for splines,
/// full circle for arcs, major radius for ellipses).
pub fn curve_bbox(c: &Curve2) -> (DVec2, DVec2) {
    match c {
        Curve2::Line { a, b } => (a.min(*b), a.max(*b)),
        Curve2::Arc { center, radius, .. } | Curve2::Circle { center, radius } => {
            (*center - DVec2::splat(*radius), *center + DVec2::splat(*radius))
        }
        Curve2::Ellipse { center, major, ratio, .. } => {
            let r = major.length() * ratio.abs().max(1.0);
            (*center - DVec2::splat(r), *center + DVec2::splat(r))
        }
        Curve2::BSpline { control, .. } => control
            .iter()
            .fold((DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)), |(lo, hi), p| (lo.min(*p), hi.max(*p))),
    }
}

/// Do two boxes overlap when grown by `tol`?
pub fn boxes_touch(a: &(DVec2, DVec2), b: &(DVec2, DVec2), tol: f64) -> bool {
    !(a.1.x + tol < b.0.x || b.1.x + tol < a.0.x || a.1.y + tol < b.0.y || b.1.y + tol < a.0.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spline_box_contains_curve() {
        let c = Curve2::BSpline {
            degree: 2,
            control: vec![DVec2::ZERO, DVec2::new(1.0, 2.0), DVec2::new(2.0, 0.0)],
            weights: vec![],
            knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        };
        let b = curve_bbox(&c);
        for i in 0..=10 {
            let p = c.point_at(i as f64 / 10.0);
            assert!(p.cmpge(b.0).all() && p.cmple(b.1).all());
        }
        assert!(!boxes_touch(&b, &(DVec2::new(3.0, 0.0), DVec2::new(4.0, 1.0)), 0.1));
    }
}
