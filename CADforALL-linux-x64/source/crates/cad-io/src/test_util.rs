//! Shared test fixtures.

use cad_core::DVec3;
use cad_mesh::Mesh;
use std::collections::HashMap;

/// Axis-aligned box mesh with one face id per side (12 triangles, CCW outward).
pub fn box_mesh(min: DVec3, max: DVec3) -> Mesh {
    let p = |x: bool, y: bool, z: bool| {
        DVec3::new(if x { max.x } else { min.x }, if y { max.y } else { min.y }, if z { max.z } else { min.z })
    };
    let positions = vec![
        p(false, false, false), p(true, false, false), p(true, true, false), p(false, true, false),
        p(false, false, true), p(true, false, true), p(true, true, true), p(false, true, true),
    ];
    let quads = [[0, 3, 2, 1], [4, 5, 6, 7], [0, 1, 5, 4], [2, 3, 7, 6], [1, 2, 6, 5], [3, 0, 4, 7]];
    let mut triangles = Vec::new();
    let mut face_ids = Vec::new();
    for (f, q) in quads.iter().enumerate() {
        triangles.push([q[0], q[1], q[2]]);
        triangles.push([q[0], q[2], q[3]]);
        face_ids.push(f as u32);
        face_ids.push(f as u32);
    }
    Mesh { positions, triangles, face_ids }
}

pub fn volume(m: &Mesh) -> f64 {
    m.triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| m.positions[i as usize]);
            a.dot(b.cross(c))
        })
        .sum::<f64>()
        / 6.0
}

pub fn bbox(m: &Mesh) -> (DVec3, DVec3) {
    let mut lo = DVec3::splat(f64::INFINITY);
    let mut hi = DVec3::splat(f64::NEG_INFINITY);
    for t in &m.triangles {
        for &i in t {
            lo = lo.min(m.positions[i as usize]);
            hi = hi.max(m.positions[i as usize]);
        }
    }
    (lo, hi)
}

/// True when every directed edge is matched by its reverse exactly once.
pub fn is_watertight(m: &Mesh) -> bool {
    let mut e: HashMap<(u32, u32), i32> = HashMap::new();
    for t in &m.triangles {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            *e.entry((a, b)).or_default() += 1;
        }
    }
    e.iter().all(|(&(a, b), &n)| n == 1 && e.get(&(b, a)) == Some(&1))
}

pub fn assert_close(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs().max(1e-9), "{a} vs {b} (rel {rel})");
}

/// Two coloured boxes (multi-object fixture for exporters).
pub fn two_boxes() -> Vec<crate::MeshBody> {
    vec![
        crate::MeshBody::new("a", box_mesh(DVec3::ZERO, DVec3::new(10.0, 20.0, 30.0))).with_color([1.0, 0.0, 0.0, 1.0]),
        crate::MeshBody::new("b", box_mesh(DVec3::new(20.0, 0.0, 0.0), DVec3::new(25.0, 5.0, 5.0)))
            .with_color([0.0, 0.5, 1.0, 1.0]),
    ]
}
