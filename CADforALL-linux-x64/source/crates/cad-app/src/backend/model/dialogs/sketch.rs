//! "Choose a sketch plane" dialog (new sketch, DXF import target).

use super::fields::*;
use super::Built;
use crate::icons::Icon;
use crate::scene::pick_result::SelectKind::*;
use crate::ui::widgets::dialog::FeatureDialog;
use cad_model::feature::SketchFeature;
use cad_model::{FeatureKind, PlaneRef, Selection};

pub fn dialog() -> FeatureDialog {
    FeatureDialog::new("sketch", "Sketch", Icon::Sketch)
        .selection("plane", "Sketch plane (plane or planar face)", &[Plane, Face], Some(1))
        .tip("Click a datum plane or a planar face; the sketch opens immediately")
}

pub fn build(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let d = dialog();
    let mut refs = FieldRefs::new();
    match prefill {
        Some(FeatureKind::Sketch(s)) => {
            refs.insert("plane".into(), vec![plane_sel(&s.plane)]);
        }
        _ => {
            refs.insert("plane".into(), pre_filter(pre, |s| matches!(s, Selection::Plane(_) | Selection::Face(_))).into_iter().take(1).collect());
        }
    }
    Built { dialog: d, refs }
}

/// A new empty sketch on the chosen plane.
pub fn to_kind(_d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let plane = plane(refs(r, "plane")).ok_or("select a sketch plane")?;
    Ok(FeatureKind::Sketch(SketchFeature { plane, sketch: cad_sketch::Sketch::default() }))
}

/// Plane for a DXF import (empty = Top).
pub fn dxf_dialog(file: &str) -> FeatureDialog {
    let mut d = FeatureDialog::new("import_dxf", "Import DXF as sketch", Icon::Import)
        .selection("plane", "Sketch plane (empty = Top)", &[Plane, Face], Some(1))
        .optional();
    d.preview = false;
    d.title = format!("Import {file}");
    d
}

pub fn dxf_plane(r: &FieldRefs) -> PlaneRef {
    plane(refs(r, "plane")).unwrap_or(PlaneRef::Top)
}
