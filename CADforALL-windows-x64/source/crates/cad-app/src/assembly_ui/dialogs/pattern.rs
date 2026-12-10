//! Linear and circular instance pattern dialogs. Directions / axes come from
//! a world axis or from picked geometry (connector inference: planar face
//! normal, cylinder axis, circular edge axis, straight edge direction).

use super::super::library::PartLibrary;
use super::super::tools::mate::connector_from_pick;
use crate::icons::Icon;
use crate::scene::pick_result::SelectKind;
use crate::scene::PickResult;
use crate::ui::widgets::dialog::{FeatureDialog, QuantityKind};
use cad_assembly::util::{circular_pattern, linear_pattern};
use cad_assembly::{Assembly, InstanceId};
use cad_core::{Axis, DVec3};

pub const LINEAR: &str = "asm_linear_pattern";
pub const CIRCULAR: &str = "asm_circular_pattern";
const DIRS: [&str; 4] = ["X axis", "Y axis", "Z axis", "Selected geometry"];

pub fn build_linear() -> FeatureDialog {
    let mut d = FeatureDialog::new(LINEAR, "Linear instance pattern", Icon::LinearPattern)
        .choice("dir", "Direction", &DIRS)
        .selection("geom", "Direction geometry", &[SelectKind::Face, SelectKind::Edge], Some(1))
        .flip("flip", "Opposite direction")
        .quantity("spacing", "Distance", QuantityKind::Length, "20 mm")
        .quantity("count", "Instance count", QuantityKind::Count, "3");
    update_visibility(&mut d);
    d
}

pub fn build_circular() -> FeatureDialog {
    let mut d = FeatureDialog::new(CIRCULAR, "Circular instance pattern", Icon::CircularPattern)
        .choice("dir", "Axis", &DIRS)
        .selection("geom", "Axis geometry", &[SelectKind::Face, SelectKind::Edge], Some(1))
        .flip("flip", "Opposite direction")
        .quantity("angle", "Total angle", QuantityKind::Angle, "360 deg")
        .quantity("count", "Instance count", QuantityKind::Count, "4");
    if let Some(crate::ui::widgets::dialog::FieldKind::Choice { selected, .. }) = d.field_mut("dir").map(|f| &mut f.kind) {
        *selected = 2;
    }
    update_visibility(&mut d);
    d
}

pub fn update_visibility(d: &mut FeatureDialog) {
    let sel = d.choice_index("dir") == Some(3);
    if let Some(f) = d.field_mut("geom") {
        f.visible = sel;
    }
    d.active_selection = sel.then(|| "geom".to_string());
}

/// Axis from the dialog (world axis through the origin or picked geometry).
pub fn axis(d: &FeatureDialog, picks: &[PickResult], asm: &Assembly, parts: &PartLibrary) -> Result<Axis, String> {
    let flip = if d.flag("flip").unwrap_or(false) { -1.0 } else { 1.0 };
    let ax = match d.choice_index("dir").unwrap_or(0) {
        0 => Axis::new(DVec3::ZERO, DVec3::X),
        1 => Axis::new(DVec3::ZERO, DVec3::Y),
        2 => Axis::new(DVec3::ZERO, DVec3::Z),
        _ => {
            let r = d.selection_items("geom").first().ok_or("Select a face or edge")?;
            let pick = picks.iter().find(|p| p.target == *r).ok_or("Select a face or edge")?;
            let c = connector_from_pick(asm, parts, pick).ok_or("Cannot derive a direction from this geometry")?;
            let t = asm.instance(c.instance).ok_or("Unknown instance")?.transform;
            let f = c.inferred.frame.transformed(&t);
            Axis::new(f.origin, f.z)
        }
    };
    Ok(Axis::new(ax.origin, ax.dir * flip))
}

fn count(d: &FeatureDialog) -> Result<usize, String> {
    let n = d.value("count").ok_or("Invalid count")?.round() as usize;
    if !(2..=1000).contains(&n) {
        return Err("Count must be between 2 and 1000".into());
    }
    Ok(n)
}

pub fn apply_linear(d: &FeatureDialog, picks: &[PickResult], seeds: &[InstanceId], asm: &mut Assembly, parts: &PartLibrary) -> Result<Vec<InstanceId>, String> {
    let ax = axis(d, picks, asm, parts)?;
    let spacing = d.value("spacing").ok_or("Invalid distance")?;
    Ok(linear_pattern(asm, seeds, ax.dir, spacing, count(d)?))
}

/// Step angle: a full turn divides by `count`, otherwise the end instances
/// sit at 0 and `total`.
pub fn step_angle(total: f64, count: usize) -> f64 {
    if (total.abs() - std::f64::consts::TAU).abs() < 1e-9 { total / count as f64 } else { total / (count.max(2) - 1) as f64 }
}

pub fn apply_circular(d: &FeatureDialog, picks: &[PickResult], seeds: &[InstanceId], asm: &mut Assembly, parts: &PartLibrary) -> Result<Vec<InstanceId>, String> {
    let ax = axis(d, picks, asm, parts)?;
    let n = count(d)?;
    let total = d.value("angle").ok_or("Invalid angle")?;
    Ok(circular_pattern(asm, seeds, ax, step_angle(total, n), n))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_assembly::PartRef;
    use cad_core::DMat4;

    #[test]
    fn steps_and_world_axis_patterns() {
        assert!((step_angle(std::f64::consts::TAU, 4) - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        assert!((step_angle(std::f64::consts::PI, 3) - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        let mut asm = Assembly::new();
        let s = asm.add_instance("bolt", PartRef::Part("1/b".into()), DMat4::from_translation(DVec3::new(10.0, 0.0, 0.0)));
        let lib = PartLibrary::default();
        let lin = apply_linear(&build_linear(), &[], &[s], &mut asm, &lib).unwrap();
        assert_eq!(lin.len(), 2);
        assert!((asm.instance(lin[1]).unwrap().transform.w_axis.truncate() - DVec3::new(50.0, 0.0, 0.0)).length() < 1e-9);
        let circ = apply_circular(&build_circular(), &[], &[s], &mut asm, &lib).unwrap();
        assert_eq!(circ.len(), 3);
        assert!((asm.instance(circ[0]).unwrap().transform.w_axis.truncate() - DVec3::new(0.0, 10.0, 0.0)).length() < 1e-9);
    }
}
