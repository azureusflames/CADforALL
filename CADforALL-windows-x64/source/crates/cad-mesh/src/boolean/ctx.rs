//! Shared state of one boolean operation: global points (input vertices
//! first, then constructed intersection points), global triangles (A then B),
//! keyed point registry, per-edge point lists and per-triangle work.

use crate::topology::{edge_key, EdgeKey};
use crate::Mesh;
use cad_core::DVec3;
use std::collections::HashMap;

/// Canonical key of an intersection point (the entities that create it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PKey {
    /// An input vertex.
    V(u32),
    /// Edge crossing the plane of a triangle (of the other mesh).
    EP(EdgeKey, u32),
    /// Crossing of two edges (sorted pair).
    EE(EdgeKey, EdgeKey),
}

impl PKey {
    /// Preference when two candidates coincide: lower dimension first.
    pub fn rank(&self) -> u8 {
        match self {
            PKey::V(_) => 0,
            PKey::EE(..) => 1,
            PKey::EP(..) => 2,
        }
    }
    pub fn ee(a: EdgeKey, b: EdgeKey) -> PKey {
        if a <= b { PKey::EE(a, b) } else { PKey::EE(b, a) }
    }
}

/// A point with its key and global id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pt {
    pub key: PKey,
    pub id: u32,
}

/// Constraint data collected for one triangle.
#[derive(Clone, Debug, Default)]
pub struct TriWork {
    pub interior: Vec<u32>,
    pub segs: Vec<(u32, u32)>,
}

pub struct Ctx {
    pub pts: Vec<DVec3>,
    pub tris: Vec<[u32; 3]>,
    pub fids: Vec<u32>,
    pub normals: Vec<DVec3>,
    /// Number of triangles of A (B's triangles follow).
    pub na: usize,
    pub eps: f64,
    pub keys: HashMap<PKey, u32>,
    pub edge_pts: HashMap<EdgeKey, Vec<u32>>,
    pub work: HashMap<u32, TriWork>,
    /// Segments lying on a triangle edge: (edge, p, q).
    pub edge_marks: Vec<(EdgeKey, u32, u32)>,
    /// Spatial hash of created intersection points (geometric dedup: two
    /// keys yielding points within tolerance — e.g. an edge crossing two
    /// nearly coplanar triangles — must share one id, or the intersection
    /// curve breaks and patches leak).
    pub point_grid: HashMap<(i64, i64, i64), Vec<u32>>,
}

impl Ctx {
    /// `a` and `b` must share one position array (B snapped onto A); `a`'s
    /// positions are used.
    pub fn new(a: &Mesh, b: &Mesh, eps: f64) -> Ctx {
        let mut tris = a.triangles.clone();
        tris.extend_from_slice(&b.triangles);
        let mut fids = a.face_ids.clone();
        fids.extend_from_slice(&b.face_ids);
        let pts = a.positions.clone();
        let normals = tris
            .iter()
            .map(|t| crate::geom::tri_unit_normal(pts[t[0] as usize], pts[t[1] as usize], pts[t[2] as usize]))
            .collect();
        Ctx {
            pts,
            tris,
            fids,
            normals,
            na: a.triangles.len(),
            eps,
            keys: HashMap::new(),
            edge_pts: HashMap::new(),
            work: HashMap::new(),
            edge_marks: Vec::new(),
            point_grid: HashMap::new(),
        }
    }

    pub fn is_a(&self, t: u32) -> bool {
        (t as usize) < self.na
    }

    fn sub_mesh(&self, range: std::ops::Range<usize>) -> Mesh {
        Mesh { positions: self.pts.clone(), triangles: self.tris[range.clone()].to_vec(), face_ids: self.fids[range].to_vec() }
    }
    /// A's triangles over the global point array (only input vertices used).
    pub fn mesh_a(&self) -> Mesh {
        self.sub_mesh(0..self.na)
    }
    pub fn mesh_b(&self) -> Mesh {
        self.sub_mesh(self.na..self.tris.len())
    }

    /// Local edge `k` of triangle `t`.
    pub fn tri_edge(&self, t: u32, k: usize) -> EdgeKey {
        let v = self.tris[t as usize];
        edge_key(v[k], v[(k + 1) % 3])
    }

    /// Signed distance of a point to the plane of triangle `t`.
    pub fn plane_dist(&self, p: DVec3, t: u32) -> f64 {
        let v = self.tris[t as usize];
        self.normals[t as usize].dot(p - self.pts[v[0] as usize])
    }

    /// Global id of the point with this key (constructed on first use).
    pub fn point(&mut self, key: PKey) -> Pt {
        if let PKey::V(v) = key {
            return Pt { key, id: v };
        }
        if let Some(&id) = self.keys.get(&key) {
            return Pt { key, id };
        }
        let p = match key {
            PKey::EP(e, t) => self.edge_plane_point(e, t),
            PKey::EE(e, f) => self.edge_edge_point(e, f),
            PKey::V(_) => unreachable!(),
        };
        let edges: &[EdgeKey] = match &key {
            PKey::EP(e, _) => std::slice::from_ref(e),
            PKey::EE(e, f) => &[*e, *f],
            PKey::V(_) => &[],
        };
        // A crossing within tolerance of an edge end is that vertex (its
        // side test against neighbouring, nearly coplanar triangles may differ).
        let at_end = edges
            .iter()
            .flat_map(|e| [e.0, e.1])
            .find(|&v| (self.pts[v as usize] - p).length() <= self.eps * 2.0);
        let near = at_end.or_else(|| self.near_point(p));
        let id = match near {
            Some(q) => q,
            None => {
                self.pts.push(p);
                (self.pts.len() - 1) as u32
            }
        };
        if near.is_none() {
            let c = self.cell(p);
            self.point_grid.entry(c).or_default().push(id);
        }
        self.keys.insert(key, id);
        Pt { key, id }
    }

    fn cell(&self, p: DVec3) -> (i64, i64, i64) {
        let s = 1.0 / (self.eps * 4.0);
        ((p.x * s).floor() as i64, (p.y * s).floor() as i64, (p.z * s).floor() as i64)
    }

    /// An existing intersection point within 2 eps of `p`.
    fn near_point(&self, p: DVec3) -> Option<u32> {
        let (cx, cy, cz) = self.cell(p);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(l) = self.point_grid.get(&(cx + dx, cy + dy, cz + dz)) {
                        for &q in l {
                            if (self.pts[q as usize] - p).length() <= self.eps * 2.0 {
                                return Some(q);
                            }
                        }
                    }
                }
            }
        }
        None
    }

    fn edge_plane_point(&self, e: EdgeKey, t: u32) -> DVec3 {
        let (pa, pb) = (self.pts[e.0 as usize], self.pts[e.1 as usize]);
        let (da, db) = (self.plane_dist(pa, t), self.plane_dist(pb, t));
        let s = da / (da - db);
        let mut p = pa + (pb - pa) * s;
        // Exact snap for axis-aligned planes (very common in CAD).
        let n = self.normals[t as usize];
        let o = self.pts[self.tris[t as usize][0] as usize];
        for k in 0..3 {
            if n[k].abs() == 1.0 {
                p[k] = o[k];
            }
        }
        p
    }

    fn edge_edge_point(&self, e: EdgeKey, f: EdgeKey) -> DVec3 {
        let p = |i: u32| self.pts[i as usize];
        let r = crate::geom::segment_segment(p(e.0), p(e.1), p(f.0), p(f.1));
        (r.p + r.q) * 0.5
    }

    pub fn work_mut(&mut self, t: u32) -> &mut TriWork {
        self.work.entry(t).or_default()
    }
}
