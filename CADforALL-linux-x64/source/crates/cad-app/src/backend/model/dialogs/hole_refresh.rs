//! Hole dialog: visibility rules, the size list per standard, derived
//! (table) dimensions, and the face-point text list.

use super::fields::*;
use super::hole::{size_names, size_of, std_of, text, OVERRIDES};
use crate::ui::widgets::dialog::{FeatureDialog, FieldKind};
use cad_mech::hole::{fmt_len, resolve, HolePurpose, HoleSpec, HoleType, ScrewHead, FitClass};
use cad_model::feature::HoleEnd;
use cad_model::Expr;

/// "12.5 mm" style coordinate text.
pub fn fmt_mm(v: f64) -> String {
    format!("{} mm", fmt_len(v))
}

/// Parse "x, y; x, y" into expression pairs (empty text = no points).
pub fn parse_points(s: &str) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for (i, p) in s.split([';', '\n']).map(str::trim).filter(|p| !p.is_empty()).enumerate() {
        let parts: Vec<&str> = p.split(',').map(str::trim).collect();
        match parts.as_slice() {
            [x, y] if !x.is_empty() && !y.is_empty() => out.push((x.to_string(), y.to_string())),
            _ => return Err(format!("face point {}: write \"x, y\" (points separated by ';')", i + 1)),
        }
    }
    Ok(out)
}

/// Append a point to the face-point list.
pub fn push_point(d: &mut FeatureDialog, x: f64, y: f64) {
    let mut t = text(d, "face_points").trim().trim_end_matches(';').to_string();
    if !t.is_empty() {
        t.push_str("; ");
    }
    t.push_str(&format!("{}, {}", fmt_mm(x), fmt_mm(y)));
    if let Some(FieldKind::Text(s)) = d.field_mut("face_points").map(|f| &mut f.kind) {
        *s = t;
    }
}

fn set_info(d: &mut FeatureDialog, key: &str, v: String) {
    if let Some(FieldKind::Info { text, .. }) = d.field_mut(key).map(|f| &mut f.kind) {
        *text = v;
    }
}

fn spec(d: &FeatureDialog, with_overrides: bool) -> HoleSpec {
    let v = |k: &str| if with_overrides { d.value(k) } else { None };
    HoleSpec {
        hole_type: HoleType::ALL[choice(d, "hole_type").min(3)],
        purpose: HolePurpose::ALL[choice(d, "purpose").min(2)],
        standard: std_of(d),
        size: size_of(d),
        fit: FitClass::ALL[choice(d, "fit").min(2)],
        head: ScrewHead::ALL[choice(d, "head").min(3)],
        diameter: if with_overrides || choice(d, "purpose") == 2 { d.value("diameter") } else { None },
        cbore_diameter: v("cbore_diameter"),
        cbore_depth: v("cbore_depth"),
        csink_diameter: v("csink_diameter"),
        csink_angle: v("csink_angle"),
        cdrill_diameter: v("cdrill_diameter"),
        cdrill_depth: v("cdrill_depth"),
        cdrill_angle: v("cdrill_angle"),
    }
}

/// Visibility, size list and derived values (no model access needed).
pub fn refresh(d: &mut FeatureDialog) {
    // Size list follows the standard (keep the selection by name).
    let names = size_names(std_of(d));
    let cur = size_of(d);
    let have: Vec<String> = match d.field("size").map(|f| &f.kind) {
        Some(FieldKind::Choice { options, .. }) => options.clone(),
        _ => Vec::new(),
    };
    if have != names {
        let sel = names.iter().position(|n| *n == cur).or_else(|| names.iter().position(|n| n == "M6" || n == "1/4-20")).unwrap_or(0);
        d.set_options("size", names, sel);
    }
    let t = HoleType::ALL[choice(d, "hole_type").min(3)];
    let purpose = HolePurpose::ALL[choice(d, "purpose").min(2)];
    let ov = flag(d, "override");
    let custom = purpose == HolePurpose::Custom;
    let end = HoleEnd::ALL[choice(d, "end").min(2)];
    let blind = end == HoleEnd::Blind;
    let tapped = purpose == HolePurpose::Tapped;
    for (k, v) in [
        ("standard", !custom),
        ("size", !custom),
        ("fit", purpose == HolePurpose::Clearance),
        ("head", purpose == HolePurpose::Clearance && matches!(t, HoleType::Counterbore | HoleType::Countersink)),
        ("thread_mode", tapped),
        ("override", !custom || t != HoleType::Simple),
        ("diameter", ov || custom),
        ("cbore_diameter", ov && t == HoleType::Counterbore),
        ("cbore_depth", ov && t == HoleType::Counterbore),
        ("csink_diameter", ov && t == HoleType::Countersink),
        ("csink_angle", ov && t == HoleType::Countersink),
        ("cdrill_diameter", ov && t == HoleType::Counterdrill),
        ("cdrill_depth", ov && t == HoleType::Counterdrill),
        ("cdrill_angle", ov && t == HoleType::Counterdrill),
        ("depth", blind),
        ("flat_bottom", blind),
        ("tip_angle", blind && !flag(d, "flat_bottom")),
        ("tap_auto", tapped),
        ("tap_depth", tapped && !flag(d, "tap_auto")),
    ] {
        set_visible(d, k, v);
    }
    // Without overrides the override fields mirror the table values, so
    // switching overrides on starts from them.
    let table = resolve(&spec(d, false));
    if !ov && let Ok(dims) = &table {
        let vals = [
            Some(dims.diameter),
            dims.cbore.map(|c| c.diameter),
            dims.cbore.map(|c| c.depth),
            dims.csink.map(|c| c.diameter),
            dims.csink.map(|c| c.angle.to_degrees()),
            dims.cdrill.map(|c| c.diameter),
            dims.cdrill.map(|c| c.depth),
            dims.cdrill.map(|c| c.angle.to_degrees()),
        ];
        for ((k, ..), v) in OVERRIDES.iter().zip(vals) {
            if let Some(v) = v
                && !(custom && *k == "diameter")
            {
                let e = if k.ends_with("angle") { format!("{} deg", fmt_len(v)) } else { fmt_mm(v) };
                set_expr(d, k, &Expr::new(e));
            }
        }
    }
    let info = match resolve(&spec(d, ov)) {
        Ok(x) => {
            let mut s = format!("Hole Ø{}", fmt_len(x.diameter));
            if let Some(c) = x.cbore.filter(|_| t == HoleType::Counterbore) {
                s += &format!(" · counterbore Ø{} × {}", fmt_len(c.diameter), fmt_len(c.depth));
            }
            if let Some(c) = x.csink.filter(|_| t == HoleType::Countersink) {
                s += &format!(" · countersink Ø{} × {}°", fmt_len(c.diameter), fmt_len(c.angle.to_degrees()));
            }
            if let Some(c) = x.cdrill.filter(|_| t == HoleType::Counterdrill) {
                s += &format!(" · counterdrill Ø{} × {} ({}°)", fmt_len(c.diameter), fmt_len(c.depth), fmt_len(c.angle.to_degrees()));
            }
            if tapped && let Some(th) = &x.thread {
                s += &format!(" · thread {} (pitch {})", th.name, fmt_len(th.pitch));
            }
            s + " (mm)"
        }
        Err(e) => e.to_string(),
    };
    set_info(d, "derived", info);
    let n = parse_points(&text(d, "face_points")).map(|p| p.len()).unwrap_or(0);
    set_info(d, "place_info", format!("{n} point(s) on the face. Click the face in the viewport to add holes; edit the list to move them."));
    refresh_targets_always(d);
}

fn refresh_targets_always(d: &mut FeatureDialog) {
    set_visible(d, "targets", true);
}
