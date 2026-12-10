//! Revolve: regions about an axis (selected or X/Y/Z), full / one side /
//! symmetric / two sides.

use super::fields::*;
use super::Built;
use crate::icons::Icon;
use crate::scene::pick_result::SelectKind::*;
use crate::ui::widgets::dialog::{FeatureDialog, QuantityKind};
use cad_model::feature::{RevolveExtent, RevolveFeature};
use cad_model::{FeatureKind, Selection};

const TYPES: &[&str] = &["Full", "One direction", "Symmetric", "Two directions"];

pub fn dialog() -> FeatureDialog {
    let d = FeatureDialog::new("revolve", "Revolve", Icon::Revolve);
    let d = with_op(d)
        .selection("profiles", "Sketch regions", &[SketchRegion], None)
        .choice("axis_src", "Axis", AXIS_OPTIONS)
        .selection("axis", "Revolve axis", &[Edge, SketchEntity, Face], Some(1))
        .tip("A straight edge, sketch line, cylindrical face or construction axis")
        .choice("type", "Revolve type", TYPES)
        .quantity("angle", "Angle", QuantityKind::Angle, "180 deg")
        .quantity("angle2", "Second angle", QuantityKind::Angle, "90 deg")
        .flip("flip", "Opposite direction");
    with_targets(d)
}

pub fn build(prefill: Option<&FeatureKind>, pre: &[Selection], ctx: &ConvCtx) -> Built {
    let mut d = dialog();
    let mut refs = FieldRefs::new();
    if let Some(FeatureKind::Revolve(f)) = prefill {
        refs.insert("profiles".into(), f.regions.iter().map(|r| Selection::Region(*r)).collect());
        let (i, a) = axis_refs(&f.axis);
        set_choice(&mut d, "axis_src", i);
        refs.insert("axis".into(), a);
        let (t, a1, a2) = match &f.extent {
            RevolveExtent::Full => (0, None, None),
            RevolveExtent::OneSide(a) => (1, Some(a), None),
            RevolveExtent::Symmetric(a) => (2, Some(a), None),
            RevolveExtent::TwoSides(a, b) => (3, Some(a), Some(b)),
        };
        set_choice(&mut d, "type", t);
        if let Some(a) = a1 {
            set_expr(&mut d, "angle", a);
        }
        if let Some(b) = a2 {
            set_expr(&mut d, "angle2", b);
        }
        set_flag(&mut d, "flip", f.flip);
        set_choice(&mut d, "op", op_index(f.op.kind));
        refs.insert("targets".into(), body_sels(&f.op.targets));
    } else {
        let mut p = pre_filter(pre, |s| matches!(s, Selection::Region(_)));
        if p.is_empty() {
            p = last_sketch_single_region(ctx);
        }
        refs.insert("profiles".into(), p);
        refs.insert("axis".into(), pre_filter(pre, |s| matches!(s, Selection::Edge(_) | Selection::SketchEntity(_) | Selection::Axis(_))).into_iter().take(1).collect());
    }
    Built { dialog: d, refs }
}

pub fn refresh(d: &mut FeatureDialog) {
    let t = choice(d, "type");
    set_visible(d, "axis", choice(d, "axis_src") == 0);
    set_visible(d, "angle", t != 0);
    set_visible(d, "angle2", t == 3);
    refresh_targets(d);
}

pub fn to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let regions = require(regions(refs(r, "profiles")), "sketch regions to revolve")?;
    let axis = axis(d, "axis_src", r, "axis")?;
    let extent = match choice(d, "type") {
        0 => RevolveExtent::Full,
        1 => RevolveExtent::OneSide(expr(d, "angle")?),
        2 => RevolveExtent::Symmetric(expr(d, "angle")?),
        _ => RevolveExtent::TwoSides(expr(d, "angle")?, expr(d, "angle2")?),
    };
    Ok(FeatureKind::Revolve(RevolveFeature { regions, axis, extent, flip: flag(d, "flip"), op: read_op(d, r) }))
}
