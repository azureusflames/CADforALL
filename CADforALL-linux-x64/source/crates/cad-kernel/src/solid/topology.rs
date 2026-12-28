//! Derive edges, face boundary loops and vertices from a face-labelled mesh.
//!
//! Edges are the boundaries between triangle groups of different faces. A
//! vertex is a point where the neighbouring face changes along any face
//! boundary loop; an edge is a maximal run of boundary between two faces.

use super::fit::fit_curve;
use super::{Edge, OrientedEdge, Solid};
use cad_core::{DVec3, EdgeTag};
use cad_mesh::Mesh;
use std::collections::{HashMap, HashSet};

const NONE: usize = usize::MAX;

/// One directed boundary half-edge of a face: (from, to, neighbour face).
type HalfEdge = (u32, u32, usize);

/// Map every directed triangle half-edge `(a, b)` to its owning face index.
pub(crate) fn half_edge_owners(m: &Mesh) -> HashMap<(u32, u32), usize> {
    let mut owner: HashMap<(u32, u32), usize> = HashMap::with_capacity(m.triangles.len() * 3);
    for (i, t) in m.triangles.iter().enumerate() {
        for k in 0..3 {
            owner.insert((t[k], t[(k + 1) % 3]), m.face_ids[i] as usize);
        }
    }
    owner
}

/// Build boundary loops (vertex chains) for every face.
fn face_loops(s: &Solid) -> Vec<Vec<Vec<HalfEdge>>> {
    let m = &s.mesh;
    let owner = half_edge_owners(m);
    let mut out: Vec<HashMap<u32, Vec<HalfEdge>>> = vec![HashMap::new(); s.faces.len()];
    let mut count = vec![0usize; s.faces.len()];
    for (i, t) in m.triangles.iter().enumerate() {
        let f = m.face_ids[i] as usize;
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let g = owner.get(&(b, a)).copied().unwrap_or(NONE);
            if g != f {
                out[f].entry(a).or_default().push((a, b, g));
                count[f] += 1;
            }
        }
    }
    let mut loops = vec![Vec::new(); s.faces.len()];
    for f in 0..s.faces.len() {
        let mut starts: Vec<u32> = out[f].keys().copied().collect();
        starts.sort_unstable();
        for st in starts {
            while let Some(first) = out[f].get_mut(&st).and_then(|v| v.pop()) {
                let mut lp = vec![first];
                let mut cur = first.1;
                let mut guard = 0;
                while cur != st && guard <= count[f] {
                    guard += 1;
                    match out[f].get_mut(&cur).and_then(|v| v.pop()) {
                        Some(h) => {
                            lp.push(h);
                            cur = h.1;
                        }
                        None => break,
                    }
                }
                loops[f].push(lp);
            }
        }
    }
    loops
}

fn corner_vertices(loops: &[Vec<Vec<HalfEdge>>]) -> HashSet<u32> {
    let mut corners = HashSet::new();
    for fl in loops {
        for lp in fl {
            for i in 0..lp.len() {
                let prev = lp[(i + lp.len() - 1) % lp.len()];
                if prev.2 != lp[i].2 || prev.1 != lp[i].0 {
                    corners.insert(lp[i].0);
                }
            }
        }
    }
    corners
}

fn split_into_runs(loops: &[Vec<Vec<HalfEdge>>], corners: &HashSet<u32>) -> Vec<Vec<Vec<Vec<HalfEdge>>>> {
    loops
        .iter()
        .map(|fl| {
            fl.iter()
                .map(|lp| {
                    let start = (0..lp.len()).find(|&i| corners.contains(&lp[i].0)).unwrap_or(0);
                    let mut lr: Vec<Vec<HalfEdge>> = Vec::new();
                    for k in 0..lp.len() {
                        let h = lp[(start + k) % lp.len()];
                        if k == 0 || corners.contains(&h.0) {
                            lr.push(Vec::new());
                        }
                        lr.last_mut().unwrap().push(h);
                    }
                    lr
                })
                .collect()
        })
        .collect()
}

pub(crate) fn extract_topology(s: &mut Solid) {
    let loops = face_loops(s);
    let corners = corner_vertices(&loops);
    let runs = split_into_runs(&loops, &corners);
    let mut edge_of: HashMap<(u32, u32), usize> = HashMap::new();
    let mut raw: Vec<(Vec<u32>, [usize; 2], bool)> = Vec::new();
    for (f, fr) in runs.iter().enumerate() {
        for lr in fr {
            for run in lr {
                let g = run[0].2;
                if g != NONE && g < f {
                    continue;
                }
                let closed = run.last().unwrap().1 == run[0].0 && !corners.contains(&run[0].0);
                let mut verts: Vec<u32> = run.iter().map(|h| h.0).collect();
                verts.push(run.last().unwrap().1);
                let ei = raw.len();
                for h in run {
                    edge_of.insert((h.0, h.1), ei);
                }
                raw.push((verts, [f, if g == NONE { f } else { g }], closed));
            }
        }
    }
    for (f, fr) in runs.iter().enumerate() {
        s.faces[f].loops = fr
            .iter()
            .map(|lr| {
                lr.iter()
                    .filter_map(|run| {
                        let h = run[0];
                        if let Some(&e) = edge_of.get(&(h.0, h.1)).filter(|&&e| raw[e].1[0] == f) {
                            Some(OrientedEdge { edge: e, forward: true })
                        } else {
                            edge_of.get(&(h.1, h.0)).map(|&e| OrientedEdge { edge: e, forward: false })
                        }
                    })
                    .collect()
            })
            .collect();
    }
    let positions = &s.mesh.positions;
    let mut vmap: HashMap<u32, usize> = HashMap::new();
    let mut vertices = Vec::new();
    let mut vid = |v: u32| -> usize {
        *vmap.entry(v).or_insert_with(|| {
            vertices.push(positions[v as usize]);
            vertices.len() - 1
        })
    };
    let mut edges: Vec<Edge> = Vec::with_capacity(raw.len());
    for (verts, faces, closed) in &raw {
        let points: Vec<DVec3> = verts.iter().map(|&v| positions[v as usize]).collect();
        let vs = if *closed { [None, None] } else { [Some(vid(verts[0])), Some(vid(*verts.last().unwrap()))] };
        let curve = fit_curve(&points, *closed);
        let tag = EdgeTag::new(s.faces[faces[0]].tag, s.faces[faces[1]].tag, 0);
        edges.push(Edge { tag, curve, points, faces: *faces, vertices: vs });
    }
    assign_ordinals(&mut edges);
    s.vertices = vertices;
    s.edges = edges;
}

/// Edges sharing the same face pair get ordinals sorted by their centroid.
fn assign_ordinals(edges: &mut [Edge]) {
    let mut groups: HashMap<EdgeTag, Vec<usize>> = HashMap::new();
    for (i, e) in edges.iter().enumerate() {
        groups.entry(e.tag).or_default().push(i);
    }
    let key = |e: &Edge| {
        let c = e.points.iter().copied().sum::<DVec3>() / e.points.len() as f64;
        let r = |x: f64| (x * 1e5).round() as i64;
        (r(c.x), r(c.y), r(c.z))
    };
    for (_, mut idx) in groups {
        if idx.len() < 2 {
            continue;
        }
        idx.sort_by_key(|&i| key(&edges[i]));
        for (o, i) in idx.into_iter().enumerate() {
            edges[i].tag.ordinal = o as u32;
        }
    }
}
