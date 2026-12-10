//! The assembly document: instances, connectors, mates, relations, groups.

use crate::connector::MateConnector;
use crate::frame::Frame;
use crate::group::Group;
use crate::ids::*;
use crate::instance::Instance;
use crate::mate::{Mate, MateKind};
use crate::relation::{Relation, RelationKind};
use crate::AssemblyError;
use cad_core::DMat4;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Assembly {
    pub instances: Vec<Instance>,
    pub mates: Vec<Mate>,
    pub mate_connectors: Vec<MateConnector>,
    pub relations: Vec<Relation>,
    pub groups: Vec<Group>,
    /// Next id handed out by the `add_*` helpers (shared by all id kinds).
    pub next_id: u64,
}

impl Assembly {
    pub fn new() -> Self {
        Self { next_id: 1, ..Default::default() }
    }

    fn alloc(&mut self) -> u64 {
        self.next_id = self.next_id.max(1);
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn add_instance(&mut self, name: impl Into<String>, part: PartRef, transform: DMat4) -> InstanceId {
        let id = InstanceId(self.alloc());
        self.instances.push(Instance::new(id, name, part, transform));
        id
    }

    /// Add a fixed instance (grounded).
    pub fn add_fixed_instance(&mut self, name: impl Into<String>, part: PartRef, transform: DMat4) -> InstanceId {
        let id = self.add_instance(name, part, transform);
        self.instances.last_mut().expect("just pushed").fixed = true;
        id
    }

    /// Add a connector with a frame in the instance's local coordinates.
    pub fn add_connector(&mut self, instance: InstanceId, frame: Frame) -> ConnectorId {
        let id = ConnectorId(self.alloc());
        self.mate_connectors.push(MateConnector::new(id, instance, frame));
        id
    }

    pub fn add_mate(&mut self, kind: MateKind, a: ConnectorId, b: ConnectorId) -> MateId {
        let id = MateId(self.alloc());
        self.mates.push(Mate::new(id, kind, a, b));
        id
    }

    pub fn add_relation(&mut self, kind: RelationKind, mate_a: MateId, mate_b: MateId) -> RelationId {
        let id = RelationId(self.alloc());
        self.relations.push(Relation { id, kind, mate_a, mate_b, reverse: false, suppressed: false });
        id
    }

    pub fn add_group(&mut self, name: impl Into<String>, instances: Vec<InstanceId>) -> GroupId {
        let id = GroupId(self.alloc());
        self.groups.push(Group { id, name: name.into(), instances, suppressed: false });
        id
    }

    pub fn instance(&self, id: InstanceId) -> Option<&Instance> {
        self.instances.iter().find(|i| i.id == id)
    }
    pub fn instance_mut(&mut self, id: InstanceId) -> Option<&mut Instance> {
        self.instances.iter_mut().find(|i| i.id == id)
    }
    pub fn connector(&self, id: ConnectorId) -> Option<&MateConnector> {
        self.mate_connectors.iter().find(|c| c.id == id)
    }
    pub fn mate(&self, id: MateId) -> Option<&Mate> {
        self.mates.iter().find(|m| m.id == id)
    }
    pub fn mate_mut(&mut self, id: MateId) -> Option<&mut Mate> {
        self.mates.iter_mut().find(|m| m.id == id)
    }

    /// World frame of a connector using its instance's current transform.
    pub fn connector_world_frame(&self, id: ConnectorId) -> Result<Frame, AssemblyError> {
        let c = self.connector(id).ok_or(AssemblyError::UnknownConnector(id))?;
        let inst = self.instance(c.instance).ok_or(AssemblyError::UnknownInstance(c.instance))?;
        Ok(c.world_frame(&inst.transform))
    }

    /// Remove an instance together with its connectors and dependent mates.
    pub fn remove_instance(&mut self, id: InstanceId) {
        self.instances.retain(|i| i.id != id);
        let dead: Vec<ConnectorId> = self.mate_connectors.iter().filter(|c| c.instance == id).map(|c| c.id).collect();
        self.mate_connectors.retain(|c| c.instance != id);
        let dead_mates: Vec<MateId> =
            self.mates.iter().filter(|m| dead.contains(&m.a) || dead.contains(&m.b)).map(|m| m.id).collect();
        self.mates.retain(|m| !dead_mates.contains(&m.id));
        self.relations.retain(|r| !dead_mates.contains(&r.mate_a) && !dead_mates.contains(&r.mate_b));
        for g in &mut self.groups {
            g.instances.retain(|i| *i != id);
        }
    }

    /// Instances that are not suppressed.
    pub fn active_instances(&self) -> impl Iterator<Item = &Instance> {
        self.instances.iter().filter(|i| !i.suppressed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn serde_roundtrip_and_remove() {
        let mut a = Assembly::new();
        let i1 = a.add_fixed_instance("base", PartRef::Part("p1".into()), DMat4::IDENTITY);
        let i2 = a.add_instance("arm", PartRef::Part("p2".into()), DMat4::IDENTITY);
        let c1 = a.add_connector(i1, Frame::default());
        let c2 = a.add_connector(i2, Frame::default());
        a.add_mate(MateKind::Revolute, c2, c1);
        let s = serde_json::to_string(&a).unwrap();
        let b: Assembly = serde_json::from_str(&s).unwrap();
        assert_eq!(a, b);
        a.remove_instance(i2);
        assert!(a.mates.is_empty() && a.mate_connectors.len() == 1);
    }
}
