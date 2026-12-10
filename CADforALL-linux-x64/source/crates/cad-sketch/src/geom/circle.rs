//! Small circle helpers.

use cad_core::{cross2, DVec2};

/// Circle through three points (None if collinear).
pub fn circumcircle(a: DVec2, b: DVec2, c: DVec2) -> Option<(DVec2, f64)> {
    let d = 2.0 * cross2(b - a, c - a);
    let scale = (b - a).length().max((c - a).length()).max(1e-300);
    if d.abs() < 1e-12 * scale * scale {
        return None;
    }
    let (ab, ac) = (b - a, c - a);
    let ux = (ac.y * ab.length_squared() - ab.y * ac.length_squared()) / d;
    let uy = (ab.x * ac.length_squared() - ac.x * ab.length_squared()) / d;
    let center = a + DVec2::new(ux, uy);
    Some((center, (center - a).length()))
}

/// Angle of `p` around `c`.
pub fn angle_of(c: DVec2, p: DVec2) -> f64 {
    let d = p - c;
    d.y.atan2(d.x)
}

/// Point on a circle at an angle.
pub fn on_circle(c: DVec2, r: f64, ang: f64) -> DVec2 {
    c + DVec2::new(ang.cos(), ang.sin()) * r
}
