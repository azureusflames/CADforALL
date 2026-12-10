//! Connector inference tests on synthetic display meshes.

use super::*;
use cad_core::{EdgeTag, FaceTag, Role};
use cad_kernel::DisplayEdge;
use cad_mesh::Mesh;

/// Axis-aligned box [0,sx]×[0,sy]×[0,sz] with one face id per side
/// (0:-z 1:+z 2:-y 3:+y 4:-x 5:+x), plus its 12 edges and 8 vertices.
pub fn box_mesh(sx: f64, sy: f64, sz: f64) -> DisplayMesh {
    let p = |i: usize| DVec3::new(if i & 1 == 0 { 0.0 } else { sx }, if i & 2 == 0 { 0.0 } else { sy }, if i & 4 == 0 { 0.0 } else { sz });
    let positions: Vec<DVec3> = (0..8).map(p).collect();
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let mut triangles = Vec::new();
    let mut face_ids = Vec::new();
    for (f, q) in quads.iter().enumerate() {
        triangles.push([q[0], q[1], q[2]]);
        triangles.push([q[0], q[2], q[3]]);
        face_ids.extend([f as u32, f as u32]);
    }
    let pairs = [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)];
    let tag = |i: u64| FaceTag::new(1, Role::Side, i, 0);
    let edges = pairs
        .iter()
        .enumerate()
        .map(|(k, (a, b))| DisplayEdge { tag: EdgeTag::new(tag(k as u64), tag(99), 0), points: vec![positions[*a], positions[*b]] })
        .collect();
    DisplayMesh {
        mesh: Mesh { positions: positions.clone(), triangles, face_ids },
        face_tags: (0..6).map(tag).collect(),
        edges,
        vertices: positions,
    }
}

/// Box with a cylindrical boss face (face id 6, axis Z through (cx,cy), radius r, z in [0,h])
/// and its top circle as edge 12.
pub fn box_with_cylinder() -> DisplayMesh {
    let mut d = box_mesh(20.0, 20.0, 5.0);
    let tris = fit::tests::cylinder_tris(DVec3::new(10.0, 10.0, 5.0), 3.0, 8.0, 32);
    for t in tris {
        let base = d.mesh.positions.len() as u32;
        d.mesh.positions.extend(t);
        d.mesh.triangles.push([base, base + 1, base + 2]);
        d.mesh.face_ids.push(6);
    }
    d.face_tags.push(FaceTag::new(2, Role::Side, 0, 0));
    let circle: Vec<DVec3> = (0..=32)
        .map(|k| {
            let a = k as f64 / 32.0 * std::f64::consts::TAU;
            DVec3::new(10.0 + 3.0 * a.cos(), 10.0 + 3.0 * a.sin(), 13.0)
        })
        .collect();
    d.edges.push(DisplayEdge { tag: EdgeTag::new(d.face_tags[6], d.face_tags[1], 0), points: circle });
    d
}

#[test]
fn planar_face_gives_centroid_and_outward_normal() {
    let m = box_mesh(10.0, 20.0, 30.0);
    let top = infer_connector(&m, PickTarget::Face(1), DVec3::new(1.0, 1.0, 30.0)).unwrap();
    assert_eq!(top.source, ConnectorSource::PlanarFace);
    assert!((top.frame.origin - DVec3::new(5.0, 10.0, 30.0)).length() < 1e-9);
    assert!((top.frame.z - DVec3::Z).length() < 1e-9);
    let side = infer_connector(&m, PickTarget::Face(4), DVec3::ZERO).unwrap();
    assert!((side.frame.z - DVec3::NEG_X).length() < 1e-9);
    assert!((side.frame.origin - DVec3::new(0.0, 10.0, 15.0)).length() < 1e-9);
}

#[test]
fn cylinder_face_gives_axis_at_nearest_end() {
    let m = box_with_cylinder();
    let near_top = infer_connector(&m, PickTarget::Face(6), DVec3::new(13.0, 10.0, 12.5)).unwrap();
    assert_eq!(near_top.source, ConnectorSource::CylindricalFace);
    assert!((near_top.frame.origin - DVec3::new(10.0, 10.0, 13.0)).length() < 1e-6, "{:?}", near_top.frame.origin);
    assert!((near_top.frame.z - DVec3::Z).length() < 1e-9);
    let mid = infer_connector(&m, PickTarget::Face(6), DVec3::new(13.0, 10.0, 9.2)).unwrap();
    assert!((mid.frame.origin - DVec3::new(10.0, 10.0, 9.0)).length() < 1e-6);
}

#[test]
fn edges_and_vertices() {
    let m = box_with_cylinder();
    let circ = infer_connector(&m, PickTarget::Edge(12), DVec3::new(13.0, 10.0, 13.0)).unwrap();
    assert_eq!(circ.source, ConnectorSource::CircularEdge);
    assert!((circ.frame.origin - DVec3::new(10.0, 10.0, 13.0)).length() < 1e-9);
    assert!(circ.frame.z.dot(DVec3::Z).abs() > 1.0 - 1e-9);
    // Edge 0 runs from (0,0,0) to (20,0,0); hover near its middle.
    let lin = infer_connector(&m, PickTarget::Edge(0), DVec3::new(9.0, 0.0, 0.0)).unwrap();
    assert_eq!(lin.source, ConnectorSource::LinearEdge);
    assert!((lin.frame.origin - DVec3::new(10.0, 0.0, 0.0)).length() < 1e-9);
    assert!((lin.frame.z - DVec3::X).length() < 1e-9);
    let v = infer_connector(&m, PickTarget::Vertex(7), DVec3::ZERO).unwrap();
    assert_eq!(v.source, ConnectorSource::Vertex);
    assert!((v.frame.origin - DVec3::new(20.0, 20.0, 5.0)).length() < 1e-12);
    assert!(infer_connector(&m, PickTarget::Edge(99), DVec3::ZERO).is_none());
}
