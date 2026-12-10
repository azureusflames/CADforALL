//! Bézier pieces as B-splines, degenerate-piece detection, contour area.

use cad_core::{cross2, DVec2};
use cad_geom::Curve2;

/// Distance of `p` from the chord `a`–`b`.
fn chord_dist(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let d = b - a;
    let l = d.length();
    if l < 1e-300 {
        return (p - a).length();
    }
    cross2(p - a, d).abs() / l
}

/// A Bézier piece through control points `pts` (2 = line, 3 = quadratic,
/// 4 = cubic) as an exact curve; collapses to a line when all inner control points
/// lie within `tol` of the chord and between its ends.
pub fn bezier(pts: &[DVec2], tol: f64) -> Curve2 {
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    let inner = &pts[1..pts.len() - 1];
    let d = b - a;
    let flat = inner.iter().all(|p| {
        let s = (*p - a).dot(d) / d.length_squared().max(1e-300);
        chord_dist(*p, a, b) <= tol && (-1e-9..=1.0 + 1e-9).contains(&s)
    });
    if inner.is_empty() || flat {
        return Curve2::Line { a, b };
    }
    let p = pts.len() - 1;
    let knots = std::iter::repeat_n(0.0, p + 1).chain(std::iter::repeat_n(1.0, p + 1)).collect();
    Curve2::BSpline { degree: p, control: pts.to_vec(), weights: vec![], knots }
}

/// Signed area of a closed contour (positive = CCW), from its control polygon
/// (exact enough for orientation/size checks of glyph contours).
pub fn contour_signed_area(c: &[Curve2]) -> f64 {
    let mut pts = Vec::new();
    for s in c {
        pts.extend(s.tessellate(1e-3).into_iter().skip(1));
    }
    let n = pts.len();
    (0..n).map(|i| cross2(pts[i], pts[(i + 1) % n])).sum::<f64>() * 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_quad_becomes_line() {
        let c = bezier(&[DVec2::ZERO, DVec2::new(1.0, 1e-9), DVec2::new(2.0, 0.0)], 1e-6);
        assert!(matches!(c, Curve2::Line { .. }));
        let q = bezier(&[DVec2::ZERO, DVec2::new(1.0, 1.0), DVec2::new(2.0, 0.0)], 1e-6);
        assert!(matches!(q, Curve2::BSpline { degree: 2, .. }));
        assert!((q.point_at(0.5) - DVec2::new(1.0, 0.5)).length() < 1e-12);
    }

    #[test]
    fn square_area() {
        let p = [DVec2::ZERO, DVec2::X, DVec2::ONE, DVec2::Y];
        let c: Vec<Curve2> = (0..4).map(|i| Curve2::Line { a: p[i], b: p[(i + 1) % 4] }).collect();
        assert!((contour_signed_area(&c) - 1.0).abs() < 1e-12);
    }
}
