//! Imported mesh bodies: group triangles into planar faces (and smooth
//! faceted regions) so that faces can be referenced and sketched on.

use crate::solid::{FaceDef, Solid};
use cad_core::{DVec3, FaceTag, Plane, Role};
use cad_geom::Surface;
use cad_mesh::Mesh;
use std::collections::HashMap;

/// Build a solid from an imported mesh. Coplanar edge-connected triangles
/// become planar faces; adjacent groups meeting at a dihedral angle below
/// ~15 degrees are merged into faceted (curved) faces. Faces are tagged
/// `Role::Imported` with `index` = face number (ordered by first triangle).
pub fn from_mesh(feature: u64, mesh: &Mesh) -> Solid {
    if mesh.triangles.is_empty() {
        return Solid::default();
    }
    let tol = (mesh.bbox().diagonal() * 1e-9).max(1e-9);
    let (positions, triangles, _) = crate::solid::weld::weld_mesh(&mesh.positions, &mesh.triangles, tol);
    let m = Mesh { positions, face_ids: vec![0; triangles.len()], triangles };
    let nt = m.triangles.len();
    let normals: Vec<DVec3> = (0..nt)
        .map(|i| {
            let [a, b, c] = m.triangle(i);
            (b - a).cross(c - a).normalize_or_zero()
        })
        .collect();
    let mut edge_tris: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (i, t) in m.triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            edge_tris.entry((a.min(b), a.max(b))).or_default().push(i);
        }
    }
    let neighbours = |i: usize| -> Vec<usize> {
        let t = m.triangles[i];
        (0..3)
            .flat_map(|k| {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                edge_tris[&(a.min(b), a.max(b))].iter().copied().filter(move |&o| o != i).collect::<Vec<_>>()
            })
            .collect()
    };
    // Pass 1: planar region growing.
    let dist_tol = mesh.bbox().diagonal() * 1e-6 + 1e-9;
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
    // Pass 2: merge smooth neighbours (union-find over groups).
    let mut parent: Vec<usize> = (0..planes.len()).collect();
    fn find(p: &mut [usize], x: usize) -> usize {
        let mut r = x;
        while p[r] != r {
            r = p[r];
        }
        p[x] = r;
        r
    }
    let cos_lim = 15f64.to_radians().cos();
    for tris in edge_tris.values() {
        if let [a, b] = tris[..]
            && group[a] != group[b]
            && normals[a].dot(normals[b]) > cos_lim
        {
            let (ra, rb) = (find(&mut parent, group[a]), find(&mut parent, group[b]));
            if ra != rb {
                parent[ra.max(rb)] = ra.min(rb);
            }
        }
    }
    // Number faces by first triangle.
    let mut face_of_root: HashMap<usize, u32> = HashMap::new();
    let mut members: Vec<Vec<usize>> = Vec::new();
    let mut face_ids = vec![0u32; nt];
    for t in 0..nt {
        let r = find(&mut parent, group[t]);
        let f = *face_of_root.entry(r).or_insert_with(|| {
            members.push(Vec::new());
            (members.len() - 1) as u32
        });
        members[f as usize].push(group[t]);
        face_ids[t] = f;
    }
    let defs: Vec<FaceDef> = members
        .iter()
        .enumerate()
        .map(|(i, gs)| {
            let planar = gs.iter().all(|g| *g == gs[0]);
            let surface = if planar { Surface::Plane(planes[gs[0]]) } else { Surface::Faceted };
            FaceDef::new(FaceTag::new(feature, Role::Imported, i as u64, 0), surface)
        })
        .collect();
    Solid::from_parts(defs, Mesh { face_ids, ..m }).unwrap_or_default()
}
