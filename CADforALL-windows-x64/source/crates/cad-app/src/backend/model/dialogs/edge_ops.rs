//! Fillet, chamfer (equal / two distances / distance + angle) and shell.

use super::fields::*;
use super::Built;
use crate::icons::Icon;
use crate::scene::pick_result::SelectKind::*;
use crate::ui::widgets::dialog::{FeatureDialog, QuantityKind};
use cad_model::feature::{ChamferFeature, ChamferKind, FilletFeature, RadiusPoint, ShellFeature};
use cad_model::{FeatureKind, Selection};

fn pre_edges(pre: &[Selection]) -> Vec<Selection> {
    pre_filter(pre, |s| matches!(s, Selection::Edge(_) | Selection::Face(_)))
}

pub fn fillet_dialog() -> FeatureDialog {
    FeatureDialog::new("fillet", "Fillet", Icon::Fillet)
        .selection("edges", "Edges or faces", &[Edge, Face], None)
        .tip("A face selects all of its edges")
        .quantity("radius", "Radius", QuantityKind::Length, "2 mm")
        .toggle("tangent", "Tangent propagation", true)
        .toggle("variable", "Variable radius", false)
        .text("points", "Radius points (position 0..1: radius; ...)", "0: 1 mm; 1: 3 mm")
        .tip("Position 0 = start of the edge chain, 1 = end; the radius varies between the points")
        .toggle("smooth", "Smooth transition", false)
        .choice("corner", "Corners", CORNER_TYPES)
}

const CORNER_TYPES: &[&str] = &["Rolling ball (sphere)", "Setback 1.5x", "Setback 2x"];
const SETBACKS: [f64; 3] = [1.0, 1.5, 2.0];

pub fn refresh_fillet(d: &mut FeatureDialog) {
    let v = flag(d, "variable");
    set_visible(d, "points", v);
    set_visible(d, "smooth", v);
}

fn text_value(d: &FeatureDialog, key: &str) -> String {
    match d.field(key).map(|f| &f.kind) {
        Some(crate::ui::widgets::dialog::FieldKind::Text(s)) => s.clone(),
        _ => String::new(),
    }
}

fn set_text(d: &mut FeatureDialog, key: &str, v: &str) {
    if let Some(crate::ui::widgets::dialog::FieldKind::Text(s)) = d.field_mut(key).map(|f| &mut f.kind) {
        *s = v.to_string();
    }
}

/// Parse "0: 1 mm; 0.5: 2 mm; 1: 3 mm".
pub fn parse_radius_points(text: &str) -> Result<Vec<RadiusPoint>, String> {
    let mut out = Vec::new();
    for part in text.split(';').map(str::trim).filter(|p| !p.is_empty()) {
        let (u, r) = part.split_once(':').ok_or_else(|| format!("radius point '{part}' needs 'position: radius'"))?;
        let u: f64 = u.trim().parse().map_err(|_| format!("bad position '{}'", u.trim()))?;
        if !(0.0..=1.0).contains(&u) {
            return Err(format!("position {u} must be between 0 and 1"));
        }
        out.push(RadiusPoint { u, radius: cad_model::Expr::new(r.trim()) });
    }
    if out.is_empty() {
        return Err("enter at least one radius point".into());
    }
    Ok(out)
}

pub fn build_fillet(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let mut d = fillet_dialog();
    let mut refs = FieldRefs::new();
    if let Some(FeatureKind::Fillet(f)) = prefill {
        refs.insert("edges".into(), f.edges.iter().map(|e| Selection::Edge(*e)).collect());
        set_expr(&mut d, "radius", &f.radius);
        set_flag(&mut d, "tangent", f.tangent_propagation);
        if !f.radius_points.is_empty() {
            set_flag(&mut d, "variable", true);
            let t: Vec<String> = f.radius_points.iter().map(|p| format!("{}: {}", p.u, p.radius.0)).collect();
            set_text(&mut d, "points", &t.join("; "));
        }
        set_flag(&mut d, "smooth", f.smooth);
        set_choice(&mut d, "corner", SETBACKS.iter().position(|x| (*x - f.setback).abs() < 1e-9).unwrap_or(0));
    } else {
        refs.insert("edges".into(), pre_edges(pre));
    }
    refresh_fillet(&mut d);
    Built { dialog: d, refs }
}

pub fn fillet_to_kind(d: &FeatureDialog, r: &FieldRefs, ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let edges = require(edges(refs(r, "edges"), ctx), "edges to fillet")?;
    let radius_points = if flag(d, "variable") { parse_radius_points(&text_value(d, "points"))? } else { Vec::new() };
    Ok(FeatureKind::Fillet(FilletFeature {
        edges,
        radius: expr(d, "radius")?,
        tangent_propagation: flag(d, "tangent"),
        radius_points,
        smooth: flag(d, "smooth"),
        setback: SETBACKS[choice(d, "corner").min(2)],
    }))
}

const CHAMFER_TYPES: &[&str] = &["Equal distance", "Two distances", "Distance and angle"];

pub fn chamfer_dialog() -> FeatureDialog {
    FeatureDialog::new("chamfer", "Chamfer", Icon::Chamfer)
        .selection("edges", "Edges or faces", &[Edge, Face], None)
        .choice("type", "Chamfer type", CHAMFER_TYPES)
        .quantity("d1", "Distance", QuantityKind::Length, "1 mm")
        .quantity("d2", "Second distance", QuantityKind::Length, "2 mm")
        .quantity("angle", "Angle", QuantityKind::Angle, "45 deg")
        .toggle("tangent", "Tangent propagation", true)
}

pub fn build_chamfer(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let mut d = chamfer_dialog();
    let mut refs = FieldRefs::new();
    if let Some(FeatureKind::Chamfer(f)) = prefill {
        refs.insert("edges".into(), f.edges.iter().map(|e| Selection::Edge(*e)).collect());
        match &f.kind {
            ChamferKind::Equal(a) => {
                set_choice(&mut d, "type", 0);
                set_expr(&mut d, "d1", a);
            }
            ChamferKind::TwoDistances(a, b) => {
                set_choice(&mut d, "type", 1);
                set_expr(&mut d, "d1", a);
                set_expr(&mut d, "d2", b);
            }
            ChamferKind::DistanceAngle(a, b) => {
                set_choice(&mut d, "type", 2);
                set_expr(&mut d, "d1", a);
                set_expr(&mut d, "angle", b);
            }
        }
        set_flag(&mut d, "tangent", f.tangent_propagation);
    } else {
        refs.insert("edges".into(), pre_edges(pre));
    }
    Built { dialog: d, refs }
}

pub fn refresh_chamfer(d: &mut FeatureDialog) {
    let t = choice(d, "type");
    set_visible(d, "d2", t == 1);
    set_visible(d, "angle", t == 2);
}

pub fn chamfer_to_kind(d: &FeatureDialog, r: &FieldRefs, ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let edges = require(edges(refs(r, "edges"), ctx), "edges to chamfer")?;
    let kind = match choice(d, "type") {
        0 => ChamferKind::Equal(expr(d, "d1")?),
        1 => ChamferKind::TwoDistances(expr(d, "d1")?, expr(d, "d2")?),
        _ => ChamferKind::DistanceAngle(expr(d, "d1")?, expr(d, "angle")?),
    };
    Ok(FeatureKind::Chamfer(ChamferFeature { edges, kind, tangent_propagation: flag(d, "tangent") }))
}

pub fn shell_dialog() -> FeatureDialog {
    FeatureDialog::new("shell", "Shell", Icon::Shell)
        .selection("faces", "Faces to remove", &[Face], None)
        .optional()
        .selection("body", "Part (for a closed hollow shell)", &[Body], Some(1))
        .optional()
        .quantity("thickness", "Thickness", QuantityKind::Length, "1 mm")
        .toggle("outward", "Shell outward", false)
}

pub fn build_shell(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let mut d = shell_dialog();
    let mut refs = FieldRefs::new();
    if let Some(FeatureKind::Shell(f)) = prefill {
        refs.insert("faces".into(), f.faces.iter().map(|x| Selection::Face(*x)).collect());
        refs.insert("body".into(), f.body.map(|b| vec![Selection::Body(b)]).unwrap_or_default());
        set_expr(&mut d, "thickness", &f.thickness);
        set_flag(&mut d, "outward", f.outward);
    } else {
        refs.insert("faces".into(), pre_filter(pre, |s| matches!(s, Selection::Face(_))));
        refs.insert("body".into(), pre_filter(pre, |s| matches!(s, Selection::Body(_))).into_iter().take(1).collect());
    }
    Built { dialog: d, refs }
}

pub fn shell_to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let faces = faces(refs(r, "faces"));
    let body = bodies(refs(r, "body")).first().copied();
    if faces.is_empty() && body.is_none() {
        return Err("select faces to remove or a part to hollow".into());
    }
    Ok(FeatureKind::Shell(ShellFeature { faces, body, thickness: expr(d, "thickness")?, outward: flag(d, "outward") }))
}
