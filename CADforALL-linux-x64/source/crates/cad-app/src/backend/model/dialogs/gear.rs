//! Gear dialog: one dialog for every gear type. The Type dropdown comes
//! first; sections show only the fields that matter for that type, and the
//! derived diameters / key size update live as values change.

use super::fields::*;
#[cfg(test)]
pub use super::gear_refresh::refresh;
use super::Built;
use crate::icons::Icon;
use crate::scene::pick_result::SelectKind::*;
use crate::ui::widgets::dialog::{FeatureDialog, QuantityKind};
use cad_mech::gear::spline::{din5480_sizes, iso14_sizes};
use cad_mech::GearType;
use cad_model::feature::{GearFeature, GearHub, GearSize, Hand, KeyOverride, SplineDef, SplineKind, TipReliefDef};
use cad_model::{Expr, FeatureKind, PlaneRef, Selection};

const SIZE_MODES: &[&str] = &["Module (mm)", "Diametral pitch (1/in)"];
const HANDS: &[&str] = &["Right hand", "Left hand"];
const BORE_SHAPES: &[&str] = &["Round (optional keyway / D-flat)", "ISO 14 straight-sided spline", "DIN 5480 involute spline"];
const RELIEF_SHAPES: &[&str] = &["Linear", "Parabolic"];
pub(super) const CUSTOM: &str = "Custom…";

pub(super) fn spline_names(kind: usize) -> Vec<String> {
    let mut v: Vec<String> = if kind == 2 { din5480_sizes() } else { iso14_sizes() }.into_iter().map(|x| x.0).collect();
    v.push(CUSTOM.into());
    v
}

fn type_labels() -> Vec<&'static str> {
    GearType::ALL.iter().map(|t| t.label()).collect()
}

pub fn dialog() -> FeatureDialog {
    use QuantityKind::{Angle as A, Count as C, Length as L, Scalar as S};
    let d = FeatureDialog::new("gear", "Gear", Icon::Gear)
        .choice("type", "Type", &type_labels())
        .text("prev_type", "", "Spur")
        .heading("h_teeth", "Teeth")
        .quantity("teeth", "Number of teeth", C, "24")
        .choice("size_mode", "Tooth size", SIZE_MODES)
        .quantity("module", "Module", L, "2 mm")
        .tip("Pitch diameter / teeth. Normal module for helical gears, axial module for worms.")
        .quantity("dp", "Diametral pitch", S, "12")
        .tip("Teeth per inch of pitch diameter (module = 25.4 / DP)")
        .quantity("pressure_angle", "Pressure angle (tooth shape)", A, "20 deg")
        .quantity("helix_angle", "Helix angle", A, "20 deg")
        .quantity("spiral_angle", "Spiral angle (0 = straight bevel)", A, "0 deg")
        .choice("hand", "Hand", HANDS)
        .quantity("starts", "Thread starts", C, "1")
        .quantity("worm_diameter", "Worm pitch diameter (0 = 10 × module)", L, "0 mm")
        .quantity("mate_teeth", "Mating gear teeth (0 = same, 45°)", S, "0")
        .quantity("profile_shift", "Profile shift x", S, "0")
        .tip("Positive values thicken the tooth root and avoid undercut on small gears")
        .quantity("backlash", "Backlash", L, "0 mm")
        .quantity("addendum", "Addendum (tooth length above pitch) × module", S, "1")
        .quantity("dedendum", "Dedendum (tooth depth below pitch) × module", S, "1.25")
        .quantity("root_fillet", "Root fillet radius × module", S, "0.38")
        .toggle("tip_relief", "Tip relief", false)
        .quantity("relief_amount", "Relief at the tip", L, "0.02 mm")
        .quantity("relief_start", "Relief start diameter (0 = outside Ø − 1.2 × module)", L, "0 mm")
        .choice("relief_shape", "Relief shape", RELIEF_SHAPES)
        .heading("h_size", "Size")
        .quantity("face_width", "Face width / thickness", L, "10 mm")
        .quantity("rim_diameter", "Ring outer diameter (0 = auto)", L, "0 mm")
        .quantity("rack_height", "Rack base height (0 = 2 × module)", L, "0 mm")
        .info("derived", "Derived", "")
        .heading("h_bore", "Bore")
        .choice("bore_shape", "Bore shape", BORE_SHAPES)
        .choice("spline_size", "Spline size", &[])
        .text("spline_ctx", "", "")
        .quantity("sp_count", "Number of splines", C, "6")
        .quantity("sp_minor", "Minor diameter", L, "23 mm")
        .quantity("sp_major", "Major diameter", L, "26 mm")
        .quantity("sp_width", "Spline width", L, "6 mm")
        .quantity("sp_module", "Spline module", L, "1.25 mm")
        .quantity("sp_teeth", "Spline teeth", C, "18")
        .quantity("sp_ref", "Reference diameter d_B", L, "25 mm")
        .quantity("bore", "Bore diameter (0 = none)", L, "8 mm")
        .toggle("keyed", "Keyed (keyway)", true)
        .toggle("key_auto", "Key size from DIN 6885", true)
        .quantity("key_width", "Key width", L, "2 mm")
        .quantity("key_depth", "Keyway depth (into the hub)", L, "1 mm")
        .info("key_info", "", "")
        .toggle("dflat", "D-flat", false)
        .quantity("flat", "Flat distance from centre", L, "3 mm")
        .heading("h_hub", "Hub")
        .toggle("hub", "Hub on the back side", false)
        .quantity("hub_d", "Hub diameter", L, "20 mm")
        .quantity("hub_l", "Hub length", L, "8 mm")
        .heading("h_place", "Placement")
        .selection("plane", "Plane or planar face (empty = Top)", &[Plane, Face], Some(1))
        .optional()
        .quantity("offset", "Offset along the normal", L, "0 mm")
        .quantity("pos_x", "Position X (in the plane)", L, "0 mm")
        .quantity("pos_y", "Position Y (in the plane)", L, "0 mm")
        .quantity("rotation", "Rotation about the axis", A, "0 deg")
        .heading("h_op", "Operation");
    with_targets(with_op(d))
}

pub(super) fn type_of(d: &FeatureDialog) -> GearType {
    GearType::ALL[choice(d, "type").min(GearType::ALL.len() - 1)]
}

pub(super) fn set_qty(d: &mut FeatureDialog, key: &str, s: &str) {
    set_expr(d, key, &Expr::new(s));
}

pub fn build(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let mut d = dialog();
    let mut refs = FieldRefs::new();
    if let Some(FeatureKind::Gear(g)) = prefill {
        fill(&mut d, &mut refs, g);
    } else {
        refs.insert("plane".into(), pre_filter(pre, |s| matches!(s, Selection::Plane(_) | Selection::Face(_))).into_iter().take(1).collect());
    }
    Built { dialog: d, refs }
}

fn fill(d: &mut FeatureDialog, refs: &mut FieldRefs, g: &GearFeature) {
    let ti = GearType::ALL.iter().position(|t| *t == g.gear_type).unwrap_or(0);
    set_choice(d, "type", ti);
    set_text(d, "prev_type", g.gear_type.label());
    let q = |d: &mut FeatureDialog, k: &str, e: &Expr| set_qty(d, k, e.as_str());
    q(d, "teeth", &g.teeth);
    match &g.size {
        GearSize::Module(m) => q(d, "module", m),
        GearSize::DiametralPitch(p) => {
            set_choice(d, "size_mode", 1);
            q(d, "dp", p);
        }
    }
    for (k, e) in [
        ("pressure_angle", &g.pressure_angle),
        ("helix_angle", &g.helix_angle),
        ("starts", &g.starts),
        ("worm_diameter", &g.worm_diameter),
        ("mate_teeth", &g.mate_teeth),
        ("profile_shift", &g.profile_shift),
        ("backlash", &g.backlash),
        ("addendum", &g.addendum),
        ("dedendum", &g.dedendum),
        ("root_fillet", &g.root_fillet),
        ("face_width", &g.face_width),
        ("rim_diameter", &g.rim_diameter),
        ("rack_height", &g.rack_height),
        ("bore", &g.bore),
        ("offset", &g.offset),
        ("pos_x", &g.position[0]),
        ("pos_y", &g.position[1]),
        ("rotation", &g.rotation),
    ] {
        q(d, k, e);
    }
    set_choice(d, "hand", usize::from(g.hand == Hand::Left));
    set_flag(d, "keyed", g.keyed);
    if let Some(k) = &g.key {
        set_flag(d, "key_auto", false);
        q(d, "key_width", &k.width);
        q(d, "key_depth", &k.depth);
    }
    if let Some(f) = &g.flat {
        set_flag(d, "dflat", true);
        q(d, "flat", f);
    }
    if let Some(sp) = &g.spline {
        let kind = if sp.kind == SplineKind::Involute { 2 } else { 1 };
        set_choice(d, "bore_shape", kind);
        let names = spline_names(kind);
        let sel = names.iter().position(|n| n == &sp.size).unwrap_or(names.len() - 1);
        d.set_options("spline_size", names, sel);
        set_text(d, "spline_ctx", kind.to_string());
        for (k, e) in [("sp_count", &sp.count), ("sp_minor", &sp.minor), ("sp_major", &sp.major), ("sp_width", &sp.width), ("sp_module", &sp.module), ("sp_teeth", &sp.teeth), ("sp_ref", &sp.ref_diameter)] {
            q(d, k, e);
        }
    }
    if let Some(t) = &g.tip_relief {
        set_flag(d, "tip_relief", true);
        q(d, "relief_amount", &t.amount);
        if !t.start_diameter.as_str().trim().is_empty() {
            q(d, "relief_start", &t.start_diameter);
        }
        set_choice(d, "relief_shape", usize::from(t.parabolic));
    }
    q(d, "spiral_angle", &g.spiral_angle);
    if let Some(h) = &g.hub {
        set_flag(d, "hub", true);
        q(d, "hub_d", &h.diameter);
        q(d, "hub_l", &h.length);
    }
    if g.plane != PlaneRef::Top {
        refs.insert("plane".into(), vec![plane_sel(&g.plane)]);
    }
    set_choice(d, "op", op_index(g.op.kind));
    refs.insert("targets".into(), body_sels(&g.op.targets));
}

fn spline_def(d: &FeatureDialog, t: GearType) -> Result<Option<SplineDef>, String> {
    let shape = choice(d, "bore_shape");
    if !t.has_bore() || shape == 0 {
        return Ok(None);
    }
    let e = |k| expr(d, k);
    let size = choice_text(d, "spline_size").filter(|s| s != CUSTOM).unwrap_or_default();
    Ok(Some(SplineDef {
        kind: if shape == 2 { SplineKind::Involute } else { SplineKind::Straight },
        size,
        count: e("sp_count")?,
        minor: e("sp_minor")?,
        major: e("sp_major")?,
        width: e("sp_width")?,
        module: e("sp_module")?,
        teeth: e("sp_teeth")?,
        ref_diameter: e("sp_ref")?,
    }))
}

pub fn to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let e = |k| expr(d, k);
    let t = type_of(d);
    let defaults = GearFeature::default();
    let size = if choice(d, "size_mode") == 1 { GearSize::DiametralPitch(e("dp")?) } else { GearSize::Module(e("module")?) };
    let keyed = t.has_bore() && flag(d, "keyed");
    let g = GearFeature {
        gear_type: t,
        teeth: if t == GearType::Worm { defaults.teeth.clone() } else { e("teeth")? },
        size,
        pressure_angle: e("pressure_angle")?,
        helix_angle: e("helix_angle")?,
        hand: if choice(d, "hand") == 1 { Hand::Left } else { Hand::Right },
        profile_shift: e("profile_shift")?,
        addendum: e("addendum")?,
        dedendum: e("dedendum")?,
        root_fillet: e("root_fillet")?,
        backlash: e("backlash")?,
        face_width: e("face_width")?,
        bore: if t.has_bore() { e("bore")? } else { Expr::new("0 mm") },
        keyed,
        key: (keyed && !flag(d, "key_auto")).then(|| Ok::<_, String>(KeyOverride { width: e("key_width")?, depth: e("key_depth")? })).transpose()?,
        flat: (t.has_bore() && flag(d, "dflat")).then(|| e("flat")).transpose()?,
        hub: (t.has_bore() && flag(d, "hub")).then(|| Ok::<_, String>(GearHub { diameter: e("hub_d")?, length: e("hub_l")? })).transpose()?,
        spline: spline_def(d, t)?,
        tip_relief: (flag(d, "tip_relief") && !matches!(t, GearType::Rack | GearType::Internal | GearType::Worm | GearType::WormWheel))
            .then(|| {
                let start = if d.value("relief_start").is_some_and(|v| v > 0.0) { e("relief_start")? } else { Expr::default() };
                Ok::<_, String>(TipReliefDef { amount: e("relief_amount")?, start_diameter: start, parabolic: choice(d, "relief_shape") == 1 })
            })
            .transpose()?,
        spiral_angle: e("spiral_angle")?,
        rim_diameter: e("rim_diameter")?,
        rack_height: e("rack_height")?,
        mate_teeth: e("mate_teeth")?,
        starts: e("starts")?,
        worm_diameter: e("worm_diameter")?,
        plane: plane(refs(r, "plane")).unwrap_or(PlaneRef::Top),
        offset: e("offset")?,
        position: [e("pos_x")?, e("pos_y")?],
        rotation: e("rotation")?,
        op: read_op(d, r),
    };
    Ok(FeatureKind::Gear(Box::new(g)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::model::dialogs::gear_refresh::refresh;

    #[test]
    fn default_dialog_is_the_default_gear() {
        let mut d = dialog();
        refresh(&mut d);
        assert!(d.is_valid());
        let derived = text(&d, "derived");
        assert!(derived.contains("Pitch Ø 48.000 mm"), "{derived}");
        assert!(derived.contains("Outside Ø 52.000 mm"), "{derived}");
        assert!(!d.field("helix_angle").unwrap().visible);
        set_choice(&mut d, "type", 1);
        refresh(&mut d);
        assert!(d.field("helix_angle").unwrap().visible);
        set_choice(&mut d, "type", 6);
        refresh(&mut d);
        assert_eq!(text(&d, "face_width"), "30 mm");
        assert!(!d.field("teeth").unwrap().visible);
    }
}
