//! Dimension drawing geometry: extension lines, dimension line / arc, arrows
//! and the default text position. All in sketch coordinates; `px` = mm per pixel.

use crate::sketch_mode::dim_kind::{in_sector, line_intersection};
use crate::sketch_mode::measure::{axis_anchor, line_dist};
use cad_core::DVec2;
use cad_sketch::{ConstraintKind, Geometry, Sketch};

const ARROW_PX: f64 = 9.0;
const GAP_PX: f64 = 3.0;
const OVERSHOOT_PX: f64 = 4.0;
const OFFSET_PX: f64 = 28.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DimLayout {
    pub anchor: DVec2,
    pub lines: Vec<[DVec2; 2]>,
}

fn perp(d: DVec2) -> DVec2 {
    DVec2::new(-d.y, d.x)
}

fn arrow(out: &mut Vec<[DVec2; 2]>, tip: DVec2, dir: DVec2, px: f64) {
    let d = dir.normalize_or_zero();
    let n = perp(d);
    let back = tip - d * ARROW_PX * px;
    out.push([tip, back + n * ARROW_PX * 0.35 * px]);
    out.push([tip, back - n * ARROW_PX * 0.35 * px]);
}

/// Extension line from `from` to `to` with a small gap at `from` and overshoot past `to`.
fn extension(out: &mut Vec<[DVec2; 2]>, from: DVec2, to: DVec2, px: f64) {
    let d = to - from;
    let len = d.length();
    if len < GAP_PX * px {
        return;
    }
    let u = d / len;
    out.push([from + u * GAP_PX * px, to + u * OVERSHOOT_PX * px]);
}

/// Linear dimension between `p` and `q` measured along `dir`, text at `label`.
fn linear(p: DVec2, q: DVec2, dir: DVec2, label: DVec2, px: f64) -> Vec<[DVec2; 2]> {
    let d = dir.normalize_or_zero();
    let d = if d == DVec2::ZERO { DVec2::X } else { d };
    let n = perp(d);
    let p2 = p + n * (label - p).dot(n);
    let q2 = q + n * (label - q).dot(n);
    let mut out = vec![];
    extension(&mut out, p, p2, px);
    extension(&mut out, q, q2, px);
    // dimension line, extended to reach the text if it sits outside
    let (sp, sq, sl) = (p2.dot(d), q2.dot(d), label.dot(d));
    let (lo, hi) = if sp <= sq { (p2, q2) } else { (q2, p2) };
    let lo = if sl < sp.min(sq) { lo + d * (sl - sp.min(sq)) } else { lo };
    let hi = if sl > sp.max(sq) { hi + d * (sl - sp.max(sq)) } else { hi };
    out.push([lo, hi]);
    if (q2 - p2).length() > 1e-12 {
        arrow(&mut out, p2, p2 - q2, px);
        arrow(&mut out, q2, q2 - p2, px);
    }
    out
}

fn foot(p: DVec2, a: DVec2, b: DVec2) -> DVec2 {
    let d = (b - a).normalize_or_zero();
    a + d * (p - a).dot(d)
}

/// The two measured points of a distance-type dimension.
fn distance_points(sk: &Sketch, a: u64, b: u64) -> Option<(DVec2, DVec2)> {
    let (ga, gb) = (sk.geometry(a)?, sk.geometry(b)?);
    Some(match (ga, gb) {
        (Geometry::Point { pos: p }, Geometry::Point { pos: q }) => (*p, *q),
        (Geometry::Point { pos }, Geometry::Line { .. }) => {
            let (l0, l1) = sk.line_endpoints(b)?;
            (*pos, foot(*pos, l0, l1))
        }
        (Geometry::Line { .. }, Geometry::Point { .. }) => distance_points(sk, b, a).map(|(p, q)| (q, p))?,
        (Geometry::Line { .. }, Geometry::Line { .. }) => {
            let (a0, a1) = sk.line_endpoints(a)?;
            let (b0, b1) = sk.line_endpoints(b)?;
            let m = (a0 + a1) * 0.5;
            (m, foot(m, b0, b1))
        }
        (Geometry::Point { pos }, _) if gb.is_circular() => {
            let (c, r) = sk.circle_of(b)?;
            (*pos, c + (*pos - c).normalize_or(DVec2::X) * r)
        }
        (Geometry::Line { .. }, _) if gb.is_circular() => {
            let (l0, l1) = sk.line_endpoints(a)?;
            let (c, r) = sk.circle_of(b)?;
            let f = foot(c, l0, l1);
            (f, c + (f - c).normalize_or(DVec2::Y) * r)
        }
        (_, Geometry::Point { .. } | Geometry::Line { .. }) if ga.is_circular() => distance_points(sk, b, a).map(|(p, q)| (q, p))?,
        _ => return None,
    })
}

/// Angle dimension rays (from the intersection) for the chosen quadrant.
fn angle_rays(sk: &Sketch, a: u64, b: u64, supp: bool, label: Option<DVec2>) -> Option<(DVec2, DVec2, DVec2)> {
    let (a0, a1) = sk.line_endpoints(a)?;
    let (b0, b1) = sk.line_endpoints(b)?;
    let o = line_intersection(a0, a1, b0, b1).unwrap_or((a0 + a1 + b0 + b1) * 0.25);
    let (da, db) = ((a1 - a0).normalize_or_zero(), (b1 - b0).normalize_or_zero());
    let pairs = if supp { [(da, -db), (-da, db)] } else { [(da, db), (-da, -db)] };
    // default: the pair pointing towards the segments' midpoints
    let toward = ((a0 + a1) * 0.5 - o) + ((b0 + b1) * 0.5 - o);
    let u = label.map(|l| l - o).unwrap_or(toward);
    let pick = pairs.iter().find(|(r1, r2)| in_sector(*r1, *r2, u)).copied().unwrap_or_else(|| {
        let score = |(r1, r2): &(DVec2, DVec2)| (*r1 + *r2).normalize_or_zero().dot(u.normalize_or_zero());
        if score(&pairs[0]) >= score(&pairs[1]) { pairs[0] } else { pairs[1] }
    });
    Some((o, pick.0, pick.1))
}

fn arc_pts(o: DVec2, r: f64, r1: DVec2, r2: DVec2) -> Vec<DVec2> {
    let a1 = r1.y.atan2(r1.x);
    let mut sweep = r2.y.atan2(r2.x) - a1;
    while sweep > std::f64::consts::PI {
        sweep -= std::f64::consts::TAU;
    }
    while sweep < -std::f64::consts::PI {
        sweep += std::f64::consts::TAU;
    }
    (0..=24).map(|i| o + DVec2::from_angle(a1 + sweep * i as f64 / 24.0) * r).collect()
}

/// Default text position of a dimension.
pub fn default_label(sk: &Sketch, k: &ConstraintKind, px: f64) -> Option<DVec2> {
    use ConstraintKind as K;
    let off = OFFSET_PX * px;
    Some(match k {
        K::Length { line } => match sk.line_endpoints(*line) {
            Some((a, b)) => (a + b) * 0.5 + perp((b - a).normalize_or(DVec2::X)) * off,
            None => {
                let (c, r) = sk.circle_of(*line)?;
                c + DVec2::new(0.0, r + off)
            }
        },
        K::Distance { a, b } => {
            let (p, q) = distance_points(sk, *a, *b)?;
            (p + q) * 0.5 + perp((q - p).normalize_or(DVec2::X)) * off
        }
        K::HorizontalDistance { a, b } => {
            let (p, q) = (axis_anchor(sk, *a)?, axis_anchor(sk, *b)?);
            DVec2::new((p.x + q.x) * 0.5, p.y.max(q.y) + off)
        }
        K::VerticalDistance { a, b } => {
            let (p, q) = (axis_anchor(sk, *a)?, axis_anchor(sk, *b)?);
            DVec2::new(p.x.max(q.x) + off, (p.y + q.y) * 0.5)
        }
        K::Radius { curve } | K::Diameter { curve } => {
            let (c, r) = sk.circle_of(*curve)?;
            c + DVec2::from_angle(std::f64::consts::FRAC_PI_4) * (r + off)
        }
        K::Angle { a, b, supplementary } => {
            let (o, r1, r2) = angle_rays(sk, *a, *b, *supplementary, None)?;
            o + (r1 + r2).normalize_or(r1) * off * 2.0
        }
        _ => return None,
    })
}

/// Full layout of a dimension of kind `k` with text at `label`.
pub fn layout(sk: &Sketch, k: &ConstraintKind, label: DVec2, px: f64) -> Option<DimLayout> {
    use ConstraintKind as K;
    let lines = match k {
        K::Length { line } => match sk.line_endpoints(*line) {
            Some((a, b)) => linear(a, b, b - a, label, px),
            None => {
                let (c, r) = sk.circle_of(*line)?;
                vec![[c + (label - c).normalize_or(DVec2::Y) * r, label]]
            }
        },
        K::Distance { a, b } => {
            let (p, q) = distance_points(sk, *a, *b)?;
            let dir = if (q - p).length() > 1e-12 { q - p } else { DVec2::X };
            linear(p, q, dir, label, px)
        }
        K::HorizontalDistance { a, b } => linear(axis_anchor(sk, *a)?, axis_anchor(sk, *b)?, DVec2::X, label, px),
        K::VerticalDistance { a, b } => linear(axis_anchor(sk, *a)?, axis_anchor(sk, *b)?, DVec2::Y, label, px),
        K::Radius { curve } => {
            let (c, r) = sk.circle_of(*curve)?;
            let u = (label - c).normalize_or(DVec2::X);
            let tip = c + u * r;
            let mut out = vec![[c, if (label - c).length() > r { label } else { tip }]];
            arrow(&mut out, tip, u, px);
            out
        }
        K::Diameter { curve } => {
            let (c, r) = sk.circle_of(*curve)?;
            let u = (label - c).normalize_or(DVec2::X);
            let far = if (label - c).length() > r { label } else { c + u * r };
            let mut out = vec![[c - u * r, far]];
            arrow(&mut out, c + u * r, u, px);
            arrow(&mut out, c - u * r, -u, px);
            out
        }
        K::Angle { a, b, supplementary } => {
            let (o, r1, r2) = angle_rays(sk, *a, *b, *supplementary, Some(label))?;
            let r = (label - o).length().max(px * 10.0);
            let pts = arc_pts(o, r, r1, r2);
            let mut out: Vec<[DVec2; 2]> = pts.windows(2).map(|w| [w[0], w[1]]).collect();
            let (s, e) = (pts[0], pts[pts.len() - 1]);
            arrow(&mut out, s, pts[0] - pts[1], px);
            arrow(&mut out, e, pts[pts.len() - 1] - pts[pts.len() - 2], px);
            for (line, end) in [(*a, s), (*b, e)] {
                if let Some((l0, l1)) = sk.line_endpoints(line) {
                    let near = if (l0 - end).length() < (l1 - end).length() { l0 } else { l1 };
                    if line_dist(end, l0, l1).abs() < 1e-9 * r.max(1.0) && (end - near).dot(near - o) > 0.0 {
                        extension(&mut out, near, end, px);
                    }
                }
            }
            out
        }
        _ => return None,
    };
    Some(DimLayout { anchor: label, lines })
}
