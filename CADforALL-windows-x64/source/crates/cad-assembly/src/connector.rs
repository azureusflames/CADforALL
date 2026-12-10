//! Mate connectors: local coordinate frames attached to an instance.
//!
//! The frame is expressed in the instance's *local* (part) coordinates. The
//! modelling layer derives it from picked geometry using the helpers below.

use crate::frame::Frame;
use crate::ids::{ConnectorId, InstanceId};
use cad_core::{Axis, DMat4, DVec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MateConnector {
    pub id: ConnectorId,
    pub instance: InstanceId,
    pub name: String,
    /// Frame in instance-local coordinates.
    pub frame: Frame,
}

impl MateConnector {
    pub fn new(id: ConnectorId, instance: InstanceId, frame: Frame) -> Self {
        MateConnector { id, instance, name: String::new(), frame }
    }
    /// Planar face: origin at the face centroid, z along the outward normal.
    pub fn from_planar_face(id: ConnectorId, instance: InstanceId, centroid: DVec3, normal: DVec3, x_hint: Option<DVec3>) -> Self {
        let hint = x_hint.unwrap_or_else(|| default_x_hint(normal));
        Self::new(id, instance, Frame::new(centroid, normal, hint))
    }
    /// Cylindrical face: z along the axis, origin at the projection of
    /// `reference` (e.g. the face's mid point) onto the axis.
    pub fn from_cylindrical_face(id: ConnectorId, instance: InstanceId, axis: Axis, reference: DVec3) -> Self {
        let origin = axis.closest_point(reference);
        Self::new(id, instance, Frame::new(origin, axis.dir, default_x_hint(axis.dir)))
    }
    /// Circular edge: origin at the circle center, z along the circle axis.
    pub fn from_circular_edge(id: ConnectorId, instance: InstanceId, center: DVec3, axis_dir: DVec3) -> Self {
        Self::new(id, instance, Frame::new(center, axis_dir, default_x_hint(axis_dir)))
    }
    /// Vertex: origin at the point, axes aligned with the part axes.
    pub fn from_vertex(id: ConnectorId, instance: InstanceId, point: DVec3) -> Self {
        Self::new(id, instance, Frame { origin: point, z: DVec3::Z, x: DVec3::X })
    }
    /// World frame given the owning instance's transform.
    pub fn world_frame(&self, instance_transform: &DMat4) -> Frame {
        self.frame.transformed(instance_transform)
    }
}

/// Deterministic x hint: world X unless nearly parallel to `z`, then world Y.
fn default_x_hint(z: DVec3) -> DVec3 {
    if z.normalize().dot(DVec3::X).abs() > 0.9 { DVec3::Y } else { DVec3::X }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cylindrical_projects_reference() {
        let c = MateConnector::from_cylindrical_face(ConnectorId(1), InstanceId(1), Axis::new(DVec3::ZERO, DVec3::Z), DVec3::new(5.0, 0.0, 3.0));
        assert!((c.frame.origin - DVec3::new(0.0, 0.0, 3.0)).length() < 1e-12);
        assert!((c.frame.z - DVec3::Z).length() < 1e-12);
    }
}
