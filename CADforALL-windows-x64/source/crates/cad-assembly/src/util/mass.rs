//! Aggregate mass properties of an assembly from per-part properties.

use crate::assembly::Assembly;
use crate::ids::PartRef;
use cad_core::{DMat3, DVec3};

/// Mass properties. `inertia` is about the center of mass (world axes for an
/// aggregate, part axes for a part), in mass·mm².
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MassProperties {
    pub mass: f64,
    pub volume: f64,
    pub center_of_mass: DVec3,
    pub inertia: DMat3,
}

impl Default for MassProperties {
    fn default() -> Self {
        MassProperties { mass: 0.0, volume: 0.0, center_of_mass: DVec3::ZERO, inertia: DMat3::ZERO }
    }
}

/// Parallel-axis term `m (|d|² I - d dᵀ)`.
fn parallel_axis(m: f64, d: DVec3) -> DMat3 {
    let outer = DMat3::from_cols(d * d.x, d * d.y, d * d.z);
    (DMat3::IDENTITY * d.length_squared() - outer) * m
}

/// Sum over active instances; parts for which `props` returns `None` are skipped.
pub fn aggregate_mass_properties(asm: &Assembly, props: impl Fn(&PartRef) -> Option<MassProperties>) -> MassProperties {
    let mut items = Vec::new();
    for inst in asm.active_instances() {
        let Some(p) = props(&inst.part) else { continue };
        let r = DMat3::from_mat4(inst.transform);
        let com = inst.transform.transform_point3(p.center_of_mass);
        items.push((p.mass, p.volume, com, r * p.inertia * r.transpose()));
    }
    let mass: f64 = items.iter().map(|i| i.0).sum();
    let volume: f64 = items.iter().map(|i| i.1).sum();
    if mass <= 0.0 {
        return MassProperties { volume, ..Default::default() };
    }
    let com = items.iter().map(|i| i.2 * i.0).sum::<DVec3>() / mass;
    let inertia = items.iter().fold(DMat3::ZERO, |acc, i| acc + i.3 + parallel_axis(i.0, i.2 - com));
    MassProperties { mass, volume, center_of_mass: com, inertia }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_core::DMat4;
    #[test]
    fn two_point_masses() {
        let mut a = Assembly::new();
        let p = PartRef::Part("pt".into());
        a.add_instance("a", p.clone(), DMat4::from_translation(DVec3::new(-10.0, 0.0, 0.0)));
        a.add_instance("b", p, DMat4::from_translation(DVec3::new(10.0, 0.0, 0.0)));
        let m = aggregate_mass_properties(&a, |_| Some(MassProperties { mass: 2.0, volume: 1.0, ..Default::default() }));
        assert_eq!(m.mass, 4.0);
        assert!(m.center_of_mass.length() < 1e-12);
        // Izz = 2 * 2 * 10² = 400, Ixx = 0
        assert!((m.inertia.z_axis.z - 400.0).abs() < 1e-9 && m.inertia.x_axis.x.abs() < 1e-9);
    }
}
