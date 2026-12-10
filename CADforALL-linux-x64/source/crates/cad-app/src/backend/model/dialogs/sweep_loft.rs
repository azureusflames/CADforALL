//! Sweep (regions along sketch curves or model edges) and loft (ordered sections).

use super::fields::*;
use super::Built;
use crate::icons::Icon;
use crate::scene::pick_result::SelectKind::*;
use crate::ui::widgets::dialog::{FeatureDialog, QuantityKind};
use cad_model::feature::{LoftFeature, SweepFeature, SweepPath};
use cad_model::{FeatureKind, Selection};

pub fn sweep_dialog() -> FeatureDialog {
    let d = FeatureDialog::new("sweep", "Sweep", Icon::Sweep);
    let d = with_op(d)
        .selection("profiles", "Sketch regions", &[SketchRegion], None)
        .selection("path", "Sweep path (sketch curves or edges)", &[SketchEntity, Edge], None)
        .toggle("keep", "Keep profile orientation", false)
        .toggle("twist_on", "Twist", false)
        .quantity("twist", "Twist angle", QuantityKind::Angle, "90 deg");
    with_targets(d)
}

pub fn build_sweep(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let mut d = sweep_dialog();
    let mut refs = FieldRefs::new();
    if let Some(FeatureKind::Sweep(f)) = prefill {
        refs.insert("profiles".into(), f.regions.iter().map(|r| Selection::Region(*r)).collect());
        let path = match &f.path {
            SweepPath::SketchCurves(c) => c.iter().map(|x| Selection::SketchEntity(*x)).collect(),
            SweepPath::Edges(e) => e.iter().map(|x| Selection::Edge(*x)).collect(),
        };
        refs.insert("path".into(), path);
        set_flag(&mut d, "keep", f.keep_orientation);
        if let Some(t) = &f.twist {
            set_flag(&mut d, "twist_on", true);
            set_expr(&mut d, "twist", t);
        }
        set_choice(&mut d, "op", op_index(f.op.kind));
        refs.insert("targets".into(), body_sels(&f.op.targets));
    } else {
        refs.insert("profiles".into(), pre_filter(pre, |s| matches!(s, Selection::Region(_))));
        refs.insert("path".into(), pre_filter(pre, |s| matches!(s, Selection::SketchEntity(_) | Selection::Edge(_))));
    }
    Built { dialog: d, refs }
}

pub fn refresh_sweep(d: &mut FeatureDialog) {
    let t = flag(d, "twist_on");
    set_visible(d, "twist", t);
    refresh_targets(d);
}

pub fn sweep_to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let regions = require(regions(refs(r, "profiles")), "sketch regions to sweep")?;
    let p = refs(r, "path");
    let curves: Vec<_> = p.iter().filter_map(|s| if let Selection::SketchEntity(e) = s { Some(*e) } else { None }).collect();
    let edges: Vec<_> = p.iter().filter_map(|s| if let Selection::Edge(e) = s { Some(*e) } else { None }).collect();
    let path = match (curves.is_empty(), edges.is_empty()) {
        (false, true) => SweepPath::SketchCurves(curves),
        (true, false) => SweepPath::Edges(edges),
        (true, true) => return Err("select the sweep path".into()),
        _ => return Err("the path must be all sketch curves or all edges".into()),
    };
    let twist = if flag(d, "twist_on") { Some(expr(d, "twist")?) } else { None };
    Ok(FeatureKind::Sweep(SweepFeature { regions, path, keep_orientation: flag(d, "keep"), twist, op: read_op(d, r) }))
}

pub fn loft_dialog() -> FeatureDialog {
    let d = FeatureDialog::new("loft", "Loft", Icon::Loft);
    let d = with_op(d)
        .selection("sections", "Profiles (in order)", &[SketchRegion], None)
        .tip("Pick one region per section, in loft order")
        .toggle("closed", "Closed loft", false);
    with_targets(d)
}

pub fn build_loft(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let mut d = loft_dialog();
    let mut refs = FieldRefs::new();
    if let Some(FeatureKind::Loft(f)) = prefill {
        refs.insert("sections".into(), f.sections.iter().map(|r| Selection::Region(*r)).collect());
        set_flag(&mut d, "closed", f.closed);
        set_choice(&mut d, "op", op_index(f.op.kind));
        refs.insert("targets".into(), body_sels(&f.op.targets));
    } else {
        refs.insert("sections".into(), pre_filter(pre, |s| matches!(s, Selection::Region(_))));
    }
    Built { dialog: d, refs }
}

pub fn loft_to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let sections = regions(refs(r, "sections"));
    if sections.len() < 2 {
        return Err("select at least two profiles".into());
    }
    Ok(FeatureKind::Loft(LoftFeature { sections, closed: flag(d, "closed"), op: read_op(d, r) }))
}
