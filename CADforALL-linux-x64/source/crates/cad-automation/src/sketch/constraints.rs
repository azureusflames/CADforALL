//! Turning constraint specs into sketch constraints / driving dimensions.

use super::refs::Scope;
use super::spec::ConstraintSpec;
use crate::engine::ctx_expr_err;
use crate::protocol::args::{EntRef, Qty};
use crate::protocol::{CmdError, CmdResult};
use cad_model::regen::Evaluator;
use cad_model::Expr;
use cad_sketch::{ConstraintKind as K, Geometry, Sketch};

fn is_point(sk: &Sketch, id: u64) -> bool {
    sk.geometry(id).is_some_and(|g| g.is_point())
}

fn is_line(sk: &Sketch, id: u64) -> bool {
    sk.geometry(id).is_some_and(|g| g.is_line())
}

/// Lines and texts (a text acts as its baseline direction, ADR-031).
fn is_dir(sk: &Sketch, id: u64) -> bool {
    sk.geometry(id).is_some_and(|g| g.is_line() || g.is_text())
}

fn need(refs: &[u64], n: usize, what: &str) -> CmdResult<()> {
    if refs.len() != n {
        return Err(CmdError::bad(format!("\"{what}\" needs {n} entity reference(s), got {}", refs.len())));
    }
    Ok(())
}

struct Parsed {
    name: &'static str,
    refs: Vec<EntRef>,
    value: Option<Qty>,
}

fn which(c: &ConstraintSpec) -> CmdResult<Parsed> {
    let mut found: Vec<(&'static str, Vec<EntRef>)> = Vec::new();
    let one = |r: &EntRef| vec![r.clone()];
    macro_rules! list {
        ($($f:ident),*) => { $( if let Some(v) = &c.$f { found.push((stringify!($f), v.clone())); } )* };
    }
    macro_rules! many {
        ($($f:ident),*) => { $( if let Some(v) = &c.$f { found.push((stringify!($f), v.to_vec())); } )* };
    }
    macro_rules! single {
        ($($f:ident),*) => { $( if let Some(v) = &c.$f { found.push((stringify!($f), one(v))); } )* };
    }
    list!(coincident, parallel, perpendicular, tangent, equal, concentric, collinear, midpoint, point_on, symmetric, distance, angle);
    many!(horizontal, vertical, hdistance, vdistance);
    single!(fix, length, radius, diameter);
    if found.len() != 1 {
        return Err(CmdError::bad("each constraint needs exactly one kind, e.g. {\"horizontal\": 0} or {\"length\": \"0.side0\", \"value\": \"40 mm\"}"));
    }
    let (name, refs) = found.remove(0);
    Ok(Parsed { name, refs, value: c.value.clone() })
}

const DIMS: [&str; 7] = ["distance", "hdistance", "vdistance", "length", "radius", "diameter", "angle"];

/// Add every constraint; returns the created constraint ids.
pub fn apply(sk: &mut Sketch, specs: &[ConstraintSpec], scope: &Scope, eval: &Evaluator) -> CmdResult<Vec<u64>> {
    let mut out = Vec::new();
    for (i, spec) in specs.iter().enumerate() {
        let ids = apply_one(sk, spec, scope, eval).map_err(|e| CmdError { message: format!("constraint {i}: {}", e.message), ..e })?;
        out.extend(ids);
    }
    Ok(out)
}

fn apply_one(sk: &mut Sketch, spec: &ConstraintSpec, scope: &Scope, eval: &Evaluator) -> CmdResult<Vec<u64>> {
    let p = which(spec)?;
    let is_dim = DIMS.contains(&p.name);
    if is_dim != p.value.is_some() {
        return Err(if is_dim {
            CmdError::bad(format!("dimension \"{}\" needs a \"value\" such as \"20 mm\" or \"#width\"", p.name))
        } else {
            CmdError::bad(format!("\"{}\" is not a dimension and takes no \"value\"", p.name))
        });
    }
    let r: Vec<u64> = p.refs.iter().map(|x| scope.resolve(sk, x)).collect::<CmdResult<_>>()?;
    let geo = |kind: K, sk: &mut Sketch| vec![sk.add_constraint(kind)];
    Ok(match p.name {
        "coincident" => {
            need(&r, 2, "coincident")?;
            geo(K::Coincident { a: r[0], b: r[1] }, sk)
        }
        "horizontal" | "vertical" => {
            let h = p.name == "horizontal";
            match r.len() {
                1 if is_dir(sk, r[0]) => geo(if h { K::Horizontal { line: r[0] } } else { K::Vertical { line: r[0] } }, sk),
                2 if is_point(sk, r[0]) && is_point(sk, r[1]) => {
                    geo(if h { K::HorizontalPoints { a: r[0], b: r[1] } } else { K::VerticalPoints { a: r[0], b: r[1] } }, sk)
                }
                _ => r
                    .iter()
                    .map(|l| {
                        if !is_dir(sk, *l) {
                            return Err(CmdError::invalid(format!("\"{}\" takes lines (or two points); entity {l} is not a line", p.name)));
                        }
                        Ok(sk.add_constraint(if h { K::Horizontal { line: *l } } else { K::Vertical { line: *l } }))
                    })
                    .collect::<CmdResult<_>>()?,
            }
        }
        "parallel" => pair(sk, &r, "parallel", |a, b| K::Parallel { a, b })?,
        "perpendicular" => pair(sk, &r, "perpendicular", |a, b| K::Perpendicular { a, b })?,
        "concentric" => pair(sk, &r, "concentric", |a, b| K::Concentric { a, b })?,
        "collinear" => pair(sk, &r, "collinear", |a, b| K::Collinear { a, b })?,
        "tangent" => {
            need(&r, 2, "tangent")?;
            vec![sk.add_tangent(r[0], r[1])]
        }
        "equal" => {
            if r.len() < 2 {
                return Err(CmdError::bad("\"equal\" needs at least 2 entities"));
            }
            r[1..].iter().map(|b| sk.add_constraint(K::Equal { a: r[0], b: *b })).collect()
        }
        "midpoint" => {
            need(&r, 2, "midpoint [point, line]")?;
            geo(K::Midpoint { point: r[0], line: r[1] }, sk)
        }
        "point_on" => {
            need(&r, 2, "point_on [point, curve]")?;
            geo(K::PointOnCurve { point: r[0], curve: r[1] }, sk)
        }
        "symmetric" => {
            need(&r, 3, "symmetric [a, b, axis_line]")?;
            geo(K::Symmetric { a: r[0], b: r[1], axis: r[2] }, sk)
        }
        "fix" => vec![sk.fix(r[0])],
        _ => dimension(sk, p.name, &r, p.value.as_ref().expect("checked"), eval)?,
    })
}

fn pair(sk: &mut Sketch, r: &[u64], what: &str, f: impl Fn(u64, u64) -> K) -> CmdResult<Vec<u64>> {
    need(r, 2, what)?;
    Ok(vec![sk.add_constraint(f(r[0], r[1]))])
}

fn dimension(sk: &mut Sketch, name: &str, r: &[u64], value: &Qty, eval: &Evaluator) -> CmdResult<Vec<u64>> {
    let line_ends = |sk: &Sketch, id: u64| sk.geometry(id).and_then(|g| g.endpoints()).filter(|_| is_line(sk, id));
    let kind = match name {
        "distance" => {
            need(r, 2, "distance")?;
            K::Distance { a: r[0], b: r[1] }
        }
        "hdistance" | "vdistance" => {
            let (a, b) = match r.len() {
                1 => line_ends(sk, r[0]).ok_or_else(|| CmdError::invalid(format!("\"{name}\" with one reference needs a line")))?,
                2 => (r[0], r[1]),
                n => return Err(CmdError::bad(format!("\"{name}\" needs 1 line or 2 points, got {n}"))),
            };
            if name == "hdistance" { K::HorizontalDistance { a, b } } else { K::VerticalDistance { a, b } }
        }
        "length" => {
            if !sk.geometry(r[0]).is_some_and(|g| matches!(g, Geometry::Line { .. } | Geometry::Arc { .. })) {
                return Err(CmdError::invalid(format!("\"length\" needs a line or arc; entity {} is not one", r[0])).with_hint("for rectangles use parts like \"0.bottom\""));
            }
            K::Length { line: r[0] }
        }
        "radius" | "diameter" => {
            if !sk.geometry(r[0]).is_some_and(|g| g.is_circular()) {
                return Err(CmdError::invalid(format!("\"{name}\" needs a circle or arc; entity {} is not one", r[0])));
            }
            if name == "radius" { K::Radius { curve: r[0] } } else { K::Diameter { curve: r[0] } }
        }
        _ => {
            need(r, 2, "angle")?;
            if !(is_dir(sk, r[0]) && is_dir(sk, r[1])) {
                return Err(CmdError::invalid("\"angle\" needs two lines (or a line and a text)"));
            }
            K::Angle { a: r[0], b: r[1], supplementary: false }
        }
    };
    let expr = value.expr();
    let v = if kind.is_angular() { eval.angle(&Expr::new(&expr)) } else { eval.length(&Expr::new(&expr)) }.map_err(ctx_expr_err)?;
    if !kind.is_angular() && v < 0.0 {
        return Err(CmdError::invalid(format!("dimension value {expr} is negative")));
    }
    Ok(vec![sk.add_dimension_expr(kind, &expr, v)])
}
