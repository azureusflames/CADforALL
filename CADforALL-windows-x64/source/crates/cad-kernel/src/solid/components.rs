//! Split faces into edge-connected components and give every component a
//! unique, deterministic tag.

use super::build::FaceDef;
use cad_core::FaceTag;
use cad_mesh::Mesh;
use std::collections::HashMap;

/// Returns the new face table and the mesh with remapped face ids. Faces
/// without triangles are dropped. When a tag occurs on several components,
/// the largest keeps the tag and the others get `sub |= k << 24`.
pub(crate) fn split_components(defs: &[FaceDef], mut m: Mesh) -> (Vec<FaceDef>, Mesh) {
    let nt = m.triangles.len();
    // Edge -> triangles map for adjacency inside the same face id.
    let mut edge_tris: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (i, t) in m.triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            edge_tris.entry((a.min(b), a.max(b))).or_default().push(i);
        }
    }
    let mut comp = vec![usize::MAX; nt];
    let mut comps: Vec<(u32, Vec<usize>)> = Vec::new();
    for seed in 0..nt {
        if comp[seed] != usize::MAX {
            continue;
        }
        let fid = m.face_ids[seed];
        let ci = comps.len();
        let mut stack = vec![seed];
        comp[seed] = ci;
        let mut members = Vec::new();
        while let Some(t) = stack.pop() {
            members.push(t);
            let tri = m.triangles[t];
            for k in 0..3 {
                let (a, b) = (tri[k], tri[(k + 1) % 3]);
                for &o in &edge_tris[&(a.min(b), a.max(b))] {
                    if comp[o] == usize::MAX && m.face_ids[o] == fid {
                        comp[o] = ci;
                        stack.push(o);
                    }
                }
            }
        }
        comps.push((fid, members));
    }
    let area = |tris: &[usize]| -> f64 {
        tris.iter()
            .map(|&i| {
                let [a, b, c] = m.triangle(i);
                (b - a).cross(c - a).length()
            })
            .sum()
    };
    // Order components: by original face index, then area descending, then
    // the smallest triangle index (deterministic).
    let mut order: Vec<(usize, f64, usize)> =
        comps.iter().enumerate().map(|(ci, (fid, tris))| (*fid as usize, -area(tris), ci)).collect();
    order.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut faces: Vec<FaceDef> = Vec::with_capacity(order.len());
    let mut new_index = vec![0u32; comps.len()];
    let mut seen: HashMap<FaceTag, u32> = HashMap::new();
    for (fid, _, ci) in order {
        let mut def = defs[fid].clone();
        let k = seen.entry(def.tag).or_insert(0);
        if *k > 0 {
            def.tag.sub |= *k << 24;
        }
        *k += 1;
        new_index[ci] = faces.len() as u32;
        faces.push(def);
    }
    for (t, f) in m.face_ids.iter_mut().enumerate() {
        *f = new_index[comp[t]];
    }
    (faces, m)
}
