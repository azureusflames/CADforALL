//! Linear (one or two directions) and circular patterns of parts.

use super::fields::*;
use super::Built;
use crate::icons::Icon;
use crate::scene::pick_result::SelectKind::*;
use crate::ui::widgets::dialog::{FeatureDialog, QuantityKind};
use cad_model::feature::{CircularPatternFeature, LinearPatternFeature};
use cad_model::{FeatureKind, Selection};

const DIR_KINDS: &[crate::scene::pick_result::SelectKind] = &[Edge, SketchEntity, Face];

pub fn linear_dialog() -> FeatureDialog {
    FeatureDialog::new("linear_pattern", "Linear pattern", Icon::LinearPattern)
        .selection("bodies", "Parts to pattern", &[Body, Face, Edge], None)
        .choice("dir_src", "Direction", AXIS_OPTIONS)
        .selection("dir", "Direction (edge, line, face normal)", DIR_KINDS, Some(1))
        .quantity("spacing", "Distance", QuantityKind::Length, "20 mm")
        .quantity("count", "Instance count", QuantityKind::Count, "3")
        .flip("flip", "Opposite direction")
        .toggle("second", "Second direction", false)
        .choice("dir2_src", "Second direction", AXIS_OPTIONS)
        .selection("dir2", "Second direction (edge, line, face)", DIR_KINDS, Some(1))
        .quantity("spacing2", "Second distance", QuantityKind::Length, "20 mm")
        .quantity("count2", "Second count", QuantityKind::Count, "2")
        .toggle("merge", "Merge with original", true)
}

pub fn build_linear(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let mut d = linear_dialog();
    let mut refs = FieldRefs::new();
    refs.insert("bodies".into(), pre_bodies(pre));
    if let Some(FeatureKind::LinearPattern(f)) = prefill {
        refs.insert("bodies".into(), body_sels(&f.bodies));
        let (i, a) = axis_refs(&f.direction);
        set_choice(&mut d, "dir_src", i);
        refs.insert("dir".into(), a);
        set_expr(&mut d, "spacing", &f.spacing);
        set_expr(&mut d, "count", &f.count);
        set_flag(&mut d, "flip", f.flip);
        if let Some((ax, n, s)) = &f.second {
            set_flag(&mut d, "second", true);
            let (i, a) = axis_refs(ax);
            set_choice(&mut d, "dir2_src", i);
            refs.insert("dir2".into(), a);
            set_expr(&mut d, "count2", n);
            set_expr(&mut d, "spacing2", s);
        }
        set_flag(&mut d, "merge", f.merge);
    }
    Built { dialog: d, refs }
}

pub fn refresh_linear(d: &mut FeatureDialog) {
    set_visible(d, "dir", choice(d, "dir_src") == 0);
    let two = flag(d, "second");
    set_visible(d, "dir2_src", two);
    set_visible(d, "dir2", two && choice(d, "dir2_src") == 0);
    set_visible(d, "spacing2", two);
    set_visible(d, "count2", two);
}

pub fn linear_to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let bodies = require(bodies(refs(r, "bodies")), "parts to pattern")?;
    let direction = axis(d, "dir_src", r, "dir")?;
    let second = if flag(d, "second") { Some((axis(d, "dir2_src", r, "dir2")?, expr(d, "count2")?, expr(d, "spacing2")?)) } else { None };
    Ok(FeatureKind::LinearPattern(LinearPatternFeature {
        bodies,
        direction,
        count: expr(d, "count")?,
        spacing: expr(d, "spacing")?,
        flip: flag(d, "flip"),
        second,
        merge: flag(d, "merge"),
    }))
}

pub fn circular_dialog() -> FeatureDialog {
    FeatureDialog::new("circular_pattern", "Circular pattern", Icon::CircularPattern)
        .selection("bodies", "Parts to pattern", &[Body, Face, Edge], None)
        .choice("axis_src", "Axis", AXIS_OPTIONS)
        .selection("axis", "Axis (edge, line, cylindrical face)", DIR_KINDS, Some(1))
        .quantity("angle", "Total angle", QuantityKind::Angle, "360 deg")
        .quantity("count", "Instance count", QuantityKind::Count, "4")
        .flip("flip", "Opposite direction")
        .toggle("merge", "Merge with original", true)
}

pub fn build_circular(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let mut d = circular_dialog();
    let mut refs = FieldRefs::new();
    refs.insert("bodies".into(), pre_bodies(pre));
    if let Some(FeatureKind::CircularPattern(f)) = prefill {
        refs.insert("bodies".into(), body_sels(&f.bodies));
        let (i, a) = axis_refs(&f.axis);
        set_choice(&mut d, "axis_src", i);
        refs.insert("axis".into(), a);
        set_expr(&mut d, "angle", &f.angle);
        set_expr(&mut d, "count", &f.count);
        set_flag(&mut d, "flip", f.flip);
        set_flag(&mut d, "merge", f.merge);
    } else {
        set_choice(&mut d, "axis_src", 3);
    }
    Built { dialog: d, refs }
}

pub fn refresh_circular(d: &mut FeatureDialog) {
    set_visible(d, "axis", choice(d, "axis_src") == 0);
}

pub fn circular_to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let bodies = require(bodies(refs(r, "bodies")), "parts to pattern")?;
    Ok(FeatureKind::CircularPattern(CircularPatternFeature {
        bodies,
        axis: axis(d, "axis_src", r, "axis")?,
        count: expr(d, "count")?,
        angle: expr(d, "angle")?,
        flip: flag(d, "flip"),
        merge: flag(d, "merge"),
    }))
}
