//! Offset curves and connected chains.

use crate::error::{SketchError, SketchResult};
use crate::geom::intersect_curves;
use crate::model::{ConstraintKind, Geometry, Sketch};
use cad_core::DVec2;
use cad_geom::Curve2;

/// Offset of one curve: new curve id plus (old end point, new end point) pairs.
struct OffsetCurve {
    id: u64,
    ends: Vec<(u64, u64)>,
}

/// Offset `ids` (lines, circles, arcs) by `distance` to the left of each curve's
/// direction (towards the centre for counter-clockwise arcs/circles). Curves
/// that share end points are re-joined at the intersection of their offsets
/// (or bridged by a line). Returns the new curve ids.
pub fn offset(sk: &mut Sketch, ids: &[u64], distance: f64) -> SketchResult<Vec<u64>> {
    if !distance.is_finite() {
        return Err(SketchError::Degenerate("offset distance must be finite".into()));
    }
    let mut made: Vec<OffsetCurve> = Vec::new();
    for id in ids {
        made.push(offset_one(sk, *id, distance)?);
    }
    let mut out: Vec<u64> = made.iter().map(|m| m.id).collect();
    for i in 0..made.len() {
        for j in (i + 1)..made.len() {
            for (oi, ni) in made[i].ends.clone() {
                let group = sk.coincident_group(oi);
                for (oj, nj) in made[j].ends.clone() {
                    if group.contains(&oj)
                        && ni != nj
                        && let Some(bridge) = join(sk, made[i].id, ni, made[j].id, nj)
                    {
                        out.push(bridge);
                    }
                }
            }
            // `join` may have replaced points of curve j; refresh its end list
            if let Some((a, b)) = sk.geometry(made[j].id).and_then(|g| g.endpoints()) {
                let old: Vec<u64> = made[j].ends.iter().map(|e| e.0).collect();
                if old.len() == 2 {
                    made[j].ends = vec![(old[0], a), (old[1], b)];
                }
            }
        }
    }
    Ok(out)
}

fn offset_one(sk: &mut Sketch, id: u64, d: f64) -> SketchResult<OffsetCurve> {
    let geom = sk.geometry(id).cloned().ok_or(SketchError::UnknownEntity(id))?;
    let pos = |sk: &Sketch, p: u64| sk.point_pos(p).ok_or(SketchError::UnknownEntity(p));
    let construction = sk.entities[&id].construction;
    let res = match geom {
        Geometry::Line { p1, p2 } => {
            let (a, b) = (pos(sk, p1)?, pos(sk, p2)?);
            let u = (b - a).normalize_or_zero();
            let n = DVec2::new(-u.y, u.x) * d;
            let (q1, q2) = (sk.add_point(a + n), sk.add_point(b + n));
            let l = sk.add_line_between(q1, q2);
            sk.add_constraint(ConstraintKind::Parallel { a: id, b: l });
            sk.add_dimension(ConstraintKind::Distance { a: id, b: l }, d.abs());
            OffsetCurve { id: l, ends: vec![(p1, q1), (p2, q2)] }
        }
        Geometry::Circle { center, radius } => {
            let r = radius - d;
            if r <= 0.0 {
                return Err(SketchError::Degenerate("offset radius is not positive".into()));
            }
            let c = sk.add_entity(Geometry::Circle { center, radius: r });
            OffsetCurve { id: c, ends: vec![] }
        }
        Geometry::Arc { center, start, end, ccw } => {
            let c = pos(sk, center)?;
            let (s, e) = (pos(sk, start)? - c, pos(sk, end)? - c);
            let r = s.length();
            let nr = if ccw { r - d } else { r + d };
            if nr <= 0.0 || r <= 0.0 {
                return Err(SketchError::Degenerate("offset radius is not positive".into()));
            }
            let qs = sk.add_point(c + s * (nr / r));
            let qe = sk.add_point(c + e.normalize_or_zero() * nr);
            let a = sk.add_arc_between(center, qs, qe, ccw);
            OffsetCurve { id: a, ends: vec![(start, qs), (end, qe)] }
        }
        g => return Err(SketchError::Unsupported(format!("offset of a {}", g.name()))),
    };
    sk.set_construction(res.id, construction);
    Ok(res)
}

/// Unbounded carrier of a line / arc.
fn carrier(c: Curve2, size: f64) -> Curve2 {
    match c {
        Curve2::Line { a, b } => {
            let d = (b - a).normalize_or_zero() * size;
            Curve2::Line { a: a - d, b: b + d }
        }
        Curve2::Arc { center, radius, .. } => Curve2::Circle { center, radius },
        other => other,
    }
}

/// Join end point `nj` of curve `cj` into end point `ni` of curve `ci` at the
/// intersection of their carriers; returns a bridging line if they do not meet.
fn join(sk: &mut Sketch, ci: u64, ni: u64, cj: u64, nj: u64) -> Option<u64> {
    let (pi, pj) = (sk.point_pos(ni)?, sk.point_pos(nj)?);
    let size = sk.characteristic_size() * 1e3;
    let (a, b) = (carrier(sk.entity_curve(ci)?, size), carrier(sk.entity_curve(cj)?, size));
    let mid = (pi + pj) * 0.5;
    let tol = 1e-7 * sk.characteristic_size();
    let best = intersect_curves(&a, &b, tol)
        .into_iter()
        .map(|h| h.point)
        .min_by(|x, y| (*x - mid).length().total_cmp(&(*y - mid).length()));
    match best {
        Some(p) if (p - mid).length() <= 10.0 * (pi - pj).length().max(tol) => {
            sk.set_point_pos(ni, p);
            if let Some(e) = sk.entities.get_mut(&cj) {
                e.geom.replace_point(nj, ni);
            }
            sk.entities.remove(&nj);
            None
        }
        _ => Some(sk.add_line_between(ni, nj)),
    }
}
