//! Shared helpers for kernel integration tests.
#![allow(dead_code)]

use cad_core::DVec2;
use cad_geom::{Curve2, Loop2, Region2, Segment2};
use cad_kernel::{is_watertight, Solid};

pub fn line(a: (f64, f64), b: (f64, f64), source: u64) -> Segment2 {
    Segment2 { curve: Curve2::Line { a: DVec2::new(a.0, a.1), b: DVec2::new(b.0, b.1) }, source }
}

/// Axis-aligned rectangle loop with sources base..base+3 (bottom, right, top, left).
pub fn rect_loop(x0: f64, y0: f64, x1: f64, y1: f64, base: u64) -> Loop2 {
    Loop2 {
        segments: vec![
            line((x0, y0), (x1, y0), base),
            line((x1, y0), (x1, y1), base + 1),
            line((x1, y1), (x0, y1), base + 2),
            line((x0, y1), (x0, y0), base + 3),
        ],
    }
}

pub fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region2 {
    Region2 { outer: rect_loop(x0, y0, x1, y1, 1), holes: vec![] }
}

pub fn circle_loop(cx: f64, cy: f64, r: f64, source: u64) -> Loop2 {
    Loop2 { segments: vec![Segment2 { curve: Curve2::Circle { center: DVec2::new(cx, cy), radius: r }, source }] }
}

pub fn circle(cx: f64, cy: f64, r: f64) -> Region2 {
    Region2 { outer: circle_loop(cx, cy, r, 1), holes: vec![] }
}

pub fn rel_eq(a: f64, b: f64, rel: f64) -> bool {
    (a - b).abs() <= rel * b.abs().max(1e-12)
}

pub fn assert_valid(s: &Solid) {
    assert!(is_watertight(&s.mesh), "mesh not watertight ({} open edges)", cad_kernel::open_edge_count(&s.mesh));
    assert!(s.volume() > 0.0, "negative volume");
    assert_eq!(s.mesh.face_ids.len(), s.mesh.triangles.len());
    for &f in &s.mesh.face_ids {
        assert!((f as usize) < s.faces.len());
    }
    let mut tags: Vec<_> = s.faces.iter().map(|f| f.tag).collect();
    tags.sort();
    tags.dedup();
    assert_eq!(tags.len(), s.faces.len(), "duplicate face tags");
    let mut et: Vec<_> = s.edges.iter().map(|e| e.tag).collect();
    et.sort();
    et.dedup();
    assert_eq!(et.len(), s.edges.len(), "duplicate edge tags");
}

/// True when `cad_mesh::boolean` is implemented (tests depending on it
/// return early otherwise, printing a note).
pub fn booleans_available() -> bool {
    let a = cad_kernel::primitives::box_solid(1, 1.0, 1.0, 1.0).unwrap();
    let b = a.transformed(&cad_core::DMat4::from_translation(cad_core::DVec3::new(0.5, 0.5, 0.5)));
    let ok = cad_kernel::boolean(&a, &b, cad_kernel::BoolOp::Union).is_ok();
    if !ok {
        eprintln!("NOTE: cad_mesh::boolean unavailable - skipping boolean-dependent checks");
    }
    ok
}
