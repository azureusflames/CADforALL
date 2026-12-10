//! Fit dialog: hole-side and shaft-side faces, preset (print presets filled
//! from the printer calibration in Settings, or ISO 286 fits), side.

use super::fields::*;
use super::Built;
use crate::icons::Icon;
use crate::scene::pick_result::SelectKind;
use crate::ui::widgets::dialog::{FeatureDialog, FieldKind, QuantityKind};
use cad_model::feature::{FitFeature, FitPreset, FitSide};
use cad_model::regen::features::fit::nominal_diameter;
use cad_model::{Expr, FeatureKind, Selection};

fn presets() -> Vec<FitPreset> {
    FitPreset::all()
}

pub fn dialog() -> FeatureDialog {
    let labels: Vec<String> = presets().iter().map(|p| p.label()).collect();
    let labels: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
    let sides: Vec<&str> = FitSide::ALL.iter().map(|s| s.label()).collect();
    FeatureDialog::new("fit", "Fit", Icon::Fit)
        .selection("hole", "Hole / slot faces", &[SelectKind::Face], None)
        .optional()
        .tip("Bore, hole or slot walls (cylindrical or planar faces)")
        .selection("shaft", "Pin / shaft / tab faces", &[SelectKind::Face], None)
        .optional()
        .choice("preset", "Fit", &labels)
        .quantity("gap", "Gap per side", QuantityKind::Length, "0.15 mm")
        .choice("side", "Clearance goes to", &sides)
        .text("preset_ctx", "", "")
        .info("info", "", "")
}

fn preset_of(d: &FeatureDialog) -> FitPreset {
    let all = presets();
    all[choice(d, "preset").min(all.len() - 1)]
}

fn text_of(d: &FeatureDialog, key: &str) -> String {
    match d.field(key).map(|f| &f.kind) {
        Some(FieldKind::Text(s)) | Some(FieldKind::Info { text: s, .. }) => s.clone(),
        _ => String::new(),
    }
}

fn set_text(d: &mut FeatureDialog, key: &str, v: &str) {
    match d.field_mut(key).map(|f| &mut f.kind) {
        Some(FieldKind::Text(s)) | Some(FieldKind::Info { text: s, .. }) => *s = v.to_string(),
        _ => {}
    }
}

/// Fill the gap from the calibration when the preset changes.
pub fn refresh(d: &mut FeatureDialog) {
    let p = preset_of(d);
    let key = p.keyword();
    if text_of(d, "preset_ctx") != key {
        if !text_of(d, "preset_ctx").is_empty()
            && let Some(g) = crate::parts_ui::calibration::get().gap(p)
        {
            set_expr(d, "gap", &Expr::new(format!("{g} mm")));
        }
        set_text(d, "preset_ctx", &key);
    }
    set_visible(d, "preset_ctx", false);
    set_visible(d, "gap", !p.is_iso());
}

/// Model-aware read-out: what each side gets.
pub fn refresh_with(d: &mut FeatureDialog, r: &FieldRefs, ctx: &ConvCtx) {
    let f = FitFeature { hole_faces: faces(refs(r, "hole")), shaft_faces: faces(refs(r, "shaft")), preset: preset_of(d), ..FitFeature::default() };
    if f.hole_faces.is_empty() && f.shaft_faces.is_empty() {
        set_text(d, "info", "Select the hole faces and/or the shaft faces (drawn at the same nominal size)");
        return;
    }
    let gap = d.value("gap").unwrap_or(0.0);
    let side = FitSide::ALL[choice(d, "side").min(2)];
    let nominal = nominal_diameter(ctx.state, &f);
    let info = match cad_parts::fit::removals(f.preset, gap, side, nominal) {
        Ok((h, s)) => {
            let mut t = format!("Per side: hole grows {h:+.4} mm, shaft grows {:+.4} mm (cylinders: Ø changes by twice that)", -s);
            if let (Some(n), FitPreset::Iso(iso)) = (nominal, f.preset)
                && let Some(l) = cad_parts::fit::limits(iso, n)
            {
                let (lo, hi) = l.clearance_range();
                t.push_str(&format!("\nØ{n:.3} {}: hole {:+.3}/{:+.3}, shaft {:+.3}/{:+.3}, clearance {lo:+.3} … {hi:+.3} mm", iso.keyword(), l.hole.0, l.hole.1, l.shaft.0, l.shaft.1));
            }
            t
        }
        Err(e) => e,
    };
    set_text(d, "info", &info);
}

pub fn build(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let mut d = dialog();
    let mut refs = FieldRefs::new();
    let all = presets();
    match prefill {
        Some(FeatureKind::Fit(f)) => {
            refs.insert("hole".into(), f.hole_faces.iter().map(|x| Selection::Face(*x)).collect());
            refs.insert("shaft".into(), f.shaft_faces.iter().map(|x| Selection::Face(*x)).collect());
            set_choice(&mut d, "preset", all.iter().position(|p| *p == f.preset).unwrap_or(0));
            set_expr(&mut d, "gap", &f.gap);
            set_choice(&mut d, "side", FitSide::ALL.iter().position(|s| *s == f.side).unwrap_or(0));
            set_text(&mut d, "preset_ctx", &f.preset.keyword());
        }
        _ => {
            let snug = all.iter().position(|p| *p == FitPreset::Snug).unwrap_or(0);
            set_choice(&mut d, "preset", snug);
            let g = crate::parts_ui::calibration::get().snug;
            set_expr(&mut d, "gap", &Expr::new(format!("{g} mm")));
            set_text(&mut d, "preset_ctx", &FitPreset::Snug.keyword());
            refs.insert("hole".into(), pre_filter(pre, |s| matches!(s, Selection::Face(_))));
        }
    }
    Built { dialog: d, refs }
}

pub fn to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let f = FitFeature {
        hole_faces: faces(refs(r, "hole")),
        shaft_faces: faces(refs(r, "shaft")),
        preset: preset_of(d),
        gap: expr(d, "gap")?,
        side: FitSide::ALL[choice(d, "side").min(2)],
    };
    if f.hole_faces.is_empty() && f.shaft_faces.is_empty() {
        return Err("select the hole faces and/or the shaft faces".into());
    }
    Ok(FeatureKind::Fit(f))
}
