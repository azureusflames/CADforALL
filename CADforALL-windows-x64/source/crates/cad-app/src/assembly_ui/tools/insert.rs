//! Inserting part instances.

use super::super::library::PartEntry;
use super::super::types::ray_plane;
use crate::scene::PickResult;
use cad_assembly::{Assembly, InstanceId};
use cad_core::{DMat4, DVec3};

/// "Name <n>" with the next free occurrence number of this part.
pub fn instance_name(asm: &Assembly, base: &str) -> String {
    let n = (1..).find(|n| !asm.instances.iter().any(|i| i.name == format!("{base} <{n}>"))).unwrap_or(1);
    format!("{base} <{n}>")
}

/// Short part name (last path segment of the display name).
pub fn short_name(display: &str) -> &str {
    display.rsplit(" / ").next().unwrap_or(display).trim()
}

/// Insert `part` with its origin at `at`. The first instance of an assembly
/// is fixed at the origin (Onshape behaviour).
pub fn insert(asm: &mut Assembly, part: &PartEntry, at: DVec3) -> InstanceId {
    let name = instance_name(asm, short_name(&part.name));
    if asm.instances.is_empty() {
        asm.add_fixed_instance(name, part.as_part_ref(), DMat4::IDENTITY)
    } else {
        asm.add_instance(name, part.as_part_ref(), DMat4::from_translation(at))
    }
}

/// Where a click places a part: the picked surface point, else the ray's
/// intersection with the XY plane, else a point in front of the camera.
pub fn placement_point(pick: Option<&PickResult>, ray: Option<(DVec3, DVec3)>) -> DVec3 {
    if let Some(p) = pick {
        return p.point;
    }
    if let Some(r) = ray {
        if let Some(p) = ray_plane(r, DVec3::ZERO, DVec3::Z).filter(|p| (*p - r.0).dot(r.1) > 0.0) {
            return p;
        }
        return r.0 + r.1 * 100.0;
    }
    DVec3::ZERO
}

#[cfg(test)]
mod tests {
    use super::super::super::infer::tests::box_mesh;
    use super::*;

    #[test]
    fn first_instance_fixed_names_increment() {
        let part = PartEntry::new("1/a", "Studio / Block", box_mesh(1.0, 1.0, 1.0));
        let mut asm = Assembly::new();
        let a = insert(&mut asm, &part, DVec3::new(5.0, 0.0, 0.0));
        let b = insert(&mut asm, &part, DVec3::new(5.0, 0.0, 0.0));
        let ia = asm.instance(a).unwrap();
        assert!(ia.fixed && ia.transform == DMat4::IDENTITY && ia.name == "Block <1>");
        let ib = asm.instance(b).unwrap();
        assert!(!ib.fixed && ib.name == "Block <2>");
        assert_eq!(ib.transform.w_axis.truncate(), DVec3::new(5.0, 0.0, 0.0));
    }

    #[test]
    fn placement_on_ground_plane() {
        let p = placement_point(None, Some((DVec3::new(1.0, 2.0, 10.0), DVec3::NEG_Z)));
        assert!((p - DVec3::new(1.0, 2.0, 0.0)).length() < 1e-12);
        let away = placement_point(None, Some((DVec3::new(0.0, 0.0, 10.0), DVec3::Z)));
        assert!((away - DVec3::new(0.0, 0.0, 110.0)).length() < 1e-12);
    }
}
