//! Closed sketch regions as translucent, pickable fill bodies. The fill body of
//! sketch `s` has scene id `ids::region_body(s)` and face id = region index.

use super::{feature_visible, SceneInputs};
use crate::backend::model::ids;
use crate::scene::RenderBody;
use cad_core::{DVec2, Plane};
use cad_mesh::Mesh;
use cad_model::regen::SolvedSketch;
use egui::Color32;

pub const REGION_COLOR: Color32 = Color32::from_rgb(90, 150, 230);

pub fn region_bodies(inp: &SceneInputs, out: &mut Vec<RenderBody>) {
    for (fid, sk) in &inp.base.sketches {
        if inp.editing_sketch == Some(*fid) || !feature_visible(inp, *fid) || sk.regions.is_empty() {
            continue;
        }
        out.push(RenderBody {
            id: ids::region_body(*fid),
            name: "Sketch regions".into(),
            mesh: region_mesh(sk),
            color: Some(REGION_COLOR),
            opacity: 0.22,
            smooth: false,
            ..Default::default()
        });
    }
}

/// Triangulate every region of a solved sketch (face id = region index).
pub fn region_mesh(sk: &SolvedSketch) -> Mesh {
    let tol = (sk.sketch.characteristic_size() * 2e-3).max(1e-4);
    let mut m = Mesh::default();
    for (i, r) in sk.regions.iter().enumerate() {
        let mut loops: Vec<Vec<DVec2>> = vec![r.region.outer.polyline(tol)];
        loops.extend(r.region.holes.iter().map(|h| h.polyline(tol)));
        append_polygon(&mut m, &sk.plane, &loops, i as u32);
    }
    m
}

fn append_polygon(m: &mut Mesh, plane: &Plane, loops: &[Vec<DVec2>], face: u32) {
    let base = m.positions.len() as u32;
    let pts: Vec<DVec2> = loops.iter().flatten().copied().collect();
    m.positions.extend(pts.iter().map(|p| plane.to_world(*p)));
    for t in cad_kernel::tess::triangulate_polygon(loops) {
        m.triangles.push([base + t[0] as u32, base + t[1] as u32, base + t[2] as u32]);
        m.face_ids.push(face);
    }
}
