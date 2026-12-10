//! Direct face edits: offset, move, delete (heal), replace, draft.

use super::fields::*;
use super::Built;
use crate::icons::Icon;
use crate::scene::pick_result::SelectKind::*;
use crate::ui::widgets::dialog::{FeatureDialog, QuantityKind};
use cad_model::feature::{FaceEditFeature, FaceEditOp};
use cad_model::{FeatureKind, Selection};

fn faces_field(kind: &str, title: &str, icon: Icon) -> FeatureDialog {
    FeatureDialog::new(kind, title, icon).selection("faces", "Faces", &[Face], None)
}

pub fn offset_dialog() -> FeatureDialog {
    faces_field("offset_face", "Offset face", Icon::Shell)
        .tip("Positive moves faces out of the material (a hole shrinks)")
        .quantity("distance", "Distance", QuantityKind::Length, "1 mm")
        .flip("flip", "Opposite direction")
}

pub fn move_dialog() -> FeatureDialog {
    faces_field("move_face", "Move face", Icon::Cursor)
        .tip("Select every face of a boss or hole to move it")
        .quantity("dx", "Translate X", QuantityKind::Length, "5 mm")
        .quantity("dy", "Translate Y", QuantityKind::Length, "0 mm")
        .quantity("dz", "Translate Z", QuantityKind::Length, "0 mm")
        .toggle("rotate", "Rotate", false)
        .choice("axis_src", "Rotation axis", AXIS_OPTIONS)
        .selection("axis", "Axis", &[Edge, SketchEntity, Face], Some(1))
        .quantity("angle", "Angle", QuantityKind::Angle, "10 deg")
}

pub fn delete_dialog() -> FeatureDialog {
    faces_field("delete_face", "Delete face", Icon::Delete).info(
        "hint",
        "",
        "Removes holes, pockets, bosses, fillets and chamfers; neighbouring faces extend to close the gap",
    )
}

pub fn replace_dialog() -> FeatureDialog {
    faces_field("replace_face", "Replace face", Icon::Plane)
        .selection("target", "Replace with face", &[Face], Some(1))
        .quantity("offset", "Offset", QuantityKind::Length, "0 mm")
}

pub fn draft_dialog() -> FeatureDialog {
    faces_field("draft", "Draft", Icon::Draft)
        .selection("neutral", "Neutral plane", &[Plane, Face], Some(1))
        .quantity("angle", "Draft angle", QuantityKind::Angle, "3 deg")
        .flip("flip", "Flip pull direction")
}

fn pre_faces(pre: &[Selection]) -> Vec<Selection> {
    pre_filter(pre, |s| matches!(s, Selection::Face(_)))
}

fn base(d: FeatureDialog, prefill: Option<&FeatureKind>, pre: &[Selection]) -> (FeatureDialog, FieldRefs, Option<FaceEditOp>) {
    let mut refs = FieldRefs::new();
    match prefill {
        Some(FeatureKind::FaceEdit(f)) => {
            refs.insert("faces".into(), f.faces.iter().map(|x| Selection::Face(*x)).collect());
            (d, refs, Some(f.op.clone()))
        }
        _ => {
            refs.insert("faces".into(), pre_faces(pre));
            (d, refs, None)
        }
    }
}

pub fn build_offset(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let (mut d, refs, op) = base(offset_dialog(), prefill, pre);
    if let Some(FaceEditOp::Offset { distance }) = op {
        set_expr(&mut d, "distance", &distance);
    }
    Built { dialog: d, refs }
}

pub fn build_move(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let (mut d, mut refs, op) = base(move_dialog(), prefill, pre);
    if let Some(FaceEditOp::Move { translate, rotate }) = op {
        for (k, e) in ["dx", "dy", "dz"].iter().zip(&translate) {
            set_expr(&mut d, k, e);
        }
        if let Some((ax, ang)) = rotate {
            set_flag(&mut d, "rotate", true);
            let (i, a) = axis_refs(&ax);
            set_choice(&mut d, "axis_src", i);
            refs.insert("axis".into(), a);
            set_expr(&mut d, "angle", &ang);
        }
    }
    Built { dialog: d, refs }
}

pub fn refresh_move(d: &mut FeatureDialog) {
    let rot = flag(d, "rotate");
    let sel = choice(d, "axis_src") == 0;
    set_visible(d, "axis_src", rot);
    set_visible(d, "axis", rot && sel);
    set_visible(d, "angle", rot);
}

pub fn build_delete(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let (d, refs, _) = base(delete_dialog(), prefill, pre);
    Built { dialog: d, refs }
}

pub fn build_replace(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let (mut d, mut refs, op) = base(replace_dialog(), prefill, pre);
    if let Some(FaceEditOp::Replace { target, offset }) = op {
        refs.insert("target".into(), vec![Selection::Face(target)]);
        set_expr(&mut d, "offset", &offset);
    }
    Built { dialog: d, refs }
}

pub fn build_draft(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let (mut d, mut refs, op) = base(draft_dialog(), prefill, pre);
    if let Some(FaceEditOp::Draft { neutral, angle, flip }) = op {
        refs.insert("neutral".into(), vec![plane_sel(&neutral)]);
        set_expr(&mut d, "angle", &angle);
        set_flag(&mut d, "flip", flip);
    }
    Built { dialog: d, refs }
}

fn kind(r: &FieldRefs, op: FaceEditOp) -> Result<FeatureKind, String> {
    let faces = require(faces(refs(r, "faces")), "faces")?;
    Ok(FeatureKind::FaceEdit(FaceEditFeature { faces, op }))
}

pub fn offset_to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let mut distance = expr(d, "distance")?;
    if flag(d, "flip") {
        distance = cad_model::Expr::new(format!("-({})", distance.0));
    }
    kind(r, FaceEditOp::Offset { distance })
}

pub fn move_to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let translate = [expr(d, "dx")?, expr(d, "dy")?, expr(d, "dz")?];
    let rotate = if flag(d, "rotate") { Some((axis(d, "axis_src", r, "axis")?, expr(d, "angle")?)) } else { None };
    kind(r, FaceEditOp::Move { translate, rotate })
}

pub fn delete_to_kind(_d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    kind(r, FaceEditOp::Delete)
}

pub fn replace_to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let target = faces(refs(r, "target")).first().copied().ok_or("select the face to replace with")?;
    kind(r, FaceEditOp::Replace { target, offset: expr(d, "offset")? })
}

pub fn draft_to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let neutral = plane(refs(r, "neutral")).ok_or("select the neutral plane")?;
    kind(r, FaceEditOp::Draft { neutral, angle: expr(d, "angle")?, flip: flag(d, "flip") })
}

/// Dialog kind of a face-edit feature.
pub fn kind_of(op: &FaceEditOp) -> &'static str {
    match op {
        FaceEditOp::Offset { .. } => "offset_face",
        FaceEditOp::Move { .. } => "move_face",
        FaceEditOp::Delete => "delete_face",
        FaceEditOp::Replace { .. } => "replace_face",
        FaceEditOp::Draft { .. } => "draft",
    }
}
