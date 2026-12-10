//! Extrude: regions / planar faces, end conditions (blind, symmetric, up to
//! face, through all), optional second direction, draft, flip, body operation.

use super::fields::*;
use super::Built;
use crate::icons::Icon;
use crate::scene::pick_result::SelectKind::*;
use crate::ui::widgets::dialog::{FeatureDialog, QuantityKind};
use cad_model::feature::{EndCondition, ExtrudeFeature};
use cad_model::{Expr, FeatureKind, Selection};

const END1: &[&str] = &["Blind", "Symmetric", "Up to face", "Through all"];
const END2: &[&str] = &["Blind", "Up to face", "Through all"];

pub fn dialog() -> FeatureDialog {
    let d = FeatureDialog::new("extrude", "Extrude", Icon::Extrude);
    let d = with_op(d)
        .selection("profiles", "Sketch regions and planar faces", &[SketchRegion, Face], None)
        .tip("Click closed sketch regions or planar faces in the viewport")
        .choice("end", "End type", END1)
        .quantity("depth", "Depth", QuantityKind::Length, "25 mm")
        .selection("up_to", "Up to face", &[Face], Some(1))
        .quantity("offset", "Offset", QuantityKind::Length, "0 mm")
        .flip("flip", "Opposite direction")
        .toggle("second", "Second direction", false)
        .choice("end2", "Second end type", END2)
        .quantity("depth2", "Second depth", QuantityKind::Length, "10 mm")
        .selection("up_to2", "Second: up to face", &[Face], Some(1))
        .toggle("draft_on", "Draft", false)
        .quantity("draft", "Draft angle", QuantityKind::Angle, "3 deg");
    with_targets(d)
}

fn prefill_end(d: &mut FeatureDialog, e: &EndCondition, second: bool, refs: &mut FieldRefs) {
    let (end, depth, upto) = if second { ("end2", "depth2", "up_to2") } else { ("end", "depth", "up_to") };
    let idx = |name: &str| (if second { END2 } else { END1 }).iter().position(|x| *x == name).unwrap_or(0);
    match e {
        EndCondition::Blind(x) => {
            set_choice(d, end, idx("Blind"));
            set_expr(d, depth, x);
        }
        EndCondition::Symmetric(x) => {
            set_choice(d, end, idx("Symmetric"));
            set_expr(d, depth, x);
        }
        EndCondition::UpToFace { face, offset } => {
            set_choice(d, end, idx("Up to face"));
            refs.insert(upto.into(), vec![Selection::Face(*face)]);
            if !second {
                set_expr(d, "offset", offset);
            }
        }
        EndCondition::ThroughAll => set_choice(d, end, idx("Through all")),
    }
}

pub fn build(prefill: Option<&FeatureKind>, pre: &[Selection], ctx: &ConvCtx) -> Built {
    let mut d = dialog();
    let mut refs = FieldRefs::new();
    match prefill {
        Some(FeatureKind::Extrude(e)) => {
            let mut p: Vec<Selection> = e.regions.iter().map(|r| Selection::Region(*r)).collect();
            p.extend(e.faces.iter().map(|f| Selection::Face(*f)));
            refs.insert("profiles".into(), p);
            prefill_end(&mut d, &e.end, false, &mut refs);
            if let Some(s) = &e.second {
                set_flag(&mut d, "second", true);
                prefill_end(&mut d, s, true, &mut refs);
            }
            set_flag(&mut d, "flip", e.flip);
            if let Some(a) = &e.draft {
                set_flag(&mut d, "draft_on", true);
                set_expr(&mut d, "draft", a);
            }
            set_choice(&mut d, "op", op_index(e.op.kind));
            refs.insert("targets".into(), body_sels(&e.op.targets));
        }
        _ => {
            let mut p = pre_filter(pre, |s| matches!(s, Selection::Region(_) | Selection::Face(_)));
            if p.is_empty() {
                p = super::text_profiles::last_sketch_text(ctx);
                if !p.is_empty() {
                    set_expr(&mut d, "depth", &Expr::new("1 mm"));
                }
            }
            if p.is_empty() {
                p = last_sketch_single_region(ctx);
            }
            refs.insert("profiles".into(), p);
        }
    }
    Built { dialog: d, refs }
}

pub fn refresh(d: &mut FeatureDialog) {
    let end = choice(d, "end");
    set_visible(d, "depth", end <= 1);
    set_visible(d, "up_to", end == 2);
    set_visible(d, "offset", end == 2);
    let second = flag(d, "second") && end != 1;
    set_visible(d, "second", end != 1);
    let end2 = choice(d, "end2");
    set_visible(d, "end2", second);
    set_visible(d, "depth2", second && end2 == 0);
    set_visible(d, "up_to2", second && end2 == 1);
    let draft = flag(d, "draft_on");
    set_visible(d, "draft", draft);
    refresh_targets(d);
}

fn read_end(d: &FeatureDialog, r: &FieldRefs, second: bool) -> Result<EndCondition, String> {
    let (end, depth, upto) = if second { ("end2", "depth2", "up_to2") } else { ("end", "depth", "up_to") };
    let name = (if second { END2 } else { END1 })[choice(d, end).min(if second { 2 } else { 3 })];
    Ok(match name {
        "Blind" => EndCondition::Blind(expr(d, depth)?),
        "Symmetric" => EndCondition::Symmetric(expr(d, depth)?),
        "Up to face" => {
            let face = *faces(refs(r, upto)).first().ok_or("select the face to extrude up to")?;
            let offset = if second { Expr::new("0 mm") } else { expr(d, "offset")? };
            EndCondition::UpToFace { face, offset }
        }
        _ => EndCondition::ThroughAll,
    })
}

pub fn to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let profiles = refs(r, "profiles");
    let regions = regions(profiles);
    let faces = faces(profiles);
    if regions.is_empty() && faces.is_empty() {
        return Err("select sketch regions or planar faces".into());
    }
    let end = read_end(d, r, false)?;
    let second = if flag(d, "second") && !matches!(end, EndCondition::Symmetric(_)) { Some(read_end(d, r, true)?) } else { None };
    let draft = if flag(d, "draft_on") { Some(expr(d, "draft")?) } else { None };
    Ok(FeatureKind::Extrude(ExtrudeFeature { regions, faces, end, second, flip: flag(d, "flip"), draft, op: read_op(d, r) }))
}
