//! Hand-built closed test meshes (CCW outward).

use cad_core::{DVec2, DVec3};
use cad_mesh::Mesh;
use std::f64::consts::TAU;

/// Axis-aligned box centered at the origin; one face id per side.
pub fn cube(sx: f64, sy: f64, sz: f64) -> Mesh {
    let h = DVec3::new(sx, sy, sz) / 2.0;
    let positions = (0..8)
        .map(|i| DVec3::new(if i & 1 == 0 { -h.x } else { h.x }, if i & 2 == 0 { -h.y } else { h.y }, if i & 4 == 0 { -h.z } else { h.z }))
        .collect();
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let mut triangles = Vec::new();
    for q in quads {
        triangles.push([q[0], q[1], q[2]]);
        triangles.push([q[0], q[2], q[3]]);
    }
    Mesh { positions, triangles, face_ids: (0..12).map(|i| i / 2).collect() }
}

/// Prism between an outer ring and an inner ring (same point count, CCW),
/// extruded over z ∈ [-h/2, h/2]. `outer_face` gives the face id of outer wall segment i.
fn ring_prism(outer: &[DVec2], inner: &[DVec2], h: f64, outer_face: impl Fn(usize) -> u32) -> Mesh {
    let n = outer.len() as u32;
    let mut m = Mesh::default();
    for z in [h / 2.0, -h / 2.0] {
        m.positions.extend(outer.iter().map(|p| p.extend(z)));
        m.positions.extend(inner.iter().map(|p| p.extend(z)));
    }
    // indices: top outer i, top inner n+i, bottom outer 2n+i, bottom inner 3n+i
    let (to, ti, bo, bi) = (0, n, 2 * n, 3 * n);
    let mut quad = |a: u32, b: u32, c: u32, d: u32, f: u32| {
        m.triangles.push([a, b, c]);
        m.triangles.push([a, c, d]);
        m.face_ids.push(f);
        m.face_ids.push(f);
    };
    for i in 0..n {
        let j = (i + 1) % n;
        quad(ti + i, to + i, to + j, ti + j, 0); // top (+z)
        quad(bi + j, bo + j, bo + i, bi + i, 1); // bottom (-z)
        quad(bo + i, bo + j, to + j, to + i, outer_face(i as usize)); // outer wall
        quad(bi + j, bi + i, ti + i, ti + j, 100); // inner wall (normal toward axis)
    }
    m
}

fn circle(r: f64, n: usize) -> Vec<DVec2> {
    (0..n).map(|k| DVec2::from_angle(k as f64 / n as f64 * TAU) * r).collect()
}

/// Square block (side `a`, height `h`) with a vertical through hole of radius `r`.
pub fn block_with_hole(a: f64, h: f64, r: f64, n: usize) -> Mesh {
    let inner = circle(r, n);
    let outer: Vec<DVec2> = inner.iter().map(|p| *p / p.abs().max_element() * (a / 2.0)).collect();
    let side = |i: usize| {
        let mid = (outer[i] + outer[(i + 1) % n]) / 2.0;
        if mid.x.abs() > mid.y.abs() { if mid.x > 0.0 { 2 } else { 3 } } else if mid.y > 0.0 { 4 } else { 5 }
    };
    ring_prism(&outer, &inner, h, side)
}

/// Hollow tube along z.
pub fn tube(ro: f64, ri: f64, h: f64, n: usize) -> Mesh {
    ring_prism(&circle(ro, n), &circle(ri, n), h, |_| 2)
}

#[test]
fn meshes_are_closed_and_outward() {
    let vol = |m: &Mesh| {
        m.triangles.iter().map(|t| {
            let [a, b, c] = t.map(|i| m.positions[i as usize]);
            a.dot(b.cross(c))
        }).sum::<f64>() / 6.0
    };
    assert!((vol(&cube(2.0, 3.0, 4.0)) - 24.0).abs() < 1e-9);
    let v = vol(&block_with_hole(20.0, 10.0, 4.0, 32));
    assert!(v > 0.0 && v < 4000.0);
    assert!(vol(&tube(10.0, 6.0, 20.0, 64)) > 0.0);
}
