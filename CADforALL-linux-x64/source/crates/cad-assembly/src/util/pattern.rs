//! Instance patterns: copies of seed instances placed linearly or circularly.

use crate::assembly::Assembly;
use crate::ids::InstanceId;
use cad_core::{Axis, DMat4, DVec3};

fn copy_with(asm: &mut Assembly, seeds: &[InstanceId], count: usize, xf: impl Fn(usize) -> DMat4) -> Vec<InstanceId> {
    let seeds: Vec<_> = seeds.iter().filter_map(|s| asm.instance(*s).cloned()).collect();
    let mut out = Vec::new();
    for k in 1..count {
        let m = xf(k);
        for s in &seeds {
            let id = asm.add_instance(format!("{} <{}>", s.name, k + 1), s.part.clone(), m * s.transform);
            let inst = asm.instance_mut(id).expect("just added");
            inst.fixed = s.fixed;
            inst.hidden = s.hidden;
            out.push(id);
        }
    }
    out
}

/// `count` total occurrences (seed included) spaced `spacing` along `direction`.
/// Returns the new instance ids.
pub fn linear_pattern(asm: &mut Assembly, seeds: &[InstanceId], direction: DVec3, spacing: f64, count: usize) -> Vec<InstanceId> {
    let d = direction.normalize_or_zero() * spacing;
    copy_with(asm, seeds, count, |k| DMat4::from_translation(d * k as f64))
}

/// `count` total occurrences rotated by `angle` steps about `axis`.
pub fn circular_pattern(asm: &mut Assembly, seeds: &[InstanceId], axis: Axis, angle: f64, count: usize) -> Vec<InstanceId> {
    copy_with(asm, seeds, count, |k| axis.rotation(angle * k as f64))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::PartRef;
    use crate::util::bom::bill_of_materials;
    #[test]
    fn patterns_and_bom() {
        let mut a = Assembly::new();
        let s = a.add_instance("bolt", PartRef::Part("bolt".into()), DMat4::from_translation(DVec3::X * 10.0));
        let lin = linear_pattern(&mut a, &[s], DVec3::Y, 5.0, 3);
        assert_eq!(lin.len(), 2);
        assert!((a.instance(lin[1]).unwrap().transform.w_axis.truncate() - DVec3::new(10.0, 10.0, 0.0)).length() < 1e-12);
        let circ = circular_pattern(&mut a, &[s], Axis::Z, std::f64::consts::FRAC_PI_2, 4);
        let p = a.instance(circ[0]).unwrap().transform.w_axis.truncate();
        assert!((p - DVec3::new(0.0, 10.0, 0.0)).length() < 1e-9);
        a.add_instance("plate", PartRef::Part("plate".into()), DMat4::IDENTITY);
        let bom = bill_of_materials(&a);
        assert_eq!(bom.len(), 2);
        assert_eq!(bom[0].quantity, 6);
        assert_eq!(bom[1].quantity, 1);
    }
}
