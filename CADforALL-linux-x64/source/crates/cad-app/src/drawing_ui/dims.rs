//! Dimension construction math (sheet / view-local geometry → annotation
//! parameters as cad-drawing renders them).

use cad_core::DVec2;
use cad_drawing::annotation::LinearOrientation;

/// Unit normal along which a linear dimension's offset is measured.
pub fn linear_normal(q1: DVec2, q2: DVec2, o: LinearOrientation) -> DVec2 {
    match o {
        LinearOrientation::Horizontal => DVec2::Y,
        LinearOrientation::Vertical => DVec2::X,
        LinearOrientation::Aligned => {
            let d = (q2 - q1).normalize_or_zero();
            DVec2::new(-d.y, d.x)
        }
    }
}

/// Map a desired sheet coordinate along the linear dimension normal onto the
/// signed `offset` convention used by `cad-drawing`'s renderer (`>= 0` from
/// `hi = max(q1·n, q2·n)`, `< 0` from `lo = min(q1·n, q2·n)`).
pub fn linear_offset_from_coord(lo: f64, hi: f64, coord: f64) -> f64 {
    if coord >= hi {
        coord - hi
    } else if coord < lo {
        coord - lo
    } else if coord - lo < hi - coord {
        -1e-6
    } else {
        0.0
    }
}

/// Offset (sheet mm) that puts the dimension line through `cursor`
/// (all points in sheet coordinates), matching cad-drawing's renderer.
pub fn linear_offset(q1: DVec2, q2: DVec2, o: LinearOrientation, cursor: DVec2) -> f64 {
    let n = linear_normal(q1, q2, o);
    let c = cursor.dot(n);
    match o {
        LinearOrientation::Aligned => c - q1.dot(n),
        _ => {
            let (a, b) = (q1.dot(n), q2.dot(n));
            linear_offset_from_coord(a.min(b), a.max(b), c)
        }
    }
}

/// Intersection of the infinite lines a1–a2 and b1–b2.
pub fn line_intersection(a1: DVec2, a2: DVec2, b1: DVec2, b2: DVec2) -> Option<DVec2> {
    let (da, db) = (a2 - a1, b2 - b1);
    let den = da.perp_dot(db);
    if den.abs() < 1e-12 * da.length() * db.length() {
        return None;
    }
    Some(a1 + da * ((b1 - a1).perp_dot(db) / den))
}

/// Angle dimension between two lines through `vertex` with directions
/// `u1`, `u2`: picks the pair of half-lines whose (CCW, < 180°) sector
/// contains `cursor` and returns (p1, p2) one unit along each.
pub fn angle_points(vertex: DVec2, u1: DVec2, u2: DVec2, cursor: DVec2) -> (DVec2, DVec2) {
    let c = cursor - vertex;
    let (u1, u2) = (u1.normalize_or_zero(), u2.normalize_or_zero());
    let ccw = |a: DVec2, b: DVec2| {
        let t = a.angle_to(b);
        if t < 0.0 { t + std::f64::consts::TAU } else { t }
    };
    let mut best = (u1, u2, f64::INFINITY);
    for a in [u1, -u1] {
        for b in [u2, -u2] {
            for (p, q) in [(a, b), (b, a)] {
                let sweep = ccw(p, q);
                if sweep > 1e-9 && sweep < std::f64::consts::PI && ccw(p, c) <= sweep && sweep < best.2 + 1e-12 {
                    // Smallest containing sector wins (they partition the plane).
                    best = (p, q, sweep);
                }
            }
        }
    }
    (vertex + best.0, vertex + best.1)
}

/// The point of a circle in the direction of `cursor`.
pub fn on_circle_toward(center: DVec2, radius: f64, cursor: DVec2) -> DVec2 {
    let d = cursor - center;
    let d = if d.length_squared() > 1e-18 { d.normalize() } else { DVec2::new(std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2) };
    center + d * radius
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_offsets_match_renderer_convention() {
        let (q1, q2) = (DVec2::new(0.0, 0.0), DVec2::new(30.0, 4.0));
        // Horizontal: normal +Y, hi = 4, lo = 0.
        assert!((linear_offset(q1, q2, LinearOrientation::Horizontal, DVec2::new(10.0, 14.0)) - 10.0).abs() < 1e-12);
        assert!((linear_offset(q1, q2, LinearOrientation::Horizontal, DVec2::new(10.0, -6.0)) + 6.0).abs() < 1e-12);
        // Vertical: normal +X, hi = 30, lo = 0. Cursor at x = -8 -> -8; cursor at x = 40 -> +10.
        assert!((linear_offset(q1, q2, LinearOrientation::Vertical, DVec2::new(-8.0, 0.0)) + 8.0).abs() < 1e-12);
        assert!((linear_offset(q1, q2, LinearOrientation::Vertical, DVec2::new(40.0, 0.0)) - 10.0).abs() < 1e-12);
        let a = linear_offset(DVec2::ZERO, DVec2::new(10.0, 0.0), LinearOrientation::Aligned, DVec2::new(3.0, 5.0));
        assert!((a - 5.0).abs() < 1e-12);
    }

    #[test]
    fn angle_sector_follows_cursor() {
        let v = DVec2::ZERO;
        let (p1, p2) = angle_points(v, DVec2::X, DVec2::Y, DVec2::new(1.0, 1.0));
        assert!((p1 - DVec2::X).length() < 1e-12 && (p2 - DVec2::Y).length() < 1e-12);
        let (p1, p2) = angle_points(v, DVec2::X, DVec2::Y, DVec2::new(-1.0, 1.0));
        assert!((p1 - DVec2::Y).length() < 1e-12 && (p2 - DVec2::NEG_X).length() < 1e-12);
        let (p1, p2) = angle_points(v, DVec2::X, DVec2::Y, DVec2::new(1.0, -2.0));
        assert!((p1 - DVec2::NEG_Y).length() < 1e-12 && (p2 - DVec2::X).length() < 1e-12);
        let x = line_intersection(DVec2::new(0.0, 1.0), DVec2::new(2.0, 1.0), DVec2::new(1.0, 0.0), DVec2::new(1.0, 5.0)).unwrap();
        assert!((x - DVec2::new(1.0, 1.0)).length() < 1e-12);
        assert!(line_intersection(DVec2::ZERO, DVec2::X, DVec2::Y, DVec2::new(1.0, 1.0)).is_none());
        let p = on_circle_toward(DVec2::new(1.0, 1.0), 2.0, DVec2::new(1.0, 10.0));
        assert!((p - DVec2::new(1.0, 3.0)).length() < 1e-12);
    }
}
