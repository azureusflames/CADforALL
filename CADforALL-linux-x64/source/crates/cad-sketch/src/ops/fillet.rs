//! Fillet a corner between two lines with a tangent arc.

use super::corner::{find_corner, Corner};
use crate::error::{SketchError, SketchResult};
use crate::model::{ConstraintKind, Sketch};
use cad_core::{cross2, DVec2};

/// Geometry of a corner: (corner position, unit dirs to the far ends, lengths).
pub(crate) fn corner_frame(sk: &Sketch, c: &Corner) -> SketchResult<(DVec2, DVec2, DVec2, f64, f64)> {
    let pos = |p: u64| sk.point_pos(p).ok_or(SketchError::UnknownEntity(p));
    let p = pos(c.end_a)?;
    let (a, b) = (pos(c.far_a)? - p, pos(c.far_b)? - p);
    let (la, lb) = (a.length(), b.length());
    if la < 1e-12 || lb < 1e-12 {
        return Err(SketchError::Degenerate("zero-length line at corner".into()));
    }
    Ok((p, a / la, b / lb, la, lb))
}

/// Separate the two lines at the corner: line A keeps `end_a`, line B gets its
/// own point (coincidences between the two end points are removed), and drop
/// stale `Fix` constraints on the shortened lines and moved endpoints.
pub(crate) fn detach_corner(sk: &mut Sketch, c: &Corner) -> u64 {
    let pb = if c.end_a == c.end_b {
        let q = sk.add_point(sk.point_pos(c.end_a).unwrap_or_default());
        if let Some(e) = sk.entities.get_mut(&c.line_b) {
            e.geom.replace_point(c.end_a, q);
        }
        q
    } else {
        let group = sk.coincident_group(c.end_a);
        sk.constraints.retain(|_, k| match k.kind {
            ConstraintKind::Coincident { a, b } => !(group.contains(&a) && group.contains(&b)),
            _ => true,
        });
        c.end_b
    };
    sk.constraints.retain(|_, k| {
        !matches!(k.kind, ConstraintKind::Fix { entity, .. } if entity == c.line_a || entity == c.line_b || entity == c.end_a || entity == pb)
    });
    pb
}

/// Replace the sharp corner at `point` by an arc of `radius` tangent to both lines.
/// Adds tangency constraints and a driving radius dimension. Returns the arc id.
pub fn fillet(sk: &mut Sketch, point: u64, radius: f64) -> SketchResult<u64> {
    if !radius.is_finite() || radius <= 0.0 {
        return Err(SketchError::Degenerate("fillet radius must be positive and finite".into()));
    }
    let c = find_corner(sk, point)?;
    let (p, ua, ub, la, lb) = corner_frame(sk, &c)?;
    let theta = ua.dot(ub).clamp(-1.0, 1.0).acos();
    if theta < 1e-6 || theta > std::f64::consts::PI - 1e-6 {
        return Err(SketchError::Degenerate("lines are parallel at the corner".into()));
    }
    let dist = radius / (theta * 0.5).tan();
    if dist >= la || dist >= lb {
        return Err(SketchError::Degenerate("fillet radius too large".into()));
    }
    let (ta, tb) = (p + ua * dist, p + ub * dist);
    let center = p + (ua + ub).normalize() * (radius / (theta * 0.5).sin());
    let pb = detach_corner(sk, &c);
    sk.set_point_pos(c.end_a, ta);
    sk.set_point_pos(pb, tb);
    let cpt = sk.add_point(center);
    let ccw = cross2(ta - center, tb - center) > 0.0;
    let arc = if ccw { sk.add_arc_between(cpt, c.end_a, pb, true) } else { sk.add_arc_between(cpt, pb, c.end_a, true) };
    sk.add_constraint(ConstraintKind::Tangent { a: c.line_a, b: arc, internal: false });
    sk.add_constraint(ConstraintKind::Tangent { a: c.line_b, b: arc, internal: false });
    sk.add_dimension(ConstraintKind::Radius { curve: arc }, radius);
    Ok(arc)
}
