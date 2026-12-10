//! Mate connector inference from hovered geometry (Onshape-like):
//! planar face → centroid + outward normal, cylindrical face → axis (origin at
//! the nearest end / middle), circular edge → center + circle axis, straight
//! edge → nearest end / midpoint along the edge, vertex → the point.
//!
//! All inputs and outputs are in part (instance-local) coordinates.

pub mod fit;

use cad_assembly::{ConnectorId, Frame, InstanceId, MateConnector};
use cad_core::{Axis, DVec3};
use cad_kernel::DisplayMesh;
use fit::Tri;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectorSource {
    PlanarFace,
    CylindricalFace,
    /// Any other face: hit point + average normal.
    Face,
    CircularEdge,
    LinearEdge,
    /// Curved, non-circular edge: nearest polyline point.
    Edge,
    Vertex,
}

impl ConnectorSource {
    /// Connectors whose z axis is an outward face normal. Mating two of them
    /// (or one with an axis) defaults to opposed z axes, so faces touch
    /// instead of overlapping (Onshape behaviour).
    pub fn is_face_normal(self) -> bool {
        matches!(self, Self::PlanarFace | Self::Face)
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::PlanarFace => "planar face",
            Self::CylindricalFace => "cylinder axis",
            Self::Face => "face",
            Self::CircularEdge => "circle center",
            Self::LinearEdge => "edge",
            Self::Edge => "edge point",
            Self::Vertex => "vertex",
        }
    }
}

/// What was hovered on a part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickTarget {
    /// Mesh face id (indexes `DisplayMesh::face_tags`).
    Face(u32),
    /// Index into `DisplayMesh::edges`.
    Edge(usize),
    /// Index into `DisplayMesh::vertices`.
    Vertex(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inferred {
    /// Frame in part coordinates.
    pub frame: Frame,
    pub source: ConnectorSource,
}

fn frame_of(c: MateConnector) -> Frame {
    c.frame
}

const NO_C: ConnectorId = ConnectorId(0);
const NO_I: InstanceId = InstanceId(0);

/// Triangles of one face.
pub fn face_tris(mesh: &DisplayMesh, face: u32) -> Vec<Tri> {
    let m = &mesh.mesh;
    m.triangles
        .iter()
        .zip(&m.face_ids)
        .filter(|(_, f)| **f == face)
        .map(|(t, _)| t.map(|i| m.positions[i as usize]))
        .collect()
}

/// Deterministic sign for an axis (largest component positive).
fn canonical_axis(a: DVec3) -> DVec3 {
    let m = [a.x, a.y, a.z].into_iter().max_by(|x, y| x.abs().total_cmp(&y.abs())).unwrap_or(1.0);
    if m < 0.0 { -a } else { a }
}

/// Of the candidate parameters, the one closest to `t`.
fn nearest(cands: &[f64], t: f64) -> f64 {
    cands.iter().copied().min_by(|a, b| (a - t).abs().total_cmp(&(b - t).abs())).unwrap_or(t)
}

fn infer_face(mesh: &DisplayMesh, face: u32, hit: DVec3) -> Option<Inferred> {
    let tris = face_tris(mesh, face);
    if tris.is_empty() {
        return None;
    }
    if let Some((c, n)) = fit::fit_plane(&tris) {
        let frame = frame_of(MateConnector::from_planar_face(NO_C, NO_I, c, n, None));
        return Some(Inferred { frame, source: ConnectorSource::PlanarFace });
    }
    if let Some((c, a, _r, [lo, hi])) = fit::fit_cylinder(&tris) {
        let a2 = canonical_axis(a);
        let t = nearest(&[lo, (lo + hi) * 0.5, hi], (hit - c).dot(a));
        let reference = c + a * t;
        let frame = frame_of(MateConnector::from_cylindrical_face(NO_C, NO_I, Axis::new(c, a2), reference));
        return Some(Inferred { frame, source: ConnectorSource::CylindricalFace });
    }
    let n = tris.iter().map(|t| (t[1] - t[0]).cross(t[2] - t[0])).sum::<DVec3>();
    let n = if n.length() > 1e-18 { n.normalize() } else { DVec3::Z };
    let frame = frame_of(MateConnector::from_planar_face(NO_C, NO_I, hit, n, None));
    Some(Inferred { frame, source: ConnectorSource::Face })
}

fn is_straight(pts: &[DVec3]) -> Option<DVec3> {
    let (a, b) = (*pts.first()?, *pts.last()?);
    let d = b - a;
    let len = d.length();
    if len < 1e-12 {
        return None;
    }
    let dir = d / len;
    pts.iter().all(|p| (*p - a).cross(dir).length() <= 1e-6 * len.max(1.0)).then_some(dir)
}

fn infer_edge(mesh: &DisplayMesh, edge: usize, hit: DVec3) -> Option<Inferred> {
    let pts = &mesh.edges.get(edge)?.points;
    if pts.len() < 2 {
        return None;
    }
    if let Some(dir) = is_straight(pts) {
        let (a, b) = (pts[0], pts[pts.len() - 1]);
        let len = (b - a).length();
        let t = nearest(&[0.0, len * 0.5, len], (hit - a).dot(dir));
        let frame = Frame::new(a + dir * t, dir, cad_core::any_perpendicular(dir));
        return Some(Inferred { frame, source: ConnectorSource::LinearEdge });
    }
    if let Some((c, n, _r)) = fit::fit_circle_3d(pts) {
        let frame = frame_of(MateConnector::from_circular_edge(NO_C, NO_I, c, canonical_axis(n)));
        return Some(Inferred { frame, source: ConnectorSource::CircularEdge });
    }
    let p = pts.iter().copied().min_by(|a, b| (*a - hit).length().total_cmp(&(*b - hit).length()))?;
    Some(Inferred { frame: frame_of(MateConnector::from_vertex(NO_C, NO_I, p)), source: ConnectorSource::Edge })
}

/// Infer a connector frame (part coordinates) from a hovered target.
pub fn infer_connector(mesh: &DisplayMesh, target: PickTarget, local_hit: DVec3) -> Option<Inferred> {
    match target {
        PickTarget::Face(f) => infer_face(mesh, f, local_hit),
        PickTarget::Edge(e) => infer_edge(mesh, e, local_hit),
        PickTarget::Vertex(v) => {
            let p = *mesh.vertices.get(v)?;
            Some(Inferred { frame: frame_of(MateConnector::from_vertex(NO_C, NO_I, p)), source: ConnectorSource::Vertex })
        }
    }
}

#[cfg(test)]
pub mod tests;
