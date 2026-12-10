//! Numeric transform dialog: translate / rotate the selected instances about
//! their common center (world axes), optionally re-solving mates afterwards.

use crate::icons::Icon;
use crate::ui::widgets::dialog::{FeatureDialog, QuantityKind};
use cad_assembly::{Assembly, InstanceId};
use cad_core::{DMat4, DQuat, DVec3};

pub const KIND: &str = "asm_transform";

pub fn build() -> FeatureDialog {
    FeatureDialog::new(KIND, "Transform instances", Icon::Cursor)
        .quantity("tx", "Move X", QuantityKind::Length, "0 mm")
        .quantity("ty", "Move Y", QuantityKind::Length, "0 mm")
        .quantity("tz", "Move Z", QuantityKind::Length, "0 mm")
        .quantity("rx", "Rotate about X", QuantityKind::Angle, "0 deg")
        .quantity("ry", "Rotate about Y", QuantityKind::Angle, "0 deg")
        .quantity("rz", "Rotate about Z", QuantityKind::Angle, "0 deg")
        .toggle("solve", "Respect mates (solve afterwards)", true)
}

/// Rigid transform described by the dialog, rotating about `center`.
pub fn delta(d: &FeatureDialog, center: DVec3) -> Result<DMat4, String> {
    let g = |k: &str| d.value(k).ok_or_else(|| format!("Invalid value for {k}"));
    let t = DVec3::new(g("tx")?, g("ty")?, g("tz")?);
    let q = DQuat::from_rotation_z(g("rz")?) * DQuat::from_rotation_y(g("ry")?) * DQuat::from_rotation_x(g("rx")?);
    Ok(DMat4::from_translation(t + center) * DMat4::from_quat(q) * DMat4::from_translation(-center))
}

/// Mean of the instance origins.
pub fn center(asm: &Assembly, ids: &[InstanceId]) -> DVec3 {
    let pts: Vec<DVec3> = ids.iter().filter_map(|i| asm.instance(*i)).map(|i| i.transform.w_axis.truncate()).collect();
    if pts.is_empty() { DVec3::ZERO } else { pts.iter().copied().sum::<DVec3>() / pts.len() as f64 }
}

pub fn apply(d: &FeatureDialog, ids: &[InstanceId], asm: &mut Assembly) -> Result<(), String> {
    let m = delta(d, center(asm, ids))?;
    let mut moved = false;
    for id in ids {
        if let Some(i) = asm.instance_mut(*id)
            && !i.fixed
        {
            i.transform = m * i.transform;
            moved = true;
        }
    }
    if !moved {
        return Err("Fixed instances cannot be transformed".into());
    }
    if d.flag("solve").unwrap_or(true) && !asm.mates.is_empty() {
        cad_assembly::solver::solve(asm);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::widgets::dialog::FieldKind;
    use cad_assembly::PartRef;

    fn set(d: &mut FeatureDialog, k: &str, expr: &str, v: f64) {
        if let Some(FieldKind::Quantity { expr: e, value, .. }) = d.field_mut(k).map(|f| &mut f.kind) {
            *e = expr.into();
            *value = Ok(v);
        }
    }

    #[test]
    fn translate_and_rotate_about_center() {
        let mut asm = Assembly::new();
        let a = asm.add_instance("a", PartRef::Part("1/x".into()), DMat4::from_translation(DVec3::new(10.0, 0.0, 0.0)));
        let mut d = build();
        set(&mut d, "tz", "5 mm", 5.0);
        set(&mut d, "rz", "90 deg", std::f64::consts::FRAC_PI_2);
        apply(&d, &[a], &mut asm).unwrap();
        let t = asm.instance(a).unwrap().transform;
        assert!((t.w_axis.truncate() - DVec3::new(10.0, 0.0, 5.0)).length() < 1e-9);
        assert!((t.transform_vector3(DVec3::X) - DVec3::Y).length() < 1e-9);
        asm.instance_mut(a).unwrap().fixed = true;
        assert!(apply(&d, &[a], &mut asm).is_err());
    }
}
