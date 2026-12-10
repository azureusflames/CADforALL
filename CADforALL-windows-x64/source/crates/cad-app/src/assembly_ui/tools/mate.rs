//! Mate tool: turning picked geometry into connectors and a mate.

use super::super::infer::{infer_connector, PickTarget};
use super::super::library::PartLibrary;
use super::super::state::ConnectorPick;
use super::super::ids::{decode_body, BodyKind};
use crate::scene::{PickResult, SceneRef};
use cad_assembly::{Assembly, ConnectorId, MateId, MateKind};

/// All mate kinds in UI order with labels.
pub const MATE_KINDS: [(MateKind, &str); 9] = [
    (MateKind::Fastened, "Fastened"),
    (MateKind::Revolute, "Revolute"),
    (MateKind::Slider, "Slider"),
    (MateKind::Cylindrical, "Cylindrical"),
    (MateKind::Planar, "Planar"),
    (MateKind::Ball, "Ball"),
    (MateKind::PinSlot, "Pin slot"),
    (MateKind::Parallel, "Parallel"),
    (MateKind::Tangent, "Tangent"),
];

pub fn kind_label(k: MateKind) -> &'static str {
    MATE_KINDS.iter().find(|(m, _)| *m == k).map(|(_, l)| *l).unwrap_or("Mate")
}

pub fn kind_index(k: MateKind) -> usize {
    MATE_KINDS.iter().position(|(m, _)| *m == k).unwrap_or(0)
}

pub fn kind_icon(k: MateKind) -> crate::icons::Icon {
    use crate::icons::Icon;
    match k {
        MateKind::Fastened => Icon::Fix,
        MateKind::Revolute => Icon::Revolve,
        MateKind::Slider => Icon::Extend,
        MateKind::Cylindrical => Icon::Concentric,
        MateKind::Planar => Icon::Plane,
        MateKind::Ball => Icon::Circle,
        MateKind::PinSlot => Icon::Slot,
        MateKind::Parallel => Icon::Parallel,
        MateKind::Tangent => Icon::Tangent,
    }
}

/// Default mate name: "<Kind> <n>" with the next free number.
pub fn default_name(asm: &Assembly, k: MateKind) -> String {
    let base = kind_label(k);
    let n = (1..).find(|n| !asm.mates.iter().any(|m| m.name == format!("{base} {n}"))).unwrap_or(1);
    format!("{base} {n}")
}

/// Infer a connector (or recognise an existing triad) from a viewport pick.
pub fn connector_from_pick(asm: &Assembly, parts: &PartLibrary, pick: &PickResult) -> Option<ConnectorPick> {
    let (body, target) = match pick.target {
        SceneRef::Face { body, face } => (body, PickTarget::Face(face)),
        SceneRef::Edge { body, edge } => (body, PickTarget::Edge(edge as usize)),
        SceneRef::Vertex { body, vertex } => (body, PickTarget::Vertex(vertex as usize)),
        SceneRef::Body(body) => (body, PickTarget::Face(u32::MAX)),
        _ => return None,
    };
    match decode_body(body) {
        BodyKind::Instance(id) => {
            let inst = asm.instance(id)?;
            let part = parts.get(&inst.part)?;
            let local = inst.transform.inverse().transform_point3(pick.point);
            let inferred = infer_connector(&part.mesh, target, local)?;
            Some(ConnectorPick { instance: id, inferred, existing: None })
        }
        BodyKind::Connector(cid) => {
            let c = asm.connector(cid)?;
            let inferred = super::super::infer::Inferred { frame: c.frame, source: super::super::infer::ConnectorSource::Vertex };
            Some(ConnectorPick { instance: c.instance, inferred, existing: Some(cid) })
        }
        BodyKind::Preview => None,
    }
}

/// Store a picked connector in the assembly (or reuse the existing one).
pub fn store_connector(asm: &mut Assembly, p: &ConnectorPick) -> ConnectorId {
    if let Some(c) = p.existing.filter(|c| asm.connector(*c).is_some()) {
        return c;
    }
    let id = asm.add_connector(p.instance, p.inferred.frame);
    if let Some(c) = asm.mate_connectors.iter_mut().find(|c| c.id == id) {
        c.name = format!("Mate connector {} ({})", id.0, p.inferred.source.label());
    }
    id
}

/// Create a mate between two picks (connectors are added as needed). The
/// assembly is not solved.
pub fn create_mate(asm: &mut Assembly, kind: MateKind, a: &ConnectorPick, b: &ConnectorPick) -> Result<MateId, String> {
    if a.instance == b.instance {
        return Err("Pick mate connectors on two different instances".into());
    }
    let ca = store_connector(asm, a);
    let cb = store_connector(asm, b);
    let name = default_name(asm, kind);
    let id = asm.add_mate(kind, ca, cb);
    if let Some(m) = asm.mate_mut(id) {
        m.name = name;
        m.flip = default_flip(a, b);
    }
    Ok(id)
}

/// Face-normal connectors are mated with opposed z axes by default.
pub fn default_flip(a: &ConnectorPick, b: &ConnectorPick) -> bool {
    (a.existing.is_none() && a.inferred.source.is_face_normal()) || (b.existing.is_none() && b.inferred.source.is_face_normal())
}

/// Remove a mate and any connector no other mate uses.
pub fn delete_mate(asm: &mut Assembly, id: MateId) {
    let Some(m) = asm.mate(id).cloned() else { return };
    asm.mates.retain(|x| x.id != id);
    asm.relations.retain(|r| r.mate_a != id && r.mate_b != id);
    for c in [m.a, m.b] {
        if !asm.mates.iter().any(|x| x.a == c || x.b == c) {
            asm.mate_connectors.retain(|x| x.id != c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::infer::tests::box_mesh;
    use super::super::super::library::{PartEntry, PartLibrary};
    use super::*;
    use cad_core::{DMat4, DVec3};

    fn setup() -> (Assembly, PartLibrary) {
        let lib = PartLibrary::new(vec![PartEntry::new("1/a", "Block", box_mesh(10.0, 10.0, 10.0))]);
        let mut asm = Assembly::new();
        asm.add_fixed_instance("Block <1>", lib.parts[0].as_part_ref(), DMat4::IDENTITY);
        asm.add_instance("Block <2>", lib.parts[0].as_part_ref(), DMat4::from_translation(DVec3::new(30.0, 5.0, 3.0)));
        (asm, lib)
    }

    fn face_pick(asm: &Assembly, inst: usize, face: u32, local: DVec3) -> PickResult {
        let i = &asm.instances[inst];
        PickResult { target: SceneRef::Face { body: i.id.0, face }, point: i.transform.transform_point3(local), depth: 0.0, screen_distance: 0.0 }
    }

    #[test]
    fn fastened_mate_puts_faces_together() {
        let (mut asm, lib) = setup();
        // Top face of the fixed block, bottom face of the moving block.
        let a = connector_from_pick(&asm, &lib, &face_pick(&asm, 0, 1, DVec3::new(5.0, 5.0, 10.0))).unwrap();
        let b = connector_from_pick(&asm, &lib, &face_pick(&asm, 1, 0, DVec3::new(5.0, 5.0, 0.0))).unwrap();
        let id = create_mate(&mut asm, MateKind::Fastened, &b, &a).unwrap();
        assert_eq!(asm.mate_connectors.len(), 2);
        assert_eq!(asm.mate(id).unwrap().name, "Fastened 1");
        let rep = cad_assembly::solver::solve(&mut asm);
        assert!(rep.converged, "{rep:?}");
        // Block 2's bottom center (5,5,0 local) must sit on block 1's top center (5,5,10).
        let p = asm.instances[1].transform.transform_point3(DVec3::new(5.0, 5.0, 0.0));
        assert!((p - DVec3::new(5.0, 5.0, 10.0)).length() < 1e-5, "{p:?}");
        assert!(asm.instances[0].transform.abs_diff_eq(DMat4::IDENTITY, 1e-12));
    }

    #[test]
    fn same_instance_rejected_and_delete_cleans_connectors() {
        let (mut asm, lib) = setup();
        let a = connector_from_pick(&asm, &lib, &face_pick(&asm, 0, 1, DVec3::ZERO)).unwrap();
        let a2 = connector_from_pick(&asm, &lib, &face_pick(&asm, 0, 0, DVec3::ZERO)).unwrap();
        assert!(create_mate(&mut asm, MateKind::Revolute, &a, &a2).is_err());
        let b = connector_from_pick(&asm, &lib, &face_pick(&asm, 1, 0, DVec3::ZERO)).unwrap();
        let id = create_mate(&mut asm, MateKind::Revolute, &a, &b).unwrap();
        assert_eq!(default_name(&asm, MateKind::Revolute), "Revolute 2");
        delete_mate(&mut asm, id);
        assert!(asm.mates.is_empty() && asm.mate_connectors.is_empty());
    }

    #[test]
    fn existing_triad_is_reused() {
        let (mut asm, lib) = setup();
        let a = connector_from_pick(&asm, &lib, &face_pick(&asm, 0, 1, DVec3::ZERO)).unwrap();
        let cid = store_connector(&mut asm, &a);
        let pick = PickResult { target: SceneRef::Face { body: super::super::super::ids::triad_body(cid), face: 2 }, point: DVec3::ZERO, depth: 0.0, screen_distance: 0.0 };
        let p = connector_from_pick(&asm, &lib, &pick).unwrap();
        assert_eq!(p.existing, Some(cid));
        assert_eq!(store_connector(&mut asm, &p), cid);
    }
}
