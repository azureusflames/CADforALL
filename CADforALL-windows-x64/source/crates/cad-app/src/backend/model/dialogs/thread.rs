//! Thread dialog: pick a cylindrical face (shaft or hole); the size list
//! is filtered to sizes that fit that face, the closest one preselected.

use super::fields::*;
use super::Built;
use crate::icons::Icon;
use crate::scene::pick_result::SelectKind;
use crate::ui::widgets::dialog::{FeatureDialog, FieldKind, QuantityKind};
use cad_mech::thread::{sizes, ThreadSize};
use cad_model::feature::{Hand, ThreadFeature, ThreadLength, ThreadMode, ThreadProfile, ThreadStandard};
use cad_model::regen::features::thread::thread_face;
use cad_model::{Expr, FeatureKind, Selection};

const LENGTHS: &[&str] = &["Full face length", "Blind (value)"];
const DIRECTIONS: &[&str] = &["Automatic (hole = internal)", "External", "Internal"];
const HANDS: &[&str] = &["Right hand", "Left hand"];
const MODES: &[&str] = &["Modeled (real geometry)", "Cosmetic (annotation only)"];

fn std_labels() -> Vec<&'static str> {
    ThreadStandard::ALL.iter().map(|s| s.label()).collect()
}

fn profile_labels() -> Vec<&'static str> {
    ThreadProfile::ALL.iter().map(|p| p.label()).collect()
}

pub fn dialog() -> FeatureDialog {
    use QuantityKind::{Angle as A, Count as C, Length as L};
    let d = FeatureDialog::new("thread", "Thread", Icon::Thread)
        .selection("face", "Cylindrical face (shaft or hole)", &[SelectKind::Face], Some(1))
        .choice("standard", "Standard", &std_labels())
        .choice("size", "Size", &["(select a face)"])
        .text("size_ctx", "", "")
        .quantity("pitch", "Pitch", L, "1 mm")
        .choice("profile", "Profile", &profile_labels())
        .quantity("angle", "Flank angle (included)", A, "60 deg")
        .quantity("depth", "Thread depth", L, "0.6 mm")
        .info("info", "", "")
        .choice("length_mode", "Length", LENGTHS)
        .quantity("length", "Thread length", L, "10 mm")
        .choice("direction", "Internal / external", DIRECTIONS)
        .choice("hand", "Hand", HANDS)
        .quantity("starts", "Starts", C, "1")
        .choice("mode", "Representation", MODES)
        .toggle("flip", "Start at the other end", false)
        .toggle("chamfer", "Chamfer free ends (45°)", false)
        .toggle("runout_auto", "Automatic run-out where the thread ends inside (1.5 × pitch)", true)
        .quantity("runout", "Run-out length (0 = abrupt end)", L, "0 mm");
    d
}

fn std_of(d: &FeatureDialog) -> ThreadStandard {
    ThreadStandard::ALL[choice(d, "standard").min(ThreadStandard::ALL.len() - 1)]
}

fn options(d: &FeatureDialog, key: &str) -> Vec<String> {
    match d.field(key).map(|f| &f.kind) {
        Some(FieldKind::Choice { options, .. }) => options.clone(),
        _ => Vec::new(),
    }
}

fn text(d: &FeatureDialog, key: &str) -> String {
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

pub fn build(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let mut d = dialog();
    let mut refs = FieldRefs::new();
    if let Some(FeatureKind::Thread(t)) = prefill {
        if let Some(f) = t.face {
            refs.insert("face".into(), vec![Selection::Face(f)]);
        }
        set_choice(&mut d, "standard", ThreadStandard::ALL.iter().position(|s| *s == t.standard).unwrap_or(0));
        if !t.size.is_empty() {
            d.set_options("size", vec![t.size.clone()], 0);
        }
        if !t.pitch.as_str().trim().is_empty() {
            set_expr(&mut d, "pitch", &t.pitch);
        }
        set_choice(&mut d, "profile", ThreadProfile::ALL.iter().position(|p| *p == t.profile).unwrap_or(0));
        set_expr(&mut d, "angle", &t.angle);
        if !t.depth.as_str().trim().is_empty() {
            set_expr(&mut d, "depth", &t.depth);
        }
        if let ThreadLength::Blind(l) = &t.length {
            set_choice(&mut d, "length_mode", 1);
            set_expr(&mut d, "length", l);
        }
        set_choice(&mut d, "direction", match t.internal {
            None => 0,
            Some(false) => 1,
            Some(true) => 2,
        });
        set_choice(&mut d, "hand", usize::from(t.hand == Hand::Left));
        set_expr(&mut d, "starts", &t.starts);
        set_choice(&mut d, "mode", usize::from(t.mode == ThreadMode::Cosmetic));
        set_flag(&mut d, "flip", t.flip);
        set_flag(&mut d, "chamfer", t.chamfer);
        if !t.runout.as_str().trim().is_empty() {
            set_flag(&mut d, "runout_auto", false);
            set_expr(&mut d, "runout", &t.runout);
        }
        // Keep the stored size when the list is rebuilt for the same face.
        set_text(&mut d, "size_ctx", "prefill");
    } else {
        refs.insert("face".into(), pre_filter(pre, |s| matches!(s, Selection::Face(_))).into_iter().take(1).collect());
    }
    Built { dialog: d, refs }
}

/// Visibility rules (no model access).
pub fn refresh(d: &mut FeatureDialog) {
    let custom = std_of(d) == ThreadStandard::Custom;
    let custom_profile = choice(d, "profile") == ThreadProfile::ALL.len() - 1;
    for (k, v) in [
        ("size_ctx", false),
        ("size", !custom),
        ("pitch", custom),
        ("profile", custom),
        ("angle", custom && custom_profile),
        ("depth", custom && custom_profile),
        ("length", choice(d, "length_mode") == 1),
        ("runout", !flag(d, "runout_auto")),
    ] {
        set_visible(d, k, v);
    }
}

/// Model-aware refresh: rebuild the size list for the selected face and
/// standard (closest size first selected), and describe the result.
pub fn refresh_with(d: &mut FeatureDialog, r: &FieldRefs, ctx: &ConvCtx) {
    let face = faces(refs(r, "face")).first().copied();
    let Some(face) = face else {
        set_text(d, "info", "Select the cylindrical face of a shaft or a hole");
        return;
    };
    let tf = match thread_face(ctx.state, &face) {
        Ok(t) => t,
        Err(e) => {
            set_text(d, "info", &e.to_string());
            return;
        }
    };
    let internal = match choice(d, "direction") {
        1 => false,
        2 => true,
        _ => tf.hole,
    };
    let dia = 2.0 * tf.radius;
    let std = std_of(d);
    let key = format!("{:?}|{dia:.4}|{internal}", std);
    let ctx_now = text(d, "size_ctx");
    if std != ThreadStandard::Custom && ctx_now != key {
        let fit = |s: &ThreadSize| if internal { s.minor_internal() } else { s.major };
        let mut all = sizes(std);
        // Sizes within ±25% of the face, closest first.
        all.retain(|s| (fit(s) - dia).abs() <= 0.25 * dia.max(1.0));
        all.sort_by(|a, b| (fit(a) - dia).abs().total_cmp(&(fit(b) - dia).abs()));
        let mut names: Vec<String> = all.iter().map(|s| s.name.clone()).collect();
        if names.is_empty() {
            names = sizes(std).iter().map(|s| s.name.clone()).collect();
        }
        let keep = if ctx_now == "prefill" { options(d, "size").first().cloned() } else { None };
        let sel = keep.as_ref().and_then(|k| names.iter().position(|n| n == k)).unwrap_or(0);
        d.set_options("size", names, sel);
        set_text(d, "size_ctx", &key);
    }
    let sel = options(d, "size").get(choice(d, "size")).cloned().unwrap_or_default();
    let what = if internal { "Internal" } else { "External" };
    let info = match sizes(std).into_iter().find(|s| s.name == sel) {
        Some(s) => format!("{what} {} · pitch {:.3} mm · face Ø{dia:.2} mm (nominal {} Ø{:.2})", s.name, s.pitch, if internal { "tap drill" } else { "major" }, if internal { s.minor_internal() } else { s.major }),
        None => format!("{what} thread · face Ø{dia:.2} mm"),
    };
    set_text(d, "info", &info);
}

pub fn to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let face = faces(refs(r, "face")).first().copied().ok_or("select a cylindrical face")?;
    let std = std_of(d);
    let size = if std == ThreadStandard::Custom {
        String::new()
    } else {
        options(d, "size").get(choice(d, "size")).cloned().filter(|s| !s.starts_with('(')).unwrap_or_default()
    };
    let t = ThreadFeature {
        face: Some(face),
        standard: std,
        size,
        pitch: if std == ThreadStandard::Custom { expr(d, "pitch")? } else { Expr::default() },
        profile: if std == ThreadStandard::Custom { ThreadProfile::ALL[choice(d, "profile").min(4)] } else { ThreadProfile::Iso60 },
        angle: expr(d, "angle")?,
        depth: expr(d, "depth")?,
        length: if choice(d, "length_mode") == 1 { ThreadLength::Blind(expr(d, "length")?) } else { ThreadLength::Full },
        internal: match choice(d, "direction") {
            1 => Some(false),
            2 => Some(true),
            _ => None,
        },
        hand: if choice(d, "hand") == 1 { Hand::Left } else { Hand::Right },
        starts: expr(d, "starts")?,
        mode: if choice(d, "mode") == 1 { ThreadMode::Cosmetic } else { ThreadMode::Modeled },
        flip: flag(d, "flip"),
        chamfer: flag(d, "chamfer"),
        runout: if flag(d, "runout_auto") { Expr::default() } else { expr(d, "runout")? },
    };
    Ok(FeatureKind::Thread(t))
}
