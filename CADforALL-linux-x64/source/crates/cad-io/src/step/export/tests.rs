use super::*;
use crate::step::parser::parse;
use crate::test_util::*;
use cad_core::DVec3;

/// Square plate 30x30x5 with a 10x10 square hole (face id per planar side).
pub fn ring_plate() -> Mesh {
    let o = [(0.0, 0.0), (30.0, 0.0), (30.0, 30.0), (0.0, 30.0)];
    let i = [(10.0, 10.0), (20.0, 10.0), (20.0, 20.0), (10.0, 20.0)];
    let mut m = Mesh::default();
    for z in [0.0, 5.0] {
        for (x, y) in o.iter().chain(i.iter()) {
            m.positions.push(DVec3::new(*x, *y, z));
        }
    }
    // indices: bottom outer 0..4, inner 4..8, top outer 8..12, inner 12..16
    let mut add = |t: [u32; 3], f: u32| {
        m.triangles.push(t);
        m.face_ids.push(f);
    };
    for k in 0..4u32 {
        let (o0, o1, i0, i1) = (k, (k + 1) % 4, 4 + k, 4 + (k + 1) % 4);
        // top ring (CCW seen from +z)
        add([8 + o0, 8 + o1, 8 + i1], 0);
        add([8 + o0, 8 + i1, 8 + i0], 0);
        // bottom ring (reversed)
        add([o0, i1, o1], 1);
        add([o0, i0, i1], 1);
        // outer wall
        add([o0, o1, 8 + o1], 2 + k);
        add([o0, 8 + o1, 8 + o0], 2 + k);
        // inner wall (facing the hole)
        add([i0, 8 + i1, i1], 6 + k);
        add([i0, 8 + i0, 8 + i1], 6 + k);
    }
    m
}

fn count(text: &str, kind: &str) -> usize {
    let f = parse(text).unwrap();
    f.entities.values().filter(|e| e.kind() == kind).count()
}

#[test]
fn box_exports_six_quads() {
    let s = write(&two_boxes()[..1], &StepWriteOptions::default()).unwrap();
    assert!(s.starts_with("ISO-10303-21;") && s.contains("AUTOMOTIVE_DESIGN"));
    assert_eq!(count(&s, "ADVANCED_FACE"), 6);
    assert_eq!(count(&s, "EDGE_CURVE"), 12);
    assert_eq!(count(&s, "VERTEX_POINT"), 8);
    assert_eq!(count(&s, "MANIFOLD_SOLID_BREP"), 1);
    assert_eq!(count(&s, "CLOSED_SHELL"), 1);
    assert_eq!(count(&s, "STYLED_ITEM"), 1);
    assert_eq!(parse(&s).unwrap().errors, 0);
}

#[test]
fn plate_with_hole_uses_face_bound() {
    assert!(is_watertight(&ring_plate()));
    assert_close(volume(&ring_plate()), 30.0 * 30.0 * 5.0 - 500.0, 1e-9);
    let s = write(&[MeshBody::new("plate", ring_plate())], &StepWriteOptions::default()).unwrap();
    assert_eq!(count(&s, "ADVANCED_FACE"), 10);
    assert_eq!(count(&s, "FACE_BOUND"), 2);
    assert_eq!(count(&s, "FACE_OUTER_BOUND"), 10);
    assert_eq!(count(&s, "EDGE_CURVE"), 24);
}

#[test]
fn open_mesh_is_surface_model() {
    let mut m = box_mesh(DVec3::ZERO, DVec3::ONE);
    m.triangles.truncate(10);
    m.face_ids.truncate(10);
    let s = write(&[MeshBody::new("open", m)], &StepWriteOptions::default()).unwrap();
    assert_eq!(count(&s, "SHELL_BASED_SURFACE_MODEL"), 1);
    assert_eq!(count(&s, "OPEN_SHELL"), 1);
}

#[test]
fn void_shell_becomes_brep_with_voids() {
    let mut m = box_mesh(DVec3::ZERO, DVec3::splat(10.0));
    let mut inner = box_mesh(DVec3::splat(4.0), DVec3::splat(6.0));
    for t in &mut inner.triangles {
        t.swap(1, 2);
    }
    let off = m.positions.len() as u32;
    m.positions.extend(inner.positions);
    m.triangles.extend(inner.triangles.iter().map(|t| t.map(|v| v + off)));
    m.face_ids.extend(inner.face_ids.iter().map(|f| f + 10));
    let s = write(&[MeshBody::new("hollow", m)], &StepWriteOptions::default()).unwrap();
    assert_eq!(count(&s, "BREP_WITH_VOIDS"), 1);
    assert_eq!(count(&s, "ORIENTED_CLOSED_SHELL"), 1);
}
