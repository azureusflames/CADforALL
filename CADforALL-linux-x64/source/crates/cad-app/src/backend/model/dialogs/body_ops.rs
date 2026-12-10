//! Boolean, mirror, split, transform and delete-bodies dialogs.

use super::fields::*;
use super::Built;
use crate::icons::Icon;
use crate::scene::pick_result::SelectKind::*;
use crate::ui::widgets::dialog::{FeatureDialog, QuantityKind};
use cad_model::feature::{BooleanFeature, DeleteBodiesFeature, MirrorFeature, OpKind, SplitFeature, TransformFeature};
use cad_model::{FeatureKind, Selection};

const BOOL_OPS: &[&str] = &["Union", "Subtract", "Intersect"];
const BOOL_KINDS: [OpKind; 3] = [OpKind::Add, OpKind::Remove, OpKind::Intersect];

fn parts(key: &str, label: &str, d: FeatureDialog) -> FeatureDialog {
    d.selection(key, label, &[Body, Face, Edge], None).tip("Click parts (faces/edges select their part)")
}

fn pre_parts(pre: &[Selection]) -> FieldRefs {
    let mut r = FieldRefs::new();
    r.insert("bodies".into(), pre_bodies(pre));
    r
}

pub fn boolean_dialog() -> FeatureDialog {
    let d = FeatureDialog::new("boolean", "Boolean", Icon::Boolean).choice("op", "Operation", BOOL_OPS);
    let d = parts("targets", "Target parts", d);
    parts("tools", "Tool parts", d).toggle("keep", "Keep tools", false)
}

pub fn build_boolean(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let mut d = boolean_dialog();
    let mut refs = FieldRefs::new();
    if let Some(FeatureKind::Boolean(f)) = prefill {
        set_choice(&mut d, "op", BOOL_KINDS.iter().position(|k| *k == f.op).unwrap_or(0));
        refs.insert("targets".into(), body_sels(&f.targets));
        refs.insert("tools".into(), body_sels(&f.tools));
        set_flag(&mut d, "keep", f.keep_tools);
    } else {
        let b = pre_bodies(pre);
        refs.insert("targets".into(), b.iter().take(1).copied().collect());
        refs.insert("tools".into(), b.iter().skip(1).copied().collect());
    }
    Built { dialog: d, refs }
}

pub fn boolean_to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let targets = require(bodies(refs(r, "targets")), "target parts")?;
    let tools = require(bodies(refs(r, "tools")), "tool parts")?;
    let op = BOOL_KINDS[choice(d, "op").min(2)];
    Ok(FeatureKind::Boolean(BooleanFeature { op, targets, tools, keep_tools: flag(d, "keep") }))
}

pub fn mirror_dialog() -> FeatureDialog {
    parts("bodies", "Parts to mirror", FeatureDialog::new("mirror", "Mirror", Icon::Mirror))
        .selection("plane", "Mirror plane", &[Plane, Face], Some(1))
        .toggle("merge", "Merge with original", true)
}

pub fn build_mirror(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let mut d = mirror_dialog();
    let mut refs = pre_parts(pre);
    if let Some(FeatureKind::Mirror(f)) = prefill {
        refs.insert("bodies".into(), body_sels(&f.bodies));
        refs.insert("plane".into(), vec![plane_sel(&f.plane)]);
        set_flag(&mut d, "merge", f.merge);
    } else {
        refs.insert("plane".into(), pre_filter(pre, |s| matches!(s, Selection::Plane(_))).into_iter().take(1).collect());
    }
    Built { dialog: d, refs }
}

pub fn mirror_to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let bodies = require(bodies(refs(r, "bodies")), "parts to mirror")?;
    let plane = plane(refs(r, "plane")).ok_or("select a mirror plane")?;
    Ok(FeatureKind::Mirror(MirrorFeature { bodies, plane, merge: flag(d, "merge") }))
}

pub fn split_dialog() -> FeatureDialog {
    parts("bodies", "Parts to split", FeatureDialog::new("split", "Split", Icon::Split))
        .selection("plane", "Split plane", &[Plane, Face], Some(1))
        .toggle("keep_both", "Keep both sides", true)
}

pub fn build_split(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let mut d = split_dialog();
    let mut refs = pre_parts(pre);
    if let Some(FeatureKind::Split(f)) = prefill {
        refs.insert("bodies".into(), body_sels(&f.bodies));
        refs.insert("plane".into(), vec![plane_sel(&f.plane)]);
        set_flag(&mut d, "keep_both", f.keep_both);
    } else {
        refs.insert("plane".into(), pre_filter(pre, |s| matches!(s, Selection::Plane(_))).into_iter().take(1).collect());
    }
    Built { dialog: d, refs }
}

pub fn split_to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let bodies = require(bodies(refs(r, "bodies")), "parts to split")?;
    let plane = plane(refs(r, "plane")).ok_or("select a split plane")?;
    Ok(FeatureKind::Split(SplitFeature { bodies, plane, keep_both: flag(d, "keep_both") }))
}

pub fn transform_dialog() -> FeatureDialog {
    parts("bodies", "Parts", FeatureDialog::new("transform", "Transform", Icon::Cursor))
        .quantity("dx", "Translate X", QuantityKind::Length, "0 mm")
        .quantity("dy", "Translate Y", QuantityKind::Length, "0 mm")
        .quantity("dz", "Translate Z", QuantityKind::Length, "10 mm")
        .toggle("rotate", "Rotate", false)
        .choice("axis_src", "Rotation axis", AXIS_OPTIONS)
        .selection("axis", "Axis", &[Edge, SketchEntity, Face], Some(1))
        .quantity("angle", "Angle", QuantityKind::Angle, "90 deg")
        .toggle("copy", "Copy parts", false)
}

pub fn build_transform(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let mut d = transform_dialog();
    let mut refs = pre_parts(pre);
    if let Some(FeatureKind::Transform(f)) = prefill {
        refs.insert("bodies".into(), body_sels(&f.bodies));
        for (k, e) in ["dx", "dy", "dz"].iter().zip(&f.translate) {
            set_expr(&mut d, k, e);
        }
        if let Some((ax, ang)) = &f.rotate {
            set_flag(&mut d, "rotate", true);
            let (i, a) = axis_refs(ax);
            set_choice(&mut d, "axis_src", i);
            refs.insert("axis".into(), a);
            set_expr(&mut d, "angle", ang);
        }
        set_flag(&mut d, "copy", f.copy);
    }
    Built { dialog: d, refs }
}

pub fn refresh_transform(d: &mut FeatureDialog) {
    let rot = flag(d, "rotate");
    let sel = choice(d, "axis_src") == 0;
    set_visible(d, "axis_src", rot);
    set_visible(d, "axis", rot && sel);
    set_visible(d, "angle", rot);
}

pub fn transform_to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let bodies = require(bodies(refs(r, "bodies")), "parts to transform")?;
    let translate = [expr(d, "dx")?, expr(d, "dy")?, expr(d, "dz")?];
    let rotate = if flag(d, "rotate") { Some((axis(d, "axis_src", r, "axis")?, expr(d, "angle")?)) } else { None };
    Ok(FeatureKind::Transform(TransformFeature { bodies, translate, rotate, copy: flag(d, "copy") }))
}

pub fn delete_dialog() -> FeatureDialog {
    parts("bodies", "Parts to delete", FeatureDialog::new("delete_bodies", "Delete parts", Icon::Delete))
}

pub fn build_delete(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let d = delete_dialog();
    let mut refs = pre_parts(pre);
    if let Some(FeatureKind::DeleteBodies(f)) = prefill {
        refs.insert("bodies".into(), body_sels(&f.bodies));
    }
    Built { dialog: d, refs }
}

pub fn delete_to_kind(_d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let bodies = require(bodies(refs(r, "bodies")), "parts to delete")?;
    Ok(FeatureKind::DeleteBodies(DeleteBodiesFeature { bodies }))
}
