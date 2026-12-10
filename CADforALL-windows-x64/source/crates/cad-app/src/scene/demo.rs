//! Hand-built demo scene (box with a through hole) so the viewport is testable
//! before the kernel is wired in.

use super::*;
use cad_core::{DVec2, DVec3};
use cad_mesh::Mesh;
use std::f64::consts::TAU;

const W: f64 = 60.0;
const D: f64 = 40.0;
const H: f64 = 20.0;
const R: f64 = 8.0;
const SEG: usize = 48;

/// Face ids of the demo body.
pub mod faces {
    pub const TOP: u32 = 1;
    pub const BOTTOM: u32 = 2;
    pub const PX: u32 = 3;
    pub const NX: u32 = 4;
    pub const PY: u32 = 5;
    pub const NY: u32 = 6;
    pub const HOLE: u32 = 7;
}

pub fn demo_scene() -> RenderScene {
    RenderScene {
        bodies: vec![box_with_hole_body()],
        planes: RenderPlane::standard_planes(40.0),
        sketches: vec![demo_sketch()],
        revision: 1,
    }
}

/// Point on the rectangle boundary hit by a ray from the centre at angle `a`.
fn rect_point(a: f64) -> DVec2 {
    let d = DVec2::new(a.cos(), a.sin());
    let tx = if d.x.abs() > 1e-12 { (W / 2.0) / d.x.abs() } else { f64::INFINITY };
    let ty = if d.y.abs() > 1e-12 { (D / 2.0) / d.y.abs() } else { f64::INFINITY };
    d * tx.min(ty)
}

/// Point on the polygonal hole boundary (on the chord) at angle parameter `a`.
fn hole_point(a: f64) -> DVec2 {
    let step = TAU / SEG as f64;
    let k = (a / step).floor();
    let t = a / step - k;
    let p = |i: f64| DVec2::new((i * step).cos(), (i * step).sin()) * R;
    p(k).lerp(p(k + 1.0), t)
}

/// Sorted angles: uniform samples plus the four rectangle corner angles.
fn ring_angles() -> Vec<f64> {
    let mut a: Vec<f64> = (0..SEG).map(|i| TAU * i as f64 / SEG as f64).collect();
    let c = (D / W).atan();
    a.extend([c, std::f64::consts::PI - c, std::f64::consts::PI + c, TAU - c]);
    a.sort_by(|x, y| x.partial_cmp(y).unwrap());
    a.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
    a
}

fn push(m: &mut Mesh, p: DVec3) -> u32 {
    m.positions.push(p);
    (m.positions.len() - 1) as u32
}

fn tri(m: &mut Mesh, t: [u32; 3], face: u32) {
    m.triangles.push(t);
    m.face_ids.push(face);
}

/// Annulus between rectangle and hole at height `z`; `up` selects winding.
fn cap(m: &mut Mesh, z: f64, up: bool, face: u32) {
    let angles = ring_angles();
    let base = m.positions.len() as u32;
    for &a in &angles {
        let r = rect_point(a);
        push(m, DVec3::new(r.x, r.y, z));
        let h = hole_point(a);
        push(m, DVec3::new(h.x, h.y, z));
    }
    let n = angles.len() as u32;
    for i in 0..n {
        let j = (i + 1) % n;
        let (r0, c0, r1, c1) = (base + 2 * i, base + 2 * i + 1, base + 2 * j, base + 2 * j + 1);
        if up {
            tri(m, [r0, r1, c1], face);
            tri(m, [r0, c1, c0], face);
        } else {
            tri(m, [r0, c1, r1], face);
            tri(m, [r0, c0, c1], face);
        }
    }
}

fn quad(m: &mut Mesh, p: [DVec3; 4], face: u32) {
    let i: Vec<u32> = p.iter().map(|q| push(m, *q)).collect();
    tri(m, [i[0], i[1], i[2]], face);
    tri(m, [i[0], i[2], i[3]], face);
}

fn sides(m: &mut Mesh) {
    let (x, y) = (W / 2.0, D / 2.0);
    let v = |a: f64, b: f64, c: f64| DVec3::new(a, b, c);
    quad(m, [v(x, -y, 0.0), v(x, y, 0.0), v(x, y, H), v(x, -y, H)], faces::PX);
    quad(m, [v(-x, y, 0.0), v(-x, -y, 0.0), v(-x, -y, H), v(-x, y, H)], faces::NX);
    quad(m, [v(x, y, 0.0), v(-x, y, 0.0), v(-x, y, H), v(x, y, H)], faces::PY);
    quad(m, [v(-x, -y, 0.0), v(x, -y, 0.0), v(x, -y, H), v(-x, -y, H)], faces::NY);
}

/// Cylinder wall facing inwards (towards the hole axis).
fn hole(m: &mut Mesh) {
    let base = m.positions.len() as u32;
    for i in 0..SEG {
        let a = TAU * i as f64 / SEG as f64;
        push(m, DVec3::new(R * a.cos(), R * a.sin(), 0.0));
        push(m, DVec3::new(R * a.cos(), R * a.sin(), H));
    }
    let n = SEG as u32;
    for i in 0..n {
        let j = (i + 1) % n;
        let (b0, t0, b1, t1) = (base + 2 * i, base + 2 * i + 1, base + 2 * j, base + 2 * j + 1);
        tri(m, [b0, t1, b1], faces::HOLE);
        tri(m, [b0, t0, t1], faces::HOLE);
    }
}

pub fn box_with_hole_mesh() -> Mesh {
    let mut m = Mesh::new();
    cap(&mut m, H, true, faces::TOP);
    cap(&mut m, 0.0, false, faces::BOTTOM);
    sides(&mut m);
    hole(&mut m);
    m
}

fn circle(z: f64) -> Vec<DVec3> {
    (0..=SEG).map(|i| TAU * i as f64 / SEG as f64).map(|a| DVec3::new(R * a.cos(), R * a.sin(), z)).collect()
}

fn box_with_hole_body() -> RenderBody {
    let (x, y) = (W / 2.0, D / 2.0);
    let corners = [DVec3::new(-x, -y, 0.0), DVec3::new(x, -y, 0.0), DVec3::new(x, y, 0.0), DVec3::new(-x, y, 0.0)];
    let up = DVec3::Z * H;
    let mut edges = Vec::new();
    let mut id = 1;
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        edges.push(RenderEdge { id, points: vec![a, b] });
        edges.push(RenderEdge { id: id + 1, points: vec![a + up, b + up] });
        edges.push(RenderEdge { id: id + 2, points: vec![a, a + up] });
        id += 3;
    }
    edges.push(RenderEdge { id: 100, points: circle(0.0) });
    edges.push(RenderEdge { id: 101, points: circle(H) });
    let vertices = corners
        .iter()
        .flat_map(|c| [*c, *c + up])
        .enumerate()
        .map(|(i, p)| RenderVertex { id: i as u64 + 1, position: p })
        .collect();
    RenderBody {
        id: 1,
        name: "Part 1".into(),
        mesh: box_with_hole_mesh(),
        edges,
        vertices,
        ..Default::default()
    }
}

fn demo_sketch() -> SketchOverlay {
    let p = |x, y| DVec2::new(x, y);
    let e = |id, geom, style| SketchEntity { id, geom, style };
    SketchOverlay {
        id: 10,
        origin: DVec3::new(0.0, 0.0, 0.0),
        x_dir: DVec3::X,
        y_dir: DVec3::Z,
        entities: vec![
            e(1, SketchGeom::Line { a: p(40.0, 0.0), b: p(70.0, 0.0) }, SketchStyle::FullyConstrained),
            e(2, SketchGeom::Line { a: p(70.0, 0.0), b: p(70.0, 25.0) }, SketchStyle::UnderConstrained),
            e(3, SketchGeom::Arc { center: p(55.0, 25.0), radius: 15.0, start: 0.0, end: std::f64::consts::PI }, SketchStyle::UnderConstrained),
            e(4, SketchGeom::Line { a: p(40.0, 25.0), b: p(40.0, 0.0) }, SketchStyle::OverConstrained),
            e(5, SketchGeom::Line { a: p(55.0, -5.0), b: p(55.0, 45.0) }, SketchStyle::Construction),
            e(6, SketchGeom::Point(p(55.0, 25.0)), SketchStyle::FullyConstrained),
        ],
        dimensions: vec![SketchDimension {
            id: 1,
            anchor: p(55.0, -8.0),
            text: "30 mm".into(),
            lines: vec![[p(40.0, -8.0), p(70.0, -8.0)], [p(40.0, -1.0), p(40.0, -10.0)], [p(70.0, -1.0), p(70.0, -10.0)]],
        }],
        visible: true,
        active: false,
        decor: Default::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_mesh_is_closed_with_expected_volume() {
        let m = box_with_hole_mesh();
        let expected = W * D * H - std::f64::consts::PI * R * R * H;
        // polygonal hole is slightly smaller than the true circle
        let v = m.volume();
        assert!((v - expected).abs() / expected < 0.01, "volume {v} vs {expected}");
        assert_eq!(m.triangles.len(), m.face_ids.len());
    }
}
