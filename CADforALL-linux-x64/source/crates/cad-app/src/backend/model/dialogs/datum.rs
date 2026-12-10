//! Construction plane (offset / angle / midplane / normal to axis / 3 points)
//! and construction axis (from reference / two planes / two points).

use super::fields::*;
use super::Built;
use crate::icons::Icon;
use crate::scene::pick_result::SelectKind::*;
use crate::ui::widgets::dialog::{FeatureDialog, QuantityKind};
use cad_model::feature::{AxisDef, AxisFeature, PlaneDef, PlaneFeature};
use cad_model::{FeatureKind, Selection};

const PLANE_TYPES: &[&str] = &["Offset", "Angle", "Midplane", "Normal to axis", "Three points"];

pub fn plane_dialog() -> FeatureDialog {
    FeatureDialog::new("plane", "Plane", Icon::Plane)
        .choice("type", "Plane type", PLANE_TYPES)
        .selection("a", "Reference plane or face", &[Plane, Face], Some(1))
        .selection("b", "Second plane or face", &[Plane, Face], Some(1))
        .choice("axis_src", "Axis", AXIS_OPTIONS)
        .selection("axis", "Axis (edge, line, face)", &[Edge, SketchEntity, Face], Some(1))
        .selection("points", "Three vertices", &[Vertex], Some(3))
        .quantity("distance", "Offset", QuantityKind::Length, "10 mm")
        .quantity("angle", "Angle", QuantityKind::Angle, "30 deg")
        .flip("flip", "Flip normal")
}

fn pt_sel(p: &[f64; 3]) -> Selection {
    Selection::Vertex { body: cad_model::BodyId(0), point: *p }
}

pub fn build_plane(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let mut d = plane_dialog();
    let mut refs = FieldRefs::new();
    if let Some(FeatureKind::Plane(f)) = prefill {
        set_flag(&mut d, "flip", f.flip);
        match &f.def {
            PlaneDef::Offset { base, distance } => {
                refs.insert("a".into(), vec![plane_sel(base)]);
                set_expr(&mut d, "distance", distance);
            }
            PlaneDef::Angle { base, axis, angle } => {
                set_choice(&mut d, "type", 1);
                refs.insert("a".into(), vec![plane_sel(base)]);
                let (i, a) = axis_refs(axis);
                set_choice(&mut d, "axis_src", i);
                refs.insert("axis".into(), a);
                set_expr(&mut d, "angle", angle);
            }
            PlaneDef::Midplane { a, b } => {
                set_choice(&mut d, "type", 2);
                refs.insert("a".into(), vec![plane_sel(a)]);
                refs.insert("b".into(), vec![plane_sel(b)]);
            }
            PlaneDef::NormalToAxis { axis, offset } => {
                set_choice(&mut d, "type", 3);
                let (i, a) = axis_refs(axis);
                set_choice(&mut d, "axis_src", i);
                refs.insert("axis".into(), a);
                set_expr(&mut d, "distance", offset);
            }
            PlaneDef::ThreePoints { points } => {
                set_choice(&mut d, "type", 4);
                refs.insert("points".into(), points.iter().map(pt_sel).collect());
            }
        }
    } else {
        let planes = pre_filter(pre, |s| matches!(s, Selection::Plane(_) | Selection::Face(_)));
        refs.insert("a".into(), planes.iter().take(1).copied().collect());
        refs.insert("b".into(), planes.iter().skip(1).take(1).copied().collect());
        if planes.len() >= 2 {
            set_choice(&mut d, "type", 2);
        }
    }
    Built { dialog: d, refs }
}

pub fn refresh_plane(d: &mut FeatureDialog) {
    let t = choice(d, "type");
    set_visible(d, "a", t <= 2);
    set_visible(d, "b", t == 2);
    set_visible(d, "axis_src", t == 1 || t == 3);
    set_visible(d, "axis", (t == 1 || t == 3) && choice(d, "axis_src") == 0);
    set_visible(d, "points", t == 4);
    set_visible(d, "distance", t == 0 || t == 3);
    set_visible(d, "angle", t == 1);
}

pub fn plane_to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let pa = || plane(refs(r, "a")).ok_or("select a reference plane or planar face");
    let def = match choice(d, "type") {
        0 => PlaneDef::Offset { base: pa()?, distance: expr(d, "distance")? },
        1 => PlaneDef::Angle { base: pa()?, axis: axis(d, "axis_src", r, "axis")?, angle: expr(d, "angle")? },
        2 => PlaneDef::Midplane { a: pa()?, b: plane(refs(r, "b")).ok_or("select the second plane")? },
        3 => PlaneDef::NormalToAxis { axis: axis(d, "axis_src", r, "axis")?, offset: expr(d, "distance")? },
        _ => {
            let p = points(refs(r, "points"));
            if p.len() != 3 {
                return Err("select three vertices".into());
            }
            PlaneDef::ThreePoints { points: [p[0], p[1], p[2]] }
        }
    };
    Ok(FeatureKind::Plane(PlaneFeature { def, flip: flag(d, "flip") }))
}

const AXIS_TYPES: &[&str] = &["Edge / face / line", "Two planes", "Two points"];

pub fn axis_dialog() -> FeatureDialog {
    FeatureDialog::new("axis", "Axis", Icon::Edge)
        .choice("type", "Axis type", AXIS_TYPES)
        .selection("ref", "Edge, cylindrical face or sketch line", &[Edge, Face, SketchEntity], Some(1))
        .selection("a", "First plane", &[Plane, Face], Some(1))
        .selection("b", "Second plane", &[Plane, Face], Some(1))
        .selection("points", "Two vertices", &[Vertex], Some(2))
        .flip("flip", "Flip direction")
}

pub fn build_axis(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let mut d = axis_dialog();
    let mut refs = FieldRefs::new();
    if let Some(FeatureKind::Axis(f)) = prefill {
        set_flag(&mut d, "flip", f.flip);
        match &f.def {
            AxisDef::From(a) => {
                refs.insert("ref".into(), axis_refs(a).1);
            }
            AxisDef::TwoPlanes { a, b } => {
                set_choice(&mut d, "type", 1);
                refs.insert("a".into(), vec![plane_sel(a)]);
                refs.insert("b".into(), vec![plane_sel(b)]);
            }
            AxisDef::TwoPoints { a, b } => {
                set_choice(&mut d, "type", 2);
                refs.insert("points".into(), vec![pt_sel(a), pt_sel(b)]);
            }
        }
    } else {
        refs.insert("ref".into(), pre_filter(pre, |s| matches!(s, Selection::Edge(_) | Selection::SketchEntity(_))).into_iter().take(1).collect());
    }
    Built { dialog: d, refs }
}

pub fn refresh_axis(d: &mut FeatureDialog) {
    let t = choice(d, "type");
    set_visible(d, "ref", t == 0);
    set_visible(d, "a", t == 1);
    set_visible(d, "b", t == 1);
    set_visible(d, "points", t == 2);
}

pub fn axis_to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let def = match choice(d, "type") {
        0 => AxisDef::From(axis(d, "type", r, "ref")?),
        1 => AxisDef::TwoPlanes {
            a: plane(refs(r, "a")).ok_or("select the first plane")?,
            b: plane(refs(r, "b")).ok_or("select the second plane")?,
        },
        _ => {
            let p = points(refs(r, "points"));
            if p.len() != 2 {
                return Err("select two vertices".into());
            }
            AxisDef::TwoPoints { a: p[0], b: p[1] }
        }
    };
    Ok(FeatureKind::Axis(AxisFeature { def, flip: flag(d, "flip") }))
}
