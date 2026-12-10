//! Body meshes -> shaded triangle vertices (flat or per-face smooth normals).

use crate::render::gpu::types::MeshVertex;
use crate::scene::RenderBody;
use crate::theme::color_util::linear_unmul;
use cad_core::DVec3;
use egui::Color32;
use std::collections::HashMap;

fn f3(p: DVec3) -> [f32; 3] {
    [p.x as f32, p.y as f32, p.z as f32]
}

fn tri_normal(a: DVec3, b: DVec3, c: DVec3) -> DVec3 {
    (b - a).cross(c - a).normalize_or_zero()
}

/// Smooth normals averaged per (vertex index, face id), area weighted.
fn smooth_normals(body: &RenderBody) -> HashMap<(u32, u32), DVec3> {
    let mut acc: HashMap<(u32, u32), DVec3> = HashMap::new();
    for (i, t) in body.mesh.triangles.iter().enumerate() {
        let [a, b, c] = body.mesh.triangle(i);
        let n = (b - a).cross(c - a); // area weighted
        let f = body.mesh.face_ids[i];
        for v in t {
            *acc.entry((*v, f)).or_default() += n;
        }
    }
    acc.values_mut().for_each(|n| *n = n.normalize_or_zero());
    acc
}

/// Triangle vertices of `tris` with `color_of(face)` and `alpha`.
fn emit(body: &RenderBody, tris: impl Iterator<Item = usize>, alpha: f32, color_of: &dyn Fn(u32) -> Color32, smooth: Option<&HashMap<(u32, u32), DVec3>>, out: &mut Vec<MeshVertex>) {
    for i in tris {
        let t = body.mesh.triangles[i];
        let f = body.mesh.face_ids[i];
        let [a, b, c] = body.mesh.triangle(i);
        let flat = tri_normal(a, b, c);
        let col = linear_unmul(color_of(f), alpha);
        for (k, p) in [a, b, c].into_iter().enumerate() {
            let n = smooth.and_then(|m| m.get(&(t[k], f))).copied().unwrap_or(flat);
            out.push(MeshVertex { pos: f3(p), normal: f3(n), color: col });
        }
    }
}

/// All triangles of a body.
pub fn body_vertices(body: &RenderBody, fallback: Color32, out: &mut Vec<MeshVertex>) {
    let smooth = body.smooth.then(|| smooth_normals(body));
    let alpha = body.opacity.clamp(0.0, 1.0);
    emit(body, 0..body.mesh.triangles.len(), alpha, &|f| body.face_color(f, fallback), smooth.as_ref(), out);
}

/// Triangles of one face in a highlight colour (flat normals are fine for overlays).
pub fn face_vertices(body: &RenderBody, face: u32, color: Color32, out: &mut Vec<MeshVertex>) {
    let smooth = body.smooth.then(|| smooth_normals(body));
    emit(body, body.face_triangles(face), 1.0, &|_| color, smooth.as_ref(), out);
}

/// Every triangle of a body in one colour (body selection).
pub fn whole_body(body: &RenderBody, color: Color32, out: &mut Vec<MeshVertex>) {
    emit(body, 0..body.mesh.triangles.len(), 1.0, &|_| color, None, out);
}

/// Unlit flat quad (planes); `c` = corners in order.
pub fn unlit_quad(c: [DVec3; 4], color: [f32; 4], out: &mut Vec<MeshVertex>) {
    let v = |p: DVec3| MeshVertex { pos: f3(p), normal: [0.0; 3], color };
    out.extend_from_slice(&[v(c[0]), v(c[1]), v(c[2]), v(c[0]), v(c[2]), v(c[3])]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::demo::demo_scene;

    #[test]
    fn three_vertices_per_triangle_and_unit_normals() {
        let s = demo_scene();
        let b = &s.bodies[0];
        let mut out = Vec::new();
        body_vertices(b, Color32::GRAY, &mut out);
        assert_eq!(out.len(), b.mesh.triangles.len() * 3);
        for v in &out {
            let l = (v.normal[0].powi(2) + v.normal[1].powi(2) + v.normal[2].powi(2)).sqrt();
            assert!((l - 1.0).abs() < 1e-3);
        }
    }
}
