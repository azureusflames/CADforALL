//! Helpers shared by the feature dialogs: reading field values, converting
//! selected model references into feature parameters, and prefilling.

use crate::scene::pick_result::SelectKind;
use crate::settings::units::UnitSettings;
use crate::ui::widgets::dialog::{parse_quantity_with, FeatureDialog, FieldKind, QuantityKind};
use cad_model::feature::{BodyOp, OpKind};
use cad_model::regen::RegenState;
use cad_model::{AxisRef, BodyId, EdgeRef, Expr, FaceRef, FeatureId, PartStudio, PlaneRef, RegionRef, Selection};
use std::collections::HashMap;

/// Model references per selection field key.
pub type FieldRefs = HashMap<String, Vec<Selection>>;

/// What conversions may look at: the state the dialog's references resolve against.
pub struct ConvCtx<'a> {
    pub state: &'a RegenState,
    pub studio: &'a PartStudio,
    /// Feature being edited (excluded from "last sketch" defaults).
    pub editing: Option<FeatureId>,
}

pub const OP_OPTIONS: &[&str] = &["New", "Add", "Remove", "Intersect"];
pub const AXIS_OPTIONS: &[&str] = &["Selected", "X axis", "Y axis", "Z axis"];

// ---- reading -----------------------------------------------------------

pub fn expr(d: &FeatureDialog, key: &str) -> Result<Expr, String> {
    match d.field(key).map(|f| (&f.label, &f.kind)) {
        Some((label, FieldKind::Quantity { expr, value, .. })) => match value {
            Ok(_) => Ok(Expr::new(expr.trim())),
            Err(e) => Err(format!("{label}: {e}")),
        },
        _ => Err(format!("missing field '{key}'")),
    }
}

pub fn choice(d: &FeatureDialog, key: &str) -> usize {
    d.choice_index(key).unwrap_or(0)
}

pub fn flag(d: &FeatureDialog, key: &str) -> bool {
    d.flag(key).unwrap_or(false)
}

/// Read the string of a `Text`, `Info`, or `Quantity` field.
pub fn text(d: &FeatureDialog, key: &str) -> String {
    match d.field(key).map(|f| &f.kind) {
        Some(FieldKind::Text(s) | FieldKind::Info { text: s, .. } | FieldKind::Quantity { expr: s, .. }) => s.clone(),
        _ => String::new(),
    }
}

/// Options of a `Choice` field.
pub fn choice_options(d: &FeatureDialog, key: &str) -> Vec<String> {
    match d.field(key).map(|f| &f.kind) {
        Some(FieldKind::Choice { options, .. }) => options.clone(),
        _ => Vec::new(),
    }
}

/// Currently selected option string of a `Choice` field.
pub fn choice_text(d: &FeatureDialog, key: &str) -> Option<String> {
    match d.field(key).map(|f| &f.kind) {
        Some(FieldKind::Choice { options, selected }) => options.get(*selected).cloned(),
        _ => None,
    }
}

pub fn refs<'a>(r: &'a FieldRefs, key: &str) -> &'a [Selection] {
    r.get(key).map(|v| v.as_slice()).unwrap_or(&[])
}

pub fn op_kind(i: usize) -> OpKind {
    OpKind::ALL.get(i).copied().unwrap_or(OpKind::New)
}

pub fn op_index(k: OpKind) -> usize {
    OpKind::ALL.iter().position(|x| *x == k).unwrap_or(0)
}

/// Operation choice "op" + optional target parts "targets".
pub fn read_op(d: &FeatureDialog, r: &FieldRefs) -> BodyOp {
    let kind = op_kind(choice(d, "op"));
    let targets = if kind == OpKind::New { Vec::new() } else { bodies(refs(r, "targets")) };
    BodyOp { kind, targets }
}

pub fn regions(s: &[Selection]) -> Vec<RegionRef> {
    s.iter().filter_map(|x| if let Selection::Region(r) = x { Some(*r) } else { None }).collect()
}

pub fn faces(s: &[Selection]) -> Vec<FaceRef> {
    s.iter().filter_map(|x| if let Selection::Face(f) = x { Some(*f) } else { None }).collect()
}

/// Edges, with selected faces expanded to their boundary edges.
pub fn edges(s: &[Selection], ctx: &ConvCtx) -> Vec<EdgeRef> {
    let mut out: Vec<EdgeRef> = Vec::new();
    let mut push = |e: EdgeRef| {
        if !out.contains(&e) {
            out.push(e);
        }
    };
    for x in s {
        match x {
            Selection::Edge(e) => push(*e),
            Selection::Face(f) => {
                if let Some(b) = ctx.state.body(f.body) {
                    for e in b.solid.edges.iter().filter(|e| e.tag.a == f.tag || e.tag.b == f.tag) {
                        push(EdgeRef { body: f.body, tag: e.tag });
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// Bodies of the selected parts / faces / edges (deduplicated, in order).
pub fn bodies(s: &[Selection]) -> Vec<BodyId> {
    let mut out = Vec::new();
    for b in s.iter().filter_map(super::super::refmap::RefMap::body_of) {
        if !out.contains(&b) {
            out.push(b);
        }
    }
    out
}

pub fn plane(s: &[Selection]) -> Option<PlaneRef> {
    s.iter().find_map(|x| match x {
        Selection::Plane(p) => Some(*p),
        Selection::Face(f) => Some(PlaneRef::Face(*f)),
        _ => None,
    })
}

fn axis_from(s: &[Selection]) -> Option<AxisRef> {
    s.iter().find_map(|x| match x {
        Selection::Axis(a) => Some(*a),
        Selection::Edge(e) => Some(AxisRef::Edge(*e)),
        Selection::Face(f) => Some(AxisRef::Face(*f)),
        Selection::SketchEntity(l) => Some(AxisRef::SketchLine(*l)),
        _ => None,
    })
}

/// Axis from an axis-source choice (`AXIS_OPTIONS`) + a selection field.
pub fn axis(d: &FeatureDialog, choice_key: &str, r: &FieldRefs, sel_key: &str) -> Result<AxisRef, String> {
    match choice(d, choice_key) {
        1 => Ok(AxisRef::X),
        2 => Ok(AxisRef::Y),
        3 => Ok(AxisRef::Z),
        _ => axis_from(refs(r, sel_key)).ok_or_else(|| "select an axis (edge, face, sketch line or axis)".to_string()),
    }
}

pub fn points(s: &[Selection]) -> Vec<[f64; 3]> {
    s.iter().filter_map(|x| if let Selection::Vertex { point, .. } = x { Some(*point) } else { None }).collect()
}

pub fn require<T>(v: Vec<T>, what: &str) -> Result<Vec<T>, String> {
    if v.is_empty() { Err(format!("select {what}")) } else { Ok(v) }
}

// ---- prefilling ----------------------------------------------------------

pub fn set_expr(d: &mut FeatureDialog, key: &str, e: &Expr) {
    let vars = d.variables.clone();
    if let Some(FieldKind::Quantity { kind, expr, value, min }) = d.field_mut(key).map(|f| &mut f.kind) {
        *expr = e.as_str().to_owned();
        let parsed = parse_quantity_with(expr, *kind, &UnitSettings::default(), &vars).and_then(|v| {
            if let Some(m) = *min
                && v < m
            {
                Err(format!("Must be at least {m}"))
            } else {
                Ok(v)
            }
        });
        if parsed.is_ok() || !vars.is_empty() || !expr.contains('#') {
            *value = parsed;
        }
    }
}

/// Update the string of a `Text` or `Info` field.
pub fn set_text(d: &mut FeatureDialog, key: &str, v: impl Into<String>) {
    if let Some(FieldKind::Text(s) | FieldKind::Info { text: s, .. }) = d.field_mut(key).map(|f| &mut f.kind) {
        *s = v.into();
    }
}

pub fn set_choice(d: &mut FeatureDialog, key: &str, i: usize) {
    if let Some(FieldKind::Choice { selected, options }) = d.field_mut(key).map(|f| &mut f.kind) {
        *selected = i.min(options.len().saturating_sub(1));
    }
}

pub fn set_flag(d: &mut FeatureDialog, key: &str, on: bool) {
    if let Some(FieldKind::Toggle(b) | FieldKind::Flip(b)) = d.field_mut(key).map(|f| &mut f.kind) {
        *b = on;
    }
}

pub fn set_visible(d: &mut FeatureDialog, key: &str, v: bool) {
    if let Some(f) = d.field_mut(key) {
        f.visible = v;
    }
}

/// Add the "op" choice + "targets" fields.
pub fn with_op(d: FeatureDialog) -> FeatureDialog {
    d.choice("op", "Operation", OP_OPTIONS)
}

pub fn with_targets(d: FeatureDialog) -> FeatureDialog {
    d.selection("targets", "Merge scope (empty = all touched parts)", &[SelectKind::Body], None).optional()
}

/// Show "targets" only when the operation is not New.
pub fn refresh_targets(d: &mut FeatureDialog) {
    let show = choice(d, "op") != 0;
    set_visible(d, "targets", show);
}

/// Add standard 3D translation + optional axis-angle rotation fields.
pub fn with_translate_rotate(d: FeatureDialog, defaults: [&str; 3], default_angle: &str) -> FeatureDialog {
    use SelectKind::{Edge, Face, SketchEntity};
    d.quantity("dx", "Translate X", QuantityKind::Length, defaults[0])
        .quantity("dy", "Translate Y", QuantityKind::Length, defaults[1])
        .quantity("dz", "Translate Z", QuantityKind::Length, defaults[2])
        .toggle("rotate", "Rotate", false)
        .choice("axis_src", "Rotation axis", AXIS_OPTIONS)
        .selection("axis", "Axis", &[Edge, SketchEntity, Face], Some(1))
        .quantity("angle", "Angle", QuantityKind::Angle, default_angle)
}

pub fn fill_translate_rotate(d: &mut FeatureDialog, refs: &mut FieldRefs, translate: &[Expr; 3], rotate: &Option<(AxisRef, Expr)>) {
    for (k, e) in ["dx", "dy", "dz"].iter().zip(translate) {
        set_expr(d, k, e);
    }
    if let Some((ax, ang)) = rotate {
        set_flag(d, "rotate", true);
        let (i, a) = axis_refs(ax);
        set_choice(d, "axis_src", i);
        refs.insert("axis".into(), a);
        set_expr(d, "angle", ang);
    }
}

pub fn refresh_translate_rotate(d: &mut FeatureDialog) {
    let rot = flag(d, "rotate");
    let sel = choice(d, "axis_src") == 0;
    set_visible(d, "axis_src", rot);
    set_visible(d, "axis", rot && sel);
    set_visible(d, "angle", rot);
}

pub type TranslateRotate = ([Expr; 3], Option<(AxisRef, Expr)>);

pub fn read_translate_rotate(d: &FeatureDialog, r: &FieldRefs) -> Result<TranslateRotate, String> {
    let translate = [expr(d, "dx")?, expr(d, "dy")?, expr(d, "dz")?];
    let rotate = if flag(d, "rotate") { Some((axis(d, "axis_src", r, "axis")?, expr(d, "angle")?)) } else { None };
    Ok((translate, rotate))
}

pub fn axis_refs(a: &AxisRef) -> (usize, Vec<Selection>) {
    match a {
        AxisRef::X => (1, vec![]),
        AxisRef::Y => (2, vec![]),
        AxisRef::Z => (3, vec![]),
        other => (0, vec![Selection::Axis(*other)]),
    }
}

pub fn plane_sel(p: &PlaneRef) -> Selection {
    match p {
        PlaneRef::Face(f) => Selection::Face(*f),
        p => Selection::Plane(*p),
    }
}

pub fn body_sels(b: &[BodyId]) -> Vec<Selection> {
    b.iter().map(|x| Selection::Body(*x)).collect()
}

/// Bodies in the pre-selection (parts, or parts of selected faces/edges).
pub fn pre_bodies(pre: &[Selection]) -> Vec<Selection> {
    body_sels(&bodies(pre))
}

pub fn pre_filter(pre: &[Selection], f: impl Fn(&Selection) -> bool) -> Vec<Selection> {
    pre.iter().filter(|x| f(x)).copied().collect()
}

/// Regions of the last sketch before the edited feature, if it has exactly one region.
pub fn last_sketch_single_region(ctx: &ConvCtx) -> Vec<Selection> {
    let last = ctx
        .studio
        .features
        .iter()
        .take_while(|f| Some(f.id) != ctx.editing)
        .filter(|f| !f.suppressed && matches!(f.kind, cad_model::FeatureKind::Sketch(_)))
        .last();
    let Some(f) = last else { return vec![] };
    match ctx.state.sketches.get(&f.id) {
        Some(sk) if sk.regions.len() == 1 => vec![Selection::Region(RegionRef { sketch: f.id, region: sk.regions[0].id })],
        _ => vec![],
    }
}
