//! Constrained Delaunay retriangulation of split triangles (spade), in an
//! orientation-preserving 2D projection of each triangle's plane.
//!
//! Boundary points come from the shared per-edge registry, so both
//! neighbours of an edge split it identically. Boundary pieces are added as
//! constraints and anything between the convex hull and that boundary is
//! discarded, so slightly-off-line edge points never create T-junctions.

use super::ctx::Ctx;
use super::segments::{resolve_edge_marks, sorted_edge_points};
use crate::geom::Proj2;
use crate::topology::{edge_key, EdgeKey, UnionFind};
use crate::MeshError;
use cad_core::{DVec2, DVec3};
use spade::handles::FixedVertexHandle;
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};
use std::collections::{HashMap, HashSet, VecDeque};

type Cdt = ConstrainedDelaunayTriangulation<Point2<f64>>;

/// A piece of an input triangle (global point ids, CCW).
#[derive(Clone, Copy, Debug)]
pub struct Frag {
    pub v: [u32; 3],
    pub src: u32,
}

/// Result of retriangulation: fragments, intersection-curve edges (patch
/// borders).
pub struct Split {
    pub frags: Vec<Frag>,
    pub marks: HashSet<EdgeKey>,
}

pub fn retriangulate_all(ctx: &mut Ctx) -> Result<Split, MeshError> {
    let mut uf = UnionFind::new(ctx.pts.len());
    let mut marks_raw = resolve_edge_marks(ctx);
    let mut frags = Vec::with_capacity(ctx.tris.len() * 2);
    for t in 0..ctx.tris.len() as u32 {
        let touched = ctx.work.contains_key(&t)
            || (0..3).any(|k| ctx.edge_pts.get(&ctx.tri_edge(t, k)).is_some_and(|l| !l.is_empty()));
        if touched {
            retri_one(ctx, t, &mut frags, &mut marks_raw, &mut uf)?;
        } else {
            frags.push(Frag { v: ctx.tris[t as usize], src: t });
        }
    }
    let mut out = Vec::with_capacity(frags.len());
    for f in frags {
        let v = f.v.map(|i| uf.find(i));
        if v[0] != v[1] && v[1] != v[2] && v[0] != v[2] {
            out.push(Frag { v, src: f.src });
        }
    }
    let marks = marks_raw.into_iter().map(|(a, b)| edge_key(uf.find(a), uf.find(b))).filter(|e| e.0 != e.1).collect();
    Ok(Split { frags: out, marks })
}

/// Moves a 2D point strictly inside triangle `c` (barycentric clamp).
fn clamp_inside(p: DVec2, c: &[DVec2; 3]) -> DVec2 {
    let b = bary(p, c);
    if b.iter().all(|&x| x > 1e-12) {
        return p;
    }
    let b = b.map(|x| x.max(1e-9));
    let s = b[0] + b[1] + b[2];
    (c[0] * b[0] + c[1] * b[1] + c[2] * b[2]) / s
}

fn bary(p: DVec2, c: &[DVec2; 3]) -> [f64; 3] {
    let area = cad_core::cross2(c[1] - c[0], c[2] - c[0]);
    if area == 0.0 {
        return [1.0 / 3.0; 3];
    }
    let w0 = cad_core::cross2(c[1] - p, c[2] - p) / area;
    let w1 = cad_core::cross2(c[2] - p, c[0] - p) / area;
    [w0, w1, 1.0 - w0 - w1]
}

fn add_constraint(cdt: &mut Cdt, a: FixedVertexHandle, b: FixedVertexHandle) {
    if a == b || cdt.exists_constraint(a, b) {
        return;
    }
    let r = cdt.try_add_constraint(a, b);
    if r.is_empty() && !cdt.exists_constraint(a, b) {
        cdt.add_constraint_and_split(a, b, |p| p);
    }
}

#[derive(Default)]
struct TriCdt {
    cdt: Cdt,
    pid_of: Vec<u32>,
    side_mask: Vec<u8>,
    handle_of: HashMap<u32, FixedVertexHandle>,
}

impl TriCdt {
    fn insert(&mut self, pid: u32, p: DVec2, bit: u8, uf: &mut UnionFind) -> Result<FixedVertexHandle, MeshError> {
        if let Some(&h) = self.handle_of.get(&pid) {
            self.side_mask[h.index()] |= bit;
            return Ok(h);
        }
        let h = self.cdt.insert(Point2::new(p.x, p.y)).map_err(|e| MeshError::BooleanFailed(format!("triangulation: {e:?}")))?;
        if h.index() < self.pid_of.len() {
            uf.union(self.pid_of[h.index()], pid);
            self.side_mask[h.index()] |= bit;
        } else {
            self.pid_of.push(pid);
            self.side_mask.push(bit);
        }
        self.handle_of.insert(pid, h);
        Ok(h)
    }

    fn build_boundary_chains(&mut self, ctx: &Ctx, v: [u32; 3], c2: &[DVec2; 3], uf: &mut UnionFind) -> Result<(HashSet<u32>, Vec<Vec<FixedVertexHandle>>), MeshError> {
        let mut on_boundary = HashSet::new();
        let mut chains = Vec::with_capacity(3);
        for k in 0..3 {
            let bit = 1u8 << k;
            let (a, b) = (v[k], v[(k + 1) % 3]);
            let mut pts = sorted_edge_points(ctx, edge_key(a, b));
            if pts[0] != a {
                pts.reverse();
            }
            let (pa, d) = (ctx.pts[a as usize], ctx.pts[b as usize] - ctx.pts[a as usize]);
            let l2 = d.length_squared().max(f64::MIN_POSITIVE);
            let mut chain = Vec::with_capacity(pts.len());
            for (i, &p) in pts.iter().enumerate() {
                on_boundary.insert(p);
                let p2 = if i == 0 {
                    c2[k]
                } else if i == pts.len() - 1 {
                    c2[(k + 1) % 3]
                } else {
                    let s = ((ctx.pts[p as usize] - pa).dot(d) / l2).clamp(0.0, 1.0);
                    c2[k].lerp(c2[(k + 1) % 3], s)
                };
                chain.push(self.insert(p, p2, bit, uf)?);
            }
            chains.push(chain);
        }
        Ok((on_boundary, chains))
    }

    fn constrain_segments(&mut self, chains: &[Vec<FixedVertexHandle>], segs: &[(u32, u32)], marks: &mut Vec<(u32, u32)>) {
        for chain in chains {
            for w in chain.windows(2) {
                add_constraint(&mut self.cdt, w[0], w[1]);
            }
        }
        for &(p, q) in segs {
            let (Some(&a), Some(&b)) = (self.handle_of.get(&p), self.handle_of.get(&q)) else { continue };
            if a == b {
                continue;
            }
            let shared = self.side_mask[a.index()] & self.side_mask[b.index()];
            if shared != 0 {
                let ch = &chains[shared.trailing_zeros() as usize];
                if let (Some(ia), Some(ib)) = (ch.iter().position(|&h| h == a), ch.iter().position(|&h| h == b)) {
                    for idx in ia.min(ib)..ia.max(ib) {
                        marks.push((self.pid_of[ch[idx].index()], self.pid_of[ch[idx + 1].index()]));
                    }
                }
                continue;
            }
            add_constraint(&mut self.cdt, a, b);
        }
    }

    fn lift_split_vertices(&mut self, ctx: &mut Ctx, c2: &[DVec2; 3], c3: &[DVec3; 3], uf: &mut UnionFind) {
        for i in self.pid_of.len()..self.cdt.num_vertices() {
            let pos = self.cdt.vertex(FixedVertexHandle::from_index(i)).position();
            let b = bary(DVec2::new(pos.x, pos.y), c2);
            let p3: DVec3 = c3[0] * b[0] + c3[1] * b[1] + c3[2] * b[2];
            ctx.pts.push(p3);
            let id = uf.push();
            debug_assert_eq!(id as usize, ctx.pts.len() - 1);
            self.pid_of.push(id);
            self.side_mask.push(0);
        }
    }
}

fn retri_one(
    ctx: &mut Ctx,
    t: u32,
    frags: &mut Vec<Frag>,
    marks: &mut Vec<(u32, u32)>,
    uf: &mut UnionFind,
) -> Result<(), MeshError> {
    let v = ctx.tris[t as usize];
    let proj = Proj2::from_normal(ctx.normals[t as usize]);
    let c2 = v.map(|i| proj.apply(ctx.pts[i as usize]));
    let c3 = v.map(|i| ctx.pts[i as usize]);
    let mut tri_cdt = TriCdt::default();
    let (on_boundary, chains) = tri_cdt.build_boundary_chains(ctx, v, &c2, uf)?;
    let work = ctx.work.get(&t).cloned().unwrap_or_default();
    for &p in &work.interior {
        if !on_boundary.contains(&p) {
            let p2 = clamp_inside(proj.apply(ctx.pts[p as usize]), &c2);
            tri_cdt.insert(p, p2, 0, uf)?;
        }
    }
    tri_cdt.constrain_segments(&chains, &work.segs, marks);
    tri_cdt.lift_split_vertices(ctx, &c2, &c3, uf);
    collect_faces(&tri_cdt.cdt, &tri_cdt.pid_of, &tri_cdt.side_mask, t, frags, marks);
    Ok(())
}

/// Emits faces inside the constrained boundary; records interior constraint
/// edges as intersection-curve marks.
fn collect_faces(
    cdt: &Cdt,
    pid_of: &[u32],
    side_mask: &[u8],
    t: u32,
    frags: &mut Vec<Frag>,
    marks: &mut Vec<(u32, u32)>,
) {
    let faces: Vec<[usize; 3]> = cdt.inner_faces().map(|f| f.vertices().map(|h| h.fix().index())).collect();
    let mut edge_faces: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (fi, f) in faces.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (f[k], f[(k + 1) % 3]);
            edge_faces.entry((a.min(b), a.max(b))).or_default().push(fi);
        }
    }
    let is_con = |e: &(usize, usize)| cdt.exists_constraint(FixedVertexHandle::from_index(e.0), FixedVertexHandle::from_index(e.1));
    let mut outside = vec![false; faces.len()];
    let mut q = VecDeque::new();
    for (e, fs) in &edge_faces {
        if fs.len() == 1 && !is_con(e) && !outside[fs[0]] {
            outside[fs[0]] = true;
            q.push_back(fs[0]);
        }
    }
    while let Some(fi) = q.pop_front() {
        let f = faces[fi];
        for k in 0..3 {
            let (a, b) = (f[k], f[(k + 1) % 3]);
            let e = (a.min(b), a.max(b));
            if is_con(&e) {
                continue;
            }
            for &o in &edge_faces[&e] {
                if !outside[o] {
                    outside[o] = true;
                    q.push_back(o);
                }
            }
        }
    }
    for (fi, f) in faces.iter().enumerate() {
        if !outside[fi] {
            frags.push(Frag { v: f.map(|i| pid_of[i]), src: t });
        }
    }
    for e in edge_faces.keys() {
        if is_con(e) && (side_mask[e.0] & side_mask[e.1]) == 0 {
            marks.push((pid_of[e.0], pid_of[e.1]));
        }
    }
}
