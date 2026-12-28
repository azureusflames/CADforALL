//! Mate dialog: type, offsets, flip, reorient, limits. Every change re-solves
//! the assembly for a live preview.

use super::super::tools::mate::{kind_icon, kind_index, kind_label, MATE_KINDS};
use super::{fmt_deg, fmt_mm};
use crate::ui::widgets::dialog::{FeatureDialog, QuantityKind};
use cad_assembly::mate::ValueKind;
use cad_assembly::{Assembly, Mate, MateId, MateKind, MateLimits};

pub const KIND: &str = "asm_mate";
const REORIENT: [&str; 4] = ["0°", "90°", "180°", "270°"];

fn limit_text(kind: MateKind, v: f64) -> String {
    match kind.primary_value() {
        Some(ValueKind::Angle) => fmt_deg(v),
        _ => fmt_mm(v),
    }
}

fn limit_kind(kind: MateKind) -> QuantityKind {
    match kind.primary_value() {
        Some(ValueKind::Angle) => QuantityKind::Angle,
        _ => QuantityKind::Length,
    }
}

/// Build the dialog for an existing mate.
pub fn build(m: &Mate, new: bool) -> FeatureDialog {
    let labels: Vec<&str> = MATE_KINDS.iter().map(|(_, l)| *l).collect();
    let (lo, hi) = m.limits.map(|l| (l.min, l.max)).unwrap_or(match m.kind.primary_value() {
        Some(ValueKind::Angle) => (-std::f64::consts::PI, std::f64::consts::PI),
        _ => (-10.0, 10.0),
    });
    let mut d = FeatureDialog::new(KIND, &format!("{} mate", kind_label(m.kind)), kind_icon(m.kind))
        .choice("kind", "Mate type", &labels)
        .text("name", "Name", &m.name)
        .quantity("offset", "Offset along primary axis", QuantityKind::Length, &fmt_mm(m.offset.distance))
        .quantity("angle", "Rotation about primary axis", QuantityKind::Angle, &fmt_deg(m.offset.angle))
        .toggle("flip", "Flip primary axis", m.flip)
        .tip("Reverse the z axis of the second connector")
        .choice("reorient", "Reorient secondary axis", &REORIENT)
        .toggle("limits", "Limits", m.limits.is_some())
        .quantity("min", "Minimum", limit_kind(m.kind), &limit_text(m.kind, lo))
        .quantity("max", "Maximum", limit_kind(m.kind), &limit_text(m.kind, hi));
    if let Some(crate::ui::widgets::dialog::Field { kind: crate::ui::widgets::dialog::FieldKind::Choice { selected, .. }, .. }) = d.field_mut("kind") {
        *selected = kind_index(m.kind);
    }
    if let Some(crate::ui::widgets::dialog::Field { kind: crate::ui::widgets::dialog::FieldKind::Choice { selected, .. }, .. }) = d.field_mut("reorient") {
        *selected = (m.reorient % 4) as usize;
    }
    d.editing = (!new).then_some(m.id.0);
    update_visibility(&mut d, &crate::settings::units::UnitSettings::default());
    d
}

/// Selected mate kind.
pub fn kind_of(d: &FeatureDialog) -> MateKind {
    MATE_KINDS[d.choice_index("kind").unwrap_or(0).min(MATE_KINDS.len() - 1)].0
}

/// Limits only for kinds with a primary value, and only when enabled.
pub fn update_visibility(d: &mut FeatureDialog, units: &crate::settings::units::UnitSettings) {
    let kind = kind_of(d);
    let has = kind.primary_value().is_some();
    let on = d.flag("limits").unwrap_or(false);
    d.title = format!("{} mate", kind_label(kind));
    d.icon = kind_icon(kind);
    for (key, vis) in [("limits", has), ("min", has && on), ("max", has && on)] {
        if let Some(f) = d.field_mut(key) {
            f.visible = vis;
        }
    }
    let new_qk = limit_kind(kind);
    let vars = d.variables.clone();
    for (key, sign) in [("min", -1.0_f64), ("max", 1.0_f64)] {
        if let Some(crate::ui::widgets::dialog::Field { kind: crate::ui::widgets::dialog::FieldKind::Quantity { kind: qk, expr, value, .. }, .. }) = d.field_mut(key)
            && *qk != new_qk
        {
            *qk = new_qk;
            let parsed = crate::ui::widgets::dialog::parse_quantity_with(expr, new_qk, units, &vars);
            if let Ok(v) = parsed {
                *value = Ok(v);
            } else {
                let def = match kind.primary_value() {
                    Some(ValueKind::Angle) => sign * std::f64::consts::PI,
                    _ => sign * 10.0,
                };
                *expr = limit_text(kind, def);
                *value = Ok(def);
            }
        }
    }
}

/// Write the dialog values into the mate.
pub fn write(d: &FeatureDialog, m: &mut Mate) -> Result<(), String> {
    let kind = kind_of(d);
    let typed = match d.field("name").map(|f| &f.kind) {
        Some(crate::ui::widgets::dialog::FieldKind::Text(t)) => t.trim().to_string(),
        _ => String::new(),
    };
    m.name = auto_rename(if typed.is_empty() { &m.name } else { &typed }, kind);
    m.kind = kind;
    m.offset.distance = d.value("offset").ok_or("Invalid offset")?;
    m.offset.angle = d.value("angle").ok_or("Invalid angle")?;
    m.flip = d.flag("flip").unwrap_or(false);
    m.reorient = d.choice_index("reorient").unwrap_or(0) as u8;
    m.limits = None;
    if kind.primary_value().is_some() && d.flag("limits").unwrap_or(false) {
        let (lo, hi) = (d.value("min").ok_or("Invalid minimum")?, d.value("max").ok_or("Invalid maximum")?);
        if lo > hi {
            return Err("Minimum must not exceed maximum".into());
        }
        m.limits = Some(MateLimits { min: lo, max: hi });
    }
    Ok(())
}

/// Default names ("Revolute 3") follow a change of mate type.
fn auto_rename(name: &str, kind: MateKind) -> String {
    for (_, label) in MATE_KINDS {
        if let Some(rest) = name.strip_prefix(label)
            && rest.trim().parse::<u32>().is_ok()
        {
            return format!("{}{rest}", kind_label(kind));
        }
    }
    name.to_string()
}

/// Apply to the mate in `asm` and solve.
pub fn apply(d: &FeatureDialog, id: MateId, asm: &mut Assembly) -> Result<(), String> {
    let m = asm.mate_mut(id).ok_or("Mate no longer exists")?;
    write(d, m)?;
    let rep = cad_assembly::solver::solve(asm);
    if rep.conflicts.contains(&id) {
        return Err("Mate cannot be satisfied (conflicts with other mates)".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::widgets::dialog::FieldKind;
    use cad_assembly::{ConnectorId, MateId};

    fn set_choice(d: &mut FeatureDialog, key: &str, i: usize) {
        if let Some(FieldKind::Choice { selected, .. }) = d.field_mut(key).map(|f| &mut f.kind) {
            *selected = i;
        }
    }

    #[test]
    fn dialog_roundtrip_and_kind_change() {
        let mut m = Mate::new(MateId(5), MateKind::Revolute, ConnectorId(1), ConnectorId(2));
        m.name = "Revolute 1".into();
        m.flip = true;
        m.offset.distance = 2.0;
        let mut d = build(&m, true);
        let mm = crate::settings::units::UnitSettings::default();
        assert!(d.field("min").is_some_and(|f| !f.visible));
        if let Some(FieldKind::Toggle(on)) = d.field_mut("limits").map(|f| &mut f.kind) {
            *on = true;
        }
        update_visibility(&mut d, &mm);
        assert!(d.field("min").is_some_and(|f| f.visible));
        let mut m2 = m.clone();
        write(&d, &mut m2).unwrap();
        assert!(m2.flip && (m2.offset.distance - 2.0).abs() < 1e-12);
        let l = m2.limits.unwrap();
        assert!((l.min + std::f64::consts::PI).abs() < 1e-9 && (l.max - std::f64::consts::PI).abs() < 1e-9);
        set_choice(&mut d, "kind", 0); // Fastened
        update_visibility(&mut d, &mm);
        assert!(d.field("limits").is_some_and(|f| !f.visible));
        write(&d, &mut m2).unwrap();
        assert_eq!(m2.kind, MateKind::Fastened);
        assert_eq!(m2.name, "Fastened 1");
        assert!(m2.limits.is_none());

        // Switching from an angular mate (Revolute) to a linear mate (Slider) must re-sync limit units
        // using the active document's UnitSettings (e.g. inches for bare numbers).
        let inches = crate::settings::units::UnitSettings { length: cad_core::LengthUnit::Inch, ..mm.clone() };
        let mut d_rev = build(&m, true);
        if let Some(FieldKind::Toggle(on)) = d_rev.field_mut("limits").map(|f| &mut f.kind) {
            *on = true;
        }
        if let Some(FieldKind::Quantity { expr, .. }) = d_rev.field_mut("max").map(|f| &mut f.kind) {
            *expr = "2".into();
        }
        update_visibility(&mut d_rev, &inches);
        let slider_idx = MATE_KINDS.iter().position(|(k, _)| *k == MateKind::Slider).unwrap();
        set_choice(&mut d_rev, "kind", slider_idx);
        update_visibility(&mut d_rev, &inches);
        assert!(d_rev.is_valid(), "limits should re-sync from deg to inches: {:?}", d_rev.field("min"));
        let mut m_slider = m.clone();
        write(&d_rev, &mut m_slider).unwrap();
        let lim = m_slider.limits.unwrap();
        assert!((lim.min + 10.0).abs() < 1e-9 && (lim.max - 50.8).abs() < 1e-9, "{lim:?}");
    }
}
