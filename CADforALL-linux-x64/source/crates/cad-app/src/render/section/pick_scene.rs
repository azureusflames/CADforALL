//! A clipped copy of the scene for picking: cut-away triangles, edge pieces
//! and vertices are gone, and the caps are added as occluders (face id
//! [`super::CAP_FACE`], never reported as a pick).

use crate::scene::{RenderBody, RenderEdge, RenderScene};
use cad_inspect::section::{clip_mesh, clip_polyline, Cap, SectionSpec};
use std::sync::Arc;

pub fn clipped_scene(scene: &RenderScene, spec: &SectionSpec, caps: &[Arc<Vec<Cap>>]) -> RenderScene {
    let tol = scene.bbox().diagonal() * 1e-9;
    let bodies = scene
        .bodies
        .iter()
        .zip(caps)
        .map(|(b, caps)| {
            let mut mesh = clip_mesh(&b.mesh, spec);
            for t in caps.iter().flat_map(|c| c.triangles.iter()) {
                let base = mesh.positions.len() as u32;
                mesh.positions.extend_from_slice(t);
                mesh.triangles.push([base, base + 1, base + 2]);
                mesh.face_ids.push(super::CAP_FACE);
            }
            let edges = b
                .edges
                .iter()
                .flat_map(|e| clip_polyline(&e.points, spec).into_iter().map(move |points| RenderEdge { id: e.id, points }))
                .collect();
            let vertices = b.vertices.iter().filter(|v| !spec.removes(v.position, tol)).cloned().collect();
            RenderBody { mesh, edges, vertices, face_colors: Default::default(), ..b.clone() }
        })
        .collect();
    // clone (not a struct literal) so fields added to RenderScene later carry over
    let mut out = scene.clone();
    out.bodies = bodies;
    // distinct from every real revision so pick BVHs are rebuilt
    out.revision = scene.revision.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ spec.key() ^ (1 << 63);
    out
}
