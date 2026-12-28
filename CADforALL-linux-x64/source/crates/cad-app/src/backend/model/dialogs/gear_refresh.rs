//! Gear dialog: live visibility rules and derived gear / keyway read-outs.

use super::fields::*;
use super::gear::{set_qty, spline_names, type_of, CUSTOM};
use crate::ui::widgets::dialog::FeatureDialog;
use cad_mech::gear::{din6885, GearDims};
use cad_mech::{Bore, GearSpec, GearType, Keyway};
use cad_model::feature::Hand;

pub fn refresh(d: &mut FeatureDialog) {
    let t = type_of(d);
    // Sensible worm length when switching to / from Worm.
    let prev = text(d, "prev_type");
    if prev != t.label() {
        let fw = text(d, "face_width");
        if t == GearType::Worm && fw.trim() == "10 mm" {
            set_qty(d, "face_width", "30 mm");
        } else if prev == GearType::Worm.label() && fw.trim() == "30 mm" {
            set_qty(d, "face_width", "10 mm");
        }
        set_text(d, "prev_type", t.label());
    }
    set_visible(d, "prev_type", false);
    set_visible(d, "spline_ctx", false);
    let shape = choice(d, "bore_shape");
    if shape > 0 && text(d, "spline_ctx") != shape.to_string() {
        d.set_options("spline_size", spline_names(shape), 0);
        set_text(d, "spline_ctx", shape.to_string());
    }
    let custom_spline = shape > 0 && choice_text(d, "spline_size").as_deref() == Some(CUSTOM);
    let worm = matches!(t, GearType::Worm | GearType::WormWheel);
    let dp = choice(d, "size_mode") == 1;
    let bore = t.has_bore();
    let has_hole = bore && shape == 0 && d.value("bore").is_some_and(|v| v > 0.0);
    let relief_supported = !matches!(t, GearType::Rack | GearType::Internal | GearType::Worm | GearType::WormWheel);
    let relief = flag(d, "tip_relief") && relief_supported;
    let keyed = has_hole && flag(d, "keyed");
    let hub = bore && flag(d, "hub");
    for (k, v) in [
        ("teeth", t != GearType::Worm),
        ("module", !dp),
        ("dp", dp),
        ("helix_angle", t.has_helix()),
        ("hand", t.has_helix() || worm),
        ("starts", worm),
        ("worm_diameter", worm),
        ("mate_teeth", t == GearType::Bevel),
        ("rim_diameter", t == GearType::Internal),
        ("rack_height", t == GearType::Rack),
        ("spiral_angle", t == GearType::Bevel),
        ("tip_relief", relief_supported),
        ("relief_amount", relief),
        ("relief_start", relief),
        ("relief_shape", relief),
        ("h_bore", bore),
        ("bore_shape", bore),
        ("spline_size", bore && shape > 0),
        ("sp_count", bore && custom_spline && shape == 1),
        ("sp_minor", bore && custom_spline && shape == 1),
        ("sp_major", bore && custom_spline && shape == 1),
        ("sp_width", bore && custom_spline && shape == 1),
        ("sp_module", bore && custom_spline && shape == 2),
        ("sp_teeth", bore && custom_spline && shape == 2),
        ("sp_ref", bore && custom_spline && shape == 2),
        ("bore", bore && shape == 0),
        ("keyed", has_hole),
        ("key_auto", keyed),
        ("key_width", keyed && !flag(d, "key_auto")),
        ("key_depth", keyed && !flag(d, "key_auto")),
        ("key_info", keyed),
        ("dflat", has_hole),
        ("flat", has_hole && flag(d, "dflat")),
        ("h_hub", bore),
        ("hub", bore),
        ("hub_d", hub),
        ("hub_l", hub),
    ] {
        set_visible(d, k, v);
    }
    let derived = derived_text(d).unwrap_or_else(|e| e);
    set_text(d, "derived", derived);
    let key = key_text(d);
    set_text(d, "key_info", key);
    refresh_targets(d);
}

/// Plain spec from the dialog's current values (for the live read-outs).
fn spec(d: &FeatureDialog) -> Option<GearSpec> {
    let v = |k: &str| d.value(k);
    let module = if choice(d, "size_mode") == 1 { 25.4 / v("dp")?.max(1e-9) } else { v("module")? };
    let bore_d = v("bore").unwrap_or(0.0).max(0.0);
    let keyway = if flag(d, "keyed") && bore_d > 0.0 {
        if flag(d, "key_auto") {
            din6885(bore_d).map(|k| Keyway { width: k.width, depth: k.hub_depth })
        } else {
            Some(Keyway { width: v("key_width")?, depth: v("key_depth")? })
        }
    } else {
        None
    };
    Some(GearSpec {
        kind: type_of(d),
        teeth: v("teeth").unwrap_or(24.0).round().max(0.0) as usize,
        module,
        pressure_angle: v("pressure_angle")?,
        helix_angle: v("helix_angle").unwrap_or(0.0),
        hand: if choice(d, "hand") == 1 { Hand::Left } else { Hand::Right },
        profile_shift: v("profile_shift").unwrap_or(0.0),
        addendum: v("addendum").unwrap_or(1.0),
        dedendum: v("dedendum").unwrap_or(1.25),
        root_fillet: v("root_fillet").unwrap_or(0.38),
        backlash: v("backlash").unwrap_or(0.0),
        face_width: v("face_width")?,
        bore: Bore { diameter: bore_d, keyway, flat: None, spline: None },
        hub: None,
        rim_diameter: v("rim_diameter").unwrap_or(0.0),
        rack_height: v("rack_height").unwrap_or(0.0),
        mate_teeth: v("mate_teeth").unwrap_or(0.0).round().max(0.0) as usize,
        starts: v("starts").unwrap_or(1.0).round().max(1.0) as usize,
        worm_diameter: v("worm_diameter").unwrap_or(0.0),
        tip_relief: None,
        spiral_angle: v("spiral_angle").unwrap_or(0.0),
    })
}

fn derived_text(d: &FeatureDialog) -> Result<String, String> {
    let s = spec(d).ok_or_else(|| "enter valid numbers to see the diameters".to_string())?;
    let g = GearDims::of(&s);
    let f = |x: f64| format!("{x:.3} mm");
    Ok(match s.kind {
        GearType::Rack => format!("Pitch {} · Length {} · Tooth height {}", f(g.circular_pitch), f(s.teeth as f64 * g.circular_pitch), f(g.whole_depth)),
        GearType::Internal => format!("Pitch Ø {}\nTip (inner) Ø {} · Root Ø {}", f(g.pitch_diameter), f(g.outside_diameter), f(g.root_diameter)),
        GearType::Worm => format!(
            "Pitch Ø {} · Outside Ø {} · Root Ø {}\nLead {} · Lead angle {:.2}°",
            f(g.pitch_diameter),
            f(g.outside_diameter),
            f(g.root_diameter),
            f(g.lead),
            g.cone_or_lead_angle.to_degrees()
        ),
        _ => {
            let mut t = format!(
                "Pitch Ø {} · Outside Ø {} · Root Ø {}\nBase Ø {} · Circular pitch {}",
                f(g.pitch_diameter),
                f(g.outside_diameter),
                f(g.root_diameter),
                f(g.base_diameter),
                f(g.circular_pitch)
            );
            if s.kind == GearType::Bevel {
                t += &format!(" · Cone angle {:.2}°", g.cone_or_lead_angle.to_degrees());
            }
            if s.kind == GearType::WormWheel {
                t += &format!("\nCentre distance to worm {}", f(cad_mech::gear::worm::worm_center_distance(&s)));
            }
            if g.undercut {
                t += "\nUndercut: increase profile shift to strengthen the root";
            }
            t
        }
    })
}

fn key_text(d: &FeatureDialog) -> String {
    let Some(b) = d.value("bore") else { return String::new() };
    if !flag(d, "key_auto") {
        return String::new();
    }
    match din6885(b) {
        Some(k) => format!("DIN 6885 key {} × {} mm, hub keyway depth {} mm", k.width, k.height, k.hub_depth),
        None => "No DIN 6885 key for this bore (6–230 mm): enter the size".into(),
    }
}
