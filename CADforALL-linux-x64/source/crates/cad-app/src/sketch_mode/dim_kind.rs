//! Which dimension the dimension tool creates for the picked entities and the
//! text position (Onshape-like: the placement decides horizontal / vertical /
//! aligned distance and the angle quadrant).

use cad_core::{cross2, DVec2};
use cad_sketch::{ConstraintKind, Geometry, Sketch};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Point,
    Line,
    Circle,
    Arc,
    Other,
}

fn class(sk: &Sketch, id: u64) -> Class {
    match sk.geometry(id) {
        Some(Geometry::Point { .. }) => Class::Point,
        Some(Geometry::Line { .. }) => Class::Line,
        Some(Geometry::Circle { .. }) => Class::Circle,
        Some(Geometry::Arc { .. }) => Class::Arc,
        _ => Class::Other,
    }
}

fn circular(c: Class) -> bool {
    matches!(c, Class::Circle | Class::Arc)
}

fn center_point(sk: &Sketch, id: u64) -> Option<u64> {
    match sk.geometry(id)? {
        Geometry::Circle { center, .. } | Geometry::Arc { center, .. } => Some(*center),
        _ => None,
    }
}

/// Is the direction `u` inside the sector from ray `r1` to ray `r2` (< pi)?
pub fn in_sector(r1: DVec2, r2: DVec2, u: DVec2) -> bool {
    let s = cross2(r1, r2).signum();
    cross2(r1, u) * s >= 0.0 && cross2(u, r2) * s >= 0.0
}

/// Intersection of the infinite lines through two segments.
pub fn line_intersection(a0: DVec2, a1: DVec2, b0: DVec2, b1: DVec2) -> Option<DVec2> {
    let (da, db) = (a1 - a0, b1 - b0);
    let den = cross2(da, db);
    if den.abs() < 1e-12 * da.length() * db.length() {
        return None;
    }
    Some(a0 + da * (cross2(b0 - a0, db) / den))
}

fn parallel(sk: &Sketch, a: u64, b: u64) -> bool {
    let (Some((a0, a1)), Some((b0, b1))) = (sk.line_endpoints(a), sk.line_endpoints(b)) else { return false };
    cross2((a1 - a0).normalize_or_zero(), (b1 - b0).normalize_or_zero()).abs() < 1e-6
}

/// Angle quadrant for two non-parallel lines: supplementary when the cursor is
/// in the sector between one line's direction and the other's opposite.
fn supplementary(sk: &Sketch, a: u64, b: u64, cursor: DVec2) -> bool {
    let (Some((a0, a1)), Some((b0, b1))) = (sk.line_endpoints(a), sk.line_endpoints(b)) else { return false };
    let Some(o) = line_intersection(a0, a1, b0, b1) else { return false };
    let (da, db, u) = ((a1 - a0).normalize_or_zero(), (b1 - b0).normalize_or_zero(), cursor - o);
    !(in_sector(da, db, u) || in_sector(-da, -db, u))
}

fn point_point(sk: &Sketch, a: u64, b: u64, cursor: DVec2) -> ConstraintKind {
    let (Some(p), Some(q)) = (sk.point_pos(a), sk.point_pos(b)) else { return ConstraintKind::Distance { a, b } };
    let (lo, hi) = (p.min(q), p.max(q));
    let in_x = cursor.x >= lo.x && cursor.x <= hi.x;
    let in_y = cursor.y >= lo.y && cursor.y <= hi.y;
    match (in_x, in_y) {
        (true, false) => ConstraintKind::HorizontalDistance { a, b },
        (false, true) => ConstraintKind::VerticalDistance { a, b },
        _ => ConstraintKind::Distance { a, b },
    }
}

/// Dimension for entity `a` (and optional `b`) placed at `cursor`.
pub fn candidate(sk: &Sketch, a: u64, b: Option<u64>, cursor: DVec2) -> Option<ConstraintKind> {
    use ConstraintKind as K;
    let ca = class(sk, a);
    let Some(b) = b else {
        return match ca {
            Class::Line => Some(K::Length { line: a }),
            Class::Circle => Some(K::Diameter { curve: a }),
            Class::Arc => Some(K::Radius { curve: a }),
            _ => None,
        };
    };
    let cb = class(sk, b);
    Some(match (ca, cb) {
        (Class::Point, Class::Point) => point_point(sk, a, b, cursor),
        (Class::Point, Class::Line) => K::Distance { a, b },
        (Class::Line, Class::Point) => K::Distance { a: b, b: a },
        (Class::Line, Class::Line) if parallel(sk, a, b) => K::Distance { a, b },
        (Class::Line, Class::Line) => K::Angle { a, b, supplementary: supplementary(sk, a, b, cursor) },
        (Class::Point, c) if circular(c) => K::Distance { a, b },
        (c, Class::Point) if circular(c) => K::Distance { a: b, b: a },
        (Class::Line, c) if circular(c) => K::Distance { a, b },
        (c, Class::Line) if circular(c) => K::Distance { a: b, b: a },
        (c1, c2) if circular(c1) && circular(c2) => point_point(sk, center_point(sk, a)?, center_point(sk, b)?, cursor),
        _ => return None,
    })
}

/// Can `b` be the second reference after `a`?
pub fn valid_pair(sk: &Sketch, a: u64, b: u64) -> bool {
    a != b && candidate(sk, a, Some(b), DVec2::ZERO).is_some()
}
