//! Imported mesh bodies: group triangles into planar faces (and smooth
//! faceted regions) so that faces can be referenced and sketched on.

use crate::solid::components::undirected_edge_tris;
use crate::solid::{FaceDef, Solid};
use cad_core::{DVec3, FaceTag, Plane, Role, UnionFind};
use cad_geom::Surface;
use cad_mesh::Mesh;
use std::collections::HashMap;

fn grow_planar_groups(
    m: &Mesh,
    normals: &[DVec3],
    edge_tris: &HashMap<(u32, u32), Vec<usize>>,
    dist_tol: f64,
) -> (Vec<usize>, Vec<Plane>) {
    let nt = m.triangles.len();
    let neighbours = |i: usize| -> Vec<usize> {
        let t = m.triangles[i];
        (0..3)
            .flat_map(|k| {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                edge_tris[&(a.min(b), a.max(b))].iter().copied().filter(move |&o| o != i).collect::<Vec<_>>()
            })
            .collect()
    };
    let mut group = vec![usize::MAX; nt];
    let mut planes: Vec<Plane> = Vec::new();
    for seed in 0..nt {
        if group[seed] != usize::MAX {
            continue;
        }
        let g = planes.len();
        let pl = Plane::from_normal(m.triangle(seed)[0], normals[seed]);
        planes.push(pl);
        group[seed] = g;
        let mut stack = vec![seed];
        while let Some(t) = stack.pop() {
            for o in neighbours(t) {
                if group[o] == usize::MAX
                    && normals[o].dot(pl.normal) > 1.0 - 1e-8
                    && m.triangle(o).iter().all(|p| pl.signed_distance(*p).abs() < dist_tol)
                {
                    group[o] = g;
                    stack.push(o);
                }
            }
        }
    }
    (group, planes)
}

fn merge_smooth_faces(
    feature: u64,
    group: &[usize],
    planes: &[Plane],
    normals: &[DVec3],
    edge_tris: &HashMap<(u32, u32), Vec<usize>>,
) -> (Vec<FaceDef>, Vec<u32>) {
    let mut uf = UnionFind::new(planes.len());
    let cos_lim = 15f64.to_radians().cos();
    for tris in edge_tris.values() {
        if let [a, b] = tris[..]
            && group[a] != group[b]
            && normals[a].dot(normals[b]) > cos_lim
        {
            uf.union(group[a] as u32, group[b] as u32);
        }
    }
    let mut face_of_root: HashMap<u32, u32> = HashMap::new();
    let mut members: Vec<Vec<usize>> = Vec::new();
    let mut face_ids = vec![0u32; group.len()];
    for (t, &gt) in group.iter().enumerate() {
        let r = uf.find(gt as u32);
        let f = *face_of_root.entry(r).or_insert_with(|| {
            members.push(Vec::new());
            (members.len() - 1) as u32
        });
        members[f as usize].push(gt);
        face_ids[t] = f;
    }
    let defs: Vec<FaceDef> = members
        .iter()
        .enumerate()
        .map(|(i, gs)| {
            let surface = if gs.iter().all(|g| *g == gs[0]) { Surface::Plane(planes[gs[0]]) } else { Surface::Faceted };
            FaceDef::new(FaceTag::new(feature, Role::Imported, i as u64, 0), surface)
        })
        .collect();
    (defs, face_ids)
}

/// Build a solid from an imported mesh. Coplanar edge-connected triangles
/// become planar faces; adjacent groups meeting at a dihedral angle below
/// ~15 degrees are merged into faceted (curved) faces. Faces are tagged
/// `Role::Imported` with `index` = face number (ordered by first triangle).
pub fn from_mesh(feature: u64, mesh: &Mesh) -> Solid {
    if mesh.triangles.is_empty() {
        return Solid::default();
    }
    let diag = mesh.bbox().diagonal();
    let tol = (diag * 1e-9).max(1e-9);
    let (positions, triangles, _) = crate::solid::weld::weld_mesh(&mesh.positions, &mesh.triangles, tol);
    let m = Mesh { positions, face_ids: vec![0; triangles.len()], triangles };
    let normals: Vec<DVec3> = (0..m.triangles.len())
        .map(|i| {
            let [a, b, c] = m.triangle(i);
            (b - a).cross(c - a).normalize_or_zero()
        })
        .collect();
    let edge_tris = undirected_edge_tris(&m);
    let (group, planes) = grow_planar_groups(&m, &normals, &edge_tris, diag * 1e-6 + 1e-9);
    let (defs, face_ids) = merge_smooth_faces(feature, &group, &planes, &normals, &edge_tris);
    Solid::from_parts(defs, Mesh { face_ids, ..m }).unwrap_or_default()
}
