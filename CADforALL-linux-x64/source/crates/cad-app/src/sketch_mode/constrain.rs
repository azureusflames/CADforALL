//! Geometric constraint buttons acting on the current selection.

use super::selection::Selection;
use crate::input::Action;
use cad_sketch::{ConstraintKind as K, Geometry, Sketch};

/// A constraint to create (some need the sketch to build their data).
#[derive(Clone, Debug, PartialEq)]
pub enum NewConstraint {
    Kind(K),
    /// Tangency (internal/external chosen from the geometry).
    Tangent(u64, u64),
    /// Fix at the current position.
    Fix(u64),
}

fn is_line(sk: &Sketch, id: u64) -> bool {
    sk.geometry(id).is_some_and(|g| g.is_line())
}
fn is_circular(sk: &Sketch, id: u64) -> bool {
    sk.geometry(id).is_some_and(|g| g.is_circular())
}
fn center(sk: &Sketch, id: u64) -> Option<u64> {
    match sk.geometry(id)? {
        Geometry::Circle { center, .. } | Geometry::Arc { center, .. } | Geometry::Ellipse { center, .. } => Some(*center),
        _ => None,
    }
}

/// Each element of `rest` paired with `first`.
fn with_first(ids: &[u64], f: impl Fn(u64, u64) -> K) -> Vec<NewConstraint> {
    ids.iter().skip(1).map(|b| NewConstraint::Kind(f(ids[0], *b))).collect()
}

fn need<T>(ok: bool, v: T, msg: &str) -> Result<T, String> {
    if ok { Ok(v) } else { Err(msg.to_string()) }
}

/// Constraints the button `a` creates for the selection.
pub fn constraints_for(sk: &Sketch, sel: &Selection, a: Action) -> Result<Vec<NewConstraint>, String> {
    let pts = sel.points(sk);
    let curves = sel.curves(sk);
    let lines: Vec<u64> = curves.iter().copied().filter(|c| is_line(sk, *c)).collect();
    let circ: Vec<u64> = curves.iter().copied().filter(|c| is_circular(sk, *c)).collect();
    match a {
        Action::ConstrainCoincident | Action::ConstrainPointOnCurve => {
            if pts.len() >= 2 && curves.is_empty() && a == Action::ConstrainCoincident {
                return Ok(with_first(&pts, |a, b| K::Coincident { a, b }));
            }
            need(!pts.is_empty() && curves.len() == 1, (), "Select points and one curve (or two points)")?;
            Ok(pts.iter().map(|p| NewConstraint::Kind(K::PointOnCurve { point: *p, curve: curves[0] })).collect())
        }
        Action::ConstrainHorizontal | Action::ConstrainVertical => {
            let h = a == Action::ConstrainHorizontal;
            let mut out: Vec<NewConstraint> =
                lines.iter().map(|l| NewConstraint::Kind(if h { K::Horizontal { line: *l } } else { K::Vertical { line: *l } })).collect();
            if pts.len() >= 2 {
                out.extend(with_first(&pts, |a, b| if h { K::HorizontalPoints { a, b } } else { K::VerticalPoints { a, b } }));
            }
            need(!out.is_empty(), out, "Select lines or two points")
        }
        Action::ConstrainParallel | Action::ConstrainCollinear => {
            need(lines.len() >= 2, (), "Select two or more lines")?;
            let parallel = a == Action::ConstrainParallel;
            Ok(with_first(&lines, |a, b| if parallel { K::Parallel { a, b } } else { K::Collinear { a, b } }))
        }
        Action::ConstrainPerpendicular => {
            need(lines.len() == 2, (), "Select two lines")?;
            Ok(vec![NewConstraint::Kind(K::Perpendicular { a: lines[0], b: lines[1] })])
        }
        Action::ConstrainTangent => {
            need(curves.len() == 2, (), "Select two curves")?;
            Ok(vec![NewConstraint::Tangent(curves[0], curves[1])])
        }
        Action::ConstrainEqual => {
            if lines.len() >= 2 && circ.is_empty() {
                return Ok(with_first(&lines, |a, b| K::Equal { a, b }));
            }
            need(circ.len() >= 2 && lines.is_empty(), (), "Select two or more lines, or two or more circles/arcs")?;
            Ok(with_first(&circ, |a, b| K::Equal { a, b }))
        }
        Action::ConstrainConcentric => {
            let mut centers: Vec<u64> = curves.iter().filter_map(|c| center(sk, *c)).collect();
            if centers.len() >= 2 && pts.is_empty() {
                return Ok(with_first(&curves.iter().copied().filter(|c| center(sk, *c).is_some()).collect::<Vec<_>>(), |a, b| K::Concentric { a, b }));
            }
            need(centers.len() == 1 && pts.len() == 1, (), "Select two circles/arcs (or a circle and a point)")?;
            Ok(vec![NewConstraint::Kind(K::Coincident { a: pts[0], b: centers.remove(0) })])
        }
        Action::ConstrainMidpoint => {
            need(pts.len() == 1 && lines.len() == 1, (), "Select a point and a line")?;
            Ok(vec![NewConstraint::Kind(K::Midpoint { point: pts[0], line: lines[0] })])
        }
        Action::ConstrainSymmetric => {
            // two points (or circle centres) and the axis line (the last selected line)
            let axis = *lines.last().ok_or("Select two points and a symmetry line")?;
            let mut p: Vec<u64> = pts.clone();
            p.extend(circ.iter().filter_map(|c| center(sk, *c)));
            p.extend(lines.iter().filter(|l| **l != axis).flat_map(|l| sk.geometry(*l).and_then(|g| g.endpoints()).map(|(a, b)| [a, b]).unwrap_or_default()));
            need(p.len() == 2 || p.len() == 4, (), "Select two points (or two lines/circles) and a symmetry line")?;
            let mut out = vec![NewConstraint::Kind(K::Symmetric { a: p[0], b: p[1], axis })];
            if p.len() == 4 {
                out = vec![NewConstraint::Kind(K::Symmetric { a: p[0], b: p[2], axis }), NewConstraint::Kind(K::Symmetric { a: p[1], b: p[3], axis })];
            }
            if circ.len() == 2 {
                out.push(NewConstraint::Kind(K::Equal { a: circ[0], b: circ[1] }));
            }
            Ok(out)
        }
        Action::ConstrainFix => {
            need(!sel.entities.is_empty(), (), "Select entities to fix")?;
            Ok(sel.entities.iter().map(|e| NewConstraint::Fix(*e)).collect())
        }
        Action::ConstrainNormal => {
            need(lines.len() == 1 && curves.len() == 2, (), "Select a line and a curve")?;
            let other = curves.iter().copied().find(|c| *c != lines[0]).unwrap_or(lines[0]);
            Ok(vec![NewConstraint::Kind(K::Normal { line: lines[0], curve: other })])
        }
        _ => Err("Not a constraint".into()),
    }
}

/// Create the constraints; returns their ids.
pub fn add_all(sk: &mut Sketch, cs: Vec<NewConstraint>) -> Vec<u64> {
    cs.into_iter()
        .map(|c| match c {
            NewConstraint::Kind(k) => sk.add_constraint(k),
            NewConstraint::Tangent(a, b) => sk.add_tangent(a, b),
            NewConstraint::Fix(e) => sk.fix(e),
        })
        .collect()
}

/// Is `a` a constraint button?
pub fn is_constraint_action(a: Action) -> bool {
    a.category() == "Constraints"
}
