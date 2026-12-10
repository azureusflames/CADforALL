//! Dragging instances: free translation for unconstrained instances (moving
//! their whole group), mate-respecting drag through the solver otherwise.

use super::super::state::DragState;
use super::super::types::ray_plane;
use cad_assembly::solver::{drag, DragTarget};
use cad_assembly::{Assembly, InstanceId};
use cad_core::{DMat4, DVec3};

/// Instances rigidly grouped with `id` (including itself).
pub fn group_members(asm: &Assembly, id: InstanceId) -> Vec<InstanceId> {
    let mut out = vec![id];
    for g in asm.groups.iter().filter(|g| !g.suppressed && g.instances.contains(&id)) {
        for i in &g.instances {
            if !out.contains(i) {
                out.push(*i);
            }
        }
    }
    out
}

/// True if any active mate touches the instance or its group.
pub fn is_constrained(asm: &Assembly, id: InstanceId) -> bool {
    let members = group_members(asm, id);
    asm.mates.iter().filter(|m| !m.suppressed).any(|m| {
        [m.a, m.b].iter().any(|c| asm.connector(*c).is_some_and(|c| members.contains(&c.instance)))
    })
}

/// Start dragging `id` grabbed at world point `grab`.
pub fn begin(asm: &Assembly, id: InstanceId, grab: DVec3, view_dir: DVec3) -> Result<DragState, String> {
    let inst = asm.instance(id).ok_or("Unknown instance")?;
    let members = group_members(asm, id);
    if members.iter().any(|m| asm.instance(*m).is_some_and(|i| i.fixed)) {
        return Err(format!("{} is fixed", inst.name));
    }
    let normal = if view_dir.length_squared() > 1e-18 { view_dir.normalize() } else { DVec3::Z };
    Ok(DragState {
        instance: id,
        local: inst.transform.inverse().transform_point3(grab),
        plane_point: grab,
        plane_normal: normal,
        solve: is_constrained(asm, id),
        free_set: members.iter().filter_map(|m| asm.instance(*m).map(|i| (*m, i.transform))).collect(),
        moved: false,
    })
}

/// Move toward the cursor ray. Returns true if the assembly changed.
pub fn update(st: &mut DragState, asm: &mut Assembly, ray: (DVec3, DVec3)) -> bool {
    let Some(target) = ray_plane(ray, st.plane_point, st.plane_normal) else { return false };
    if st.solve {
        drag(asm, st.instance, DragTarget::Point { local: st.local, world: target });
    } else {
        let delta = DMat4::from_translation(target - st.plane_point);
        for (id, start) in &st.free_set {
            if let Some(i) = asm.instance_mut(*id) {
                i.transform = delta * *start;
            }
        }
    }
    st.moved = true;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_assembly::{Frame, MateKind, PartRef};

    #[test]
    fn free_drag_moves_group() {
        let mut asm = Assembly::new();
        let p = PartRef::Part("1/a".into());
        let a = asm.add_instance("a", p.clone(), DMat4::IDENTITY);
        let b = asm.add_instance("b", p.clone(), DMat4::from_translation(DVec3::X * 10.0));
        asm.add_group("g", vec![a, b]);
        let mut st = begin(&asm, a, DVec3::ZERO, DVec3::NEG_Z).unwrap();
        assert!(!st.solve);
        update(&mut st, &mut asm, (DVec3::new(3.0, 4.0, 10.0), DVec3::NEG_Z));
        assert!((asm.instance(b).unwrap().transform.w_axis.truncate() - DVec3::new(13.0, 4.0, 0.0)).length() < 1e-12);
    }

    #[test]
    fn slider_drag_stays_on_axis_and_fixed_refuses() {
        let mut asm = Assembly::new();
        let p = PartRef::Part("1/a".into());
        let base = asm.add_fixed_instance("base", p.clone(), DMat4::IDENTITY);
        let car = asm.add_instance("car", p, DMat4::IDENTITY);
        let ca = asm.add_connector(base, Frame::new(DVec3::ZERO, DVec3::X, DVec3::Y));
        let cb = asm.add_connector(car, Frame::new(DVec3::ZERO, DVec3::X, DVec3::Y));
        asm.add_mate(MateKind::Slider, cb, ca);
        assert!(begin(&asm, base, DVec3::ZERO, DVec3::NEG_Z).is_err());
        let mut st = begin(&asm, car, DVec3::ZERO, DVec3::NEG_Z).unwrap();
        assert!(st.solve);
        update(&mut st, &mut asm, (DVec3::new(7.0, 5.0, 10.0), DVec3::NEG_Z));
        let o = asm.instance(car).unwrap().transform.w_axis.truncate();
        assert!((o.x - 7.0).abs() < 0.05 && o.y.abs() < 1e-5 && o.z.abs() < 1e-5, "{o:?}");
    }
}
