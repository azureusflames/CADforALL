//! Polyline bulge → arc conversion.

use cad_core::DVec2;
use cad_geom::Curve2;

/// Segment `a → b` with DXF bulge `b = tan(sweep/4)` (positive = CCW).
/// Returns a line for (near) zero bulge or a degenerate chord.
pub fn bulge_to_arc(a: DVec2, b: DVec2, bulge: f64) -> Curve2 {
    let d = b - a;
    if bulge.abs() < 1e-12 || !bulge.is_finite() || d.length() < 1e-12 {
        return Curve2::Line { a, b };
    }
    let mid = (a + b) * 0.5;
    let perp = DVec2::new(-d.y, d.x);
    let center = mid + perp * ((1.0 - bulge * bulge) / (4.0 * bulge));
    let radius = (a - center).length();
    Curve2::Arc {
        center,
        radius,
        start_angle: (a - center).y.atan2((a - center).x),
        end_angle: (b - center).y.atan2((b - center).x),
        ccw: bulge > 0.0,
    }
}

/// Convert polyline vertices with per-vertex bulges into curves.
pub fn polyline_curves(pts: &[(DVec2, f64)], closed: bool) -> Vec<Curve2> {
    let n = pts.len();
    let segs = if closed { n } else { n.saturating_sub(1) };
    (0..segs)
        .filter_map(|i| {
            let (a, bulge) = pts[i];
            let b = pts[(i + 1) % n].0;
            ((b - a).length() > 1e-12).then(|| bulge_to_arc(a, b, bulge))
        })
        .collect()
}
