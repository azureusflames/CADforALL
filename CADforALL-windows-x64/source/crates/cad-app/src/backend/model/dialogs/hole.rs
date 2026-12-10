//! Hole dialog: locations (sketch points / circles and clicked points on a
//! planar face), type, standard, size, fit, screw head, thread, end
//! condition; table-derived dimensions are shown read-only and can be
//! overridden.

use super::fields::*;
use super::hole_refresh::{fmt_mm, parse_points};
use super::Built;
use crate::icons::Icon;
use crate::scene::pick_result::SelectKind;
use crate::ui::widgets::dialog::{FeatureDialog, FieldKind, QuantityKind};
use cad_mech::hole::{FitClass, HolePurpose, HoleType, ScrewHead};
use cad_mech::thread::sizes;
use cad_model::feature::{HoleEnd, HoleFeature, HoleLocation, ThreadMode, ThreadStandard};
use cad_model::regen::features::hole::face_point_coords;
use cad_model::{Expr, FeatureKind, Selection};

pub const STANDARDS: [ThreadStandard; 4] = [ThreadStandard::MetricCoarse, ThreadStandard::MetricFine, ThreadStandard::Unc, ThreadStandard::Unf];
pub const THREAD_MODES: &[&str] = &["Cosmetic (annotation)", "Modeled (real thread)"];
/// Override quantity fields: (key, kind, default).
pub const OVERRIDES: [(&str, &str, QuantityKind, &str); 8] = [
    ("diameter", "Hole Ø", QuantityKind::Length, "6.6 mm"),
    ("cbore_diameter", "Counterbore Ø", QuantityKind::Length, "11 mm"),
    ("cbore_depth", "Counterbore depth", QuantityKind::Length, "6.5 mm"),
    ("csink_diameter", "Countersink Ø", QuantityKind::Length, "12.4 mm"),
    ("csink_angle", "Countersink angle", QuantityKind::Angle, "90 deg"),
    ("cdrill_diameter", "Counterdrill Ø", QuantityKind::Length, "8 mm"),
    ("cdrill_depth", "Counterdrill depth", QuantityKind::Length, "3 mm"),
    ("cdrill_angle", "Counterdrill angle", QuantityKind::Angle, "118 deg"),
];

fn labels<T: Copy>(all: &[T], f: fn(T) -> &'static str) -> Vec<&'static str> {
    all.iter().map(|x| f(*x)).collect()
}

pub fn size_names(std: ThreadStandard) -> Vec<String> {
    sizes(std).into_iter().filter(|s| s.major <= 30.5).map(|s| s.name).collect()
}

pub fn dialog() -> FeatureDialog {
    use QuantityKind::{Angle as A, Length as L};
    let names = size_names(ThreadStandard::MetricCoarse);
    let names: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
    let mut d = FeatureDialog::new("hole", "Hole", Icon::Hole)
        .heading("h_place", "Placement")
        .selection("points", "Sketch points / circles", &[SelectKind::SketchEntity], None)
        .optional()
        .selection("face", "Planar face (click it to add points)", &[SelectKind::Face], Some(1))
        .optional()
        .text("face_points", "Points on the face (x, y; x, y …)", "")
        .info("place_info", "", "")
        .heading("h_spec", "Hole")
        .choice("hole_type", "Type", &labels(&HoleType::ALL, HoleType::label))
        .choice("purpose", "Purpose", &labels(&HolePurpose::ALL, HolePurpose::label))
        .choice("standard", "Standard", &labels(&STANDARDS, ThreadStandard::label))
        .choice("size", "Size", &names)
        .choice("fit", "Fit (ISO 273 / ASME B18.2.8)", &labels(&FitClass::ALL, FitClass::label))
        .choice("head", "Screw head", &labels(&ScrewHead::ALL, ScrewHead::label))
        .choice("thread_mode", "Thread", THREAD_MODES)
        .info("derived", "", "")
        .toggle("override", "Override table values", false);
    for (k, l, q, def) in OVERRIDES {
        d = d.quantity(k, l, q, def);
    }
    let all = size_names(ThreadStandard::MetricCoarse);
    let m6 = all.iter().position(|n| n == "M6").unwrap_or(0);
    d.set_options("size", all, m6);
    set_choice(&mut d, "fit", 1); // Normal
    d.choice("end", "End", &labels(&HoleEnd::ALL, HoleEnd::label))
        .quantity("depth", "Depth (full Ø)", L, "10 mm")
        .toggle("flat_bottom", "Flat bottom (no drill point)", false)
        .quantity("tip_angle", "Drill point angle", A, "118 deg")
        .toggle("tap_auto", "Automatic tap depth", true)
        .quantity("tap_depth", "Tap depth", L, "8 mm")
        .flip("flip", "Opposite direction")
        .selection("targets", "Parts to drill (empty = all touched)", &[SelectKind::Body], None)
        .optional()
}

fn set_text(d: &mut FeatureDialog, key: &str, v: &str) {
    if let Some(FieldKind::Text(s) | FieldKind::Info { text: s, .. }) = d.field_mut(key).map(|f| &mut f.kind) {
        *s = v.to_string();
    }
}

pub fn text(d: &FeatureDialog, key: &str) -> String {
    match d.field(key).map(|f| &f.kind) {
        Some(FieldKind::Text(s)) | Some(FieldKind::Info { text: s, .. }) => s.clone(),
        _ => String::new(),
    }
}

pub fn std_of(d: &FeatureDialog) -> ThreadStandard {
    STANDARDS[choice(d, "standard").min(STANDARDS.len() - 1)]
}

pub fn size_of(d: &FeatureDialog) -> String {
    match d.field("size").map(|f| &f.kind) {
        Some(FieldKind::Choice { options, selected }) => options.get(*selected).cloned().unwrap_or_default(),
        _ => String::new(),
    }
}

fn idx<T: PartialEq>(all: &[T], v: &T) -> usize {
    all.iter().position(|x| x == v).unwrap_or(0)
}

pub fn build(prefill: Option<&FeatureKind>, pre: &[Selection], ctx: &ConvCtx) -> Built {
    let mut d = dialog();
    let mut refs = FieldRefs::new();
    let h = match prefill {
        Some(FeatureKind::Hole(h)) => h.clone(),
        _ => HoleFeature::default(),
    };
    set_choice(&mut d, "hole_type", idx(&HoleType::ALL, &h.hole_type));
    set_choice(&mut d, "purpose", idx(&HolePurpose::ALL, &h.purpose));
    set_choice(&mut d, "standard", idx(&STANDARDS, &h.standard));
    let names = size_names(h.standard);
    let sel = names.iter().position(|n| n.eq_ignore_ascii_case(&h.size)).unwrap_or(0);
    d.set_options("size", names, sel);
    set_choice(&mut d, "fit", idx(&FitClass::ALL, &h.fit));
    set_choice(&mut d, "head", idx(&ScrewHead::ALL, &h.head));
    set_choice(&mut d, "thread_mode", usize::from(h.thread_mode == ThreadMode::Modeled));
    let overrides = [&h.diameter, &h.cbore_diameter, &h.cbore_depth, &h.csink_diameter, &h.csink_angle, &h.cdrill_diameter, &h.cdrill_depth, &h.cdrill_angle];
    if overrides.iter().any(|e| !e.as_str().trim().is_empty()) {
        set_flag(&mut d, "override", true);
        for ((k, ..), e) in OVERRIDES.iter().zip(overrides) {
            if !e.as_str().trim().is_empty() {
                set_expr(&mut d, k, e);
            }
        }
    }
    set_choice(&mut d, "end", idx(&HoleEnd::ALL, &h.end));
    set_expr(&mut d, "depth", &h.depth);
    set_flag(&mut d, "flat_bottom", h.flat_bottom);
    set_expr(&mut d, "tip_angle", &h.tip_angle);
    if !h.tap_depth.as_str().trim().is_empty() {
        set_flag(&mut d, "tap_auto", false);
        set_expr(&mut d, "tap_depth", &h.tap_depth);
    }
    set_flag(&mut d, "flip", h.flip);
    refs.insert("targets".into(), body_sels(&h.targets));
    if prefill.is_some() {
        let mut pts = Vec::new();
        let mut face = None;
        let mut texts = Vec::new();
        for l in &h.locations {
            match l {
                HoleLocation::SketchPoint(r) => pts.push(Selection::SketchEntity(*r)),
                HoleLocation::FacePoint { face: f, x, y } => {
                    face.get_or_insert(*f);
                    texts.push(format!("{}, {}", x.as_str(), y.as_str()));
                }
            }
        }
        refs.insert("points".into(), pts);
        refs.insert("face".into(), face.map(Selection::Face).into_iter().collect());
        set_text(&mut d, "face_points", &texts.join("; "));
    } else {
        refs.insert("points".into(), pre_filter(pre, |s| matches!(s, Selection::SketchEntity(_))));
        let face = pre.iter().find_map(|s| if let Selection::Face(f) = s { Some(*f) } else { None });
        if let Some(f) = face {
            refs.insert("face".into(), vec![Selection::Face(f)]);
            // Start with one hole at the face centre.
            if let Some(c) = ctx.state.body(f.body).and_then(|b| cad_kernel::face_info(&b.solid, f.tag)).map(|i| i.centroid)
                && let Ok(p) = face_point_coords(ctx.state, &f, c)
            {
                set_text(&mut d, "face_points", &format!("{}, {}", fmt_mm(p.x), fmt_mm(p.y)));
            }
        }
    }
    Built { dialog: d, refs }
}

fn opt(d: &FeatureDialog, key: &str, on: bool) -> Result<Expr, String> {
    if on && d.field(key).is_some_and(|f| f.visible) { expr(d, key) } else { Ok(Expr::default()) }
}

pub fn to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let mut locations: Vec<HoleLocation> = refs(r, "points")
        .iter()
        .filter_map(|s| if let Selection::SketchEntity(e) = s { Some(HoleLocation::SketchPoint(*e)) } else { None })
        .collect();
    let pts = parse_points(&text(d, "face_points"))?;
    if !pts.is_empty() {
        let face = faces(refs(r, "face")).first().copied().ok_or("select the face the points lie on")?;
        locations.extend(pts.into_iter().map(|(x, y)| HoleLocation::FacePoint { face, x: Expr::new(x), y: Expr::new(y) }));
    }
    if locations.is_empty() {
        return Err("select sketch points, or click points on a planar face".into());
    }
    let ov = flag(d, "override");
    let tapped = HolePurpose::ALL[choice(d, "purpose").min(2)] == HolePurpose::Tapped;
    let end = HoleEnd::ALL[choice(d, "end").min(2)];
    let h = HoleFeature {
        locations,
        hole_type: HoleType::ALL[choice(d, "hole_type").min(3)],
        purpose: HolePurpose::ALL[choice(d, "purpose").min(2)],
        standard: std_of(d),
        size: size_of(d),
        fit: FitClass::ALL[choice(d, "fit").min(2)],
        head: ScrewHead::ALL[choice(d, "head").min(3)],
        diameter: opt(d, "diameter", ov || choice(d, "purpose") == 2)?,
        cbore_diameter: opt(d, "cbore_diameter", ov)?,
        cbore_depth: opt(d, "cbore_depth", ov)?,
        csink_diameter: opt(d, "csink_diameter", ov)?,
        csink_angle: opt(d, "csink_angle", ov)?,
        cdrill_diameter: opt(d, "cdrill_diameter", ov)?,
        cdrill_depth: opt(d, "cdrill_depth", ov)?,
        cdrill_angle: opt(d, "cdrill_angle", ov)?,
        end,
        depth: expr(d, "depth")?,
        flat_bottom: flag(d, "flat_bottom"),
        tip_angle: expr(d, "tip_angle")?,
        tap_depth: if tapped && !flag(d, "tap_auto") { expr(d, "tap_depth")? } else { Expr::default() },
        thread_mode: if choice(d, "thread_mode") == 1 { ThreadMode::Modeled } else { ThreadMode::Cosmetic },
        flip: flag(d, "flip"),
        targets: bodies(refs(r, "targets")),
    };
    Ok(FeatureKind::Hole(h))
}
