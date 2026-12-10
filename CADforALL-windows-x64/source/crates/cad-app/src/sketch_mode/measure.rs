//! Measure the current value of a dimensional constraint kind (mirrors the
//! solver's residual definitions in `cad_sketch::solver::residual::dim`).

use cad_core::{cross2, DVec2};
use cad_geom::curve2::arc_sweep;
use cad_sketch::{ConstraintKind, Geometry, Sketch};

/// Signed distance of `p` from the infinite line `a`–`b`.
pub fn line_dist(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let d = (b - a).normalize_or_zero();
    cross2(d, p - a)
}

/// Anchor used by horizontal / vertical distances.
pub fn axis_anchor(sk: &Sketch, id: u64) -> Option<DVec2> {
    match sk.geometry(id)? {
        Geometry::Point { pos } => Some(*pos),
        Geometry::Line { .. } => sk.line_endpoints(id).map(|l| l.0),
        _ => center_of(sk, id),
    }
}

/// Centre of a circle / arc / ellipse.
pub fn center_of(sk: &Sketch, id: u64) -> Option<DVec2> {
    match sk.geometry(id)? {
        Geometry::Circle { center, .. } | Geometry::Arc { center, .. } | Geometry::Ellipse { center, .. } => sk.point_pos(*center),
        _ => None,
    }
}

fn distance(sk: &Sketch, a: u64, b: u64) -> Option<f64> {
    let (ga, gb) = (sk.geometry(a)?, sk.geometry(b)?);
    Some(match (ga, gb) {
        (Geometry::Point { pos: p }, Geometry::Point { pos: q }) => (*p - *q).length(),
        (Geometry::Point { pos }, Geometry::Line { .. }) => {
            let (l0, l1) = sk.line_endpoints(b)?;
            line_dist(*pos, l0, l1).abs()
        }
        (Geometry::Line { .. }, Geometry::Point { .. }) => distance(sk, b, a)?,
        (Geometry::Line { .. }, Geometry::Line { .. }) => {
            let (a0, a1) = sk.line_endpoints(a)?;
            let (b0, b1) = sk.line_endpoints(b)?;
            line_dist((a0 + a1) * 0.5, b0, b1).abs()
        }
        (Geometry::Point { pos }, _) if gb.is_circular() => {
            let (c, r) = sk.circle_of(b)?;
            ((*pos - c).length() - r).abs()
        }
        (_, Geometry::Point { .. }) if ga.is_circular() => distance(sk, b, a)?,
        (Geometry::Line { .. }, _) if gb.is_circular() => {
            let (l0, l1) = sk.line_endpoints(a)?;
            let (c, r) = sk.circle_of(b)?;
            line_dist(c, l0, l1).abs() - r
        }
        (_, Geometry::Line { .. }) if ga.is_circular() => distance(sk, b, a)?,
        _ => return None,
    })
}

/// Current value (mm / rad) of a dimensional kind, `None` if unsupported.
pub fn measure(sk: &Sketch, k: &ConstraintKind) -> Option<f64> {
    use ConstraintKind::*;
    match k {
        Distance { a, b } => distance(sk, *a, *b),
        HorizontalDistance { a, b } => Some((axis_anchor(sk, *b)?.x - axis_anchor(sk, *a)?.x).abs()),
        VerticalDistance { a, b } => Some((axis_anchor(sk, *b)?.y - axis_anchor(sk, *a)?.y).abs()),
        Length { line } => match sk.geometry(*line)? {
            Geometry::Line { .. } => sk.line_endpoints(*line).map(|(a, b)| (b - a).length()),
            Geometry::Arc { center, start, end, ccw } => {
                let c = sk.point_pos(*center)?;
                let (s, e) = (sk.point_pos(*start)? - c, sk.point_pos(*end)? - c);
                Some(s.length() * arc_sweep(s.y.atan2(s.x), e.y.atan2(e.x), *ccw).abs())
            }
            _ => None,
        },
        Radius { curve } => sk.circle_of(*curve).map(|c| c.1),
        Diameter { curve } => sk.circle_of(*curve).map(|c| c.1 * 2.0),
        Angle { a, b, supplementary } => {
            let (a0, a1) = sk.line_endpoints(*a)?;
            let (b0, b1) = sk.line_endpoints(*b)?;
            let (da, db) = ((a1 - a0).normalize_or_zero(), (b1 - b0).normalize_or_zero());
            let th = cross2(da, db).abs().atan2(da.dot(db));
            Some(if *supplementary { std::f64::consts::PI - th } else { th })
        }
        _ => None,
    }
}
