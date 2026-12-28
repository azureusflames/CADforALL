//! Stations along an edge chain: point, travel direction and the two
//! adjacent faces' outward normals / in-face directions.

use crate::query::chain::ordered_chain;
use crate::solid::Solid;
use cad_core::DVec3;

#[derive(Clone, Copy, Debug)]
pub struct Station {
    pub p: DVec3,
    /// Unit travel direction along the chain.
    pub d: DVec3,
    /// Outward normals of the left / right faces (left = interior on the
    /// left of `d` seen from outside).
    pub n_l: DVec3,
    pub n_r: DVec3,
    /// Unit directions perpendicular to `d` pointing into each face.
    pub t_l: DVec3,
    pub t_r: DVec3,
    /// Topological face indices on the left and right of `d`.
    pub f_l: usize,
    pub f_r: usize,
    /// Edge owning the segment that starts at this station.
    pub edge: usize,
    /// Normalised arc length along the untrimmed chain (0..1).
    pub u: f64,
}

impl Station {
    /// Convex edge (material inside the wedge between the faces).
    pub fn convex(&self) -> bool {
        self.t_r.dot(self.n_l) < 0.0
    }
    /// Opening angle between the two faces (inside the wedge t_l..t_r).
    pub fn angle(&self) -> f64 {
        self.t_l.dot(self.t_r).clamp(-1.0, 1.0).acos()
    }
}

/// Edge chain with stations; `closed` chains wrap around.
#[derive(Clone, Debug)]
pub struct Chain {
    pub edges: Vec<usize>,
    pub stations: Vec<Station>,
    pub closed: bool,
    /// Vertex indices at the first / last station (open chains).
    pub ends: [Option<usize>; 2],
}

impl Chain {
    /// Cumulative arc length at every station.
    pub fn arc_lengths(&self) -> Vec<f64> {
        let mut out = Vec::with_capacity(self.stations.len());
        let mut acc = 0.0;
        for (i, st) in self.stations.iter().enumerate() {
            if i > 0 {
                acc += (st.p - self.stations[i - 1].p).length();
            }
            out.push(acc);
        }
        out
    }

    /// Total length (closed chains include the closing segment).
    pub fn length(&self) -> f64 {
        let l = *self.arc_lengths().last().unwrap_or(&0.0);
        if self.closed && self.stations.len() > 1 {
            l + (self.stations[0].p - self.stations.last().unwrap().p).length()
        } else {
            l
        }
    }

    /// Remove the part within distance `d` (arc length) of one end and put
    /// an interpolated station exactly at `d`. Returns false when the chain
    /// is too short.
    pub fn trim(&mut self, s: &Solid, at_end: bool, d: f64) -> bool {
        if d <= 0.0 {
            return true;
        }
        if at_end {
            self.stations.reverse();
            for st in &mut self.stations {
                st.d = -st.d;
                std::mem::swap(&mut st.n_l, &mut st.n_r);
                std::mem::swap(&mut st.t_l, &mut st.t_r);
                std::mem::swap(&mut st.f_l, &mut st.f_r);
            }
        }
        let ok = self.trim_start(s, d, at_end);
        if at_end {
            self.stations.reverse();
            for st in &mut self.stations {
                st.d = -st.d;
                std::mem::swap(&mut st.n_l, &mut st.n_r);
                std::mem::swap(&mut st.t_l, &mut st.t_r);
                std::mem::swap(&mut st.f_l, &mut st.f_r);
            }
        }
        ok
    }

    fn trim_start(&mut self, s: &Solid, d: f64, at_end: bool) -> bool {
        let al = self.arc_lengths();
        let Some(k) = al.iter().position(|&a| a > d) else { return false };
        if k + 1 > self.stations.len() || k == 0 {
            return false;
        }
        let (a, b) = (self.stations[k - 1], self.stations[k]);
        // In forward order station `a` owns segment [a, b]; after reversing for
        // `at_end`, station `b` was the forward-order start of that segment.
        let owner = if at_end { b } else { a };
        let t = (d - al[k - 1]) / (al[k] - al[k - 1]).max(1e-300);
        let p = a.p.lerp(b.p, t);
        let dir = a.d.lerp(b.d, t).normalize_or(a.d);
        let n_l = outward_normal(s, owner.f_l, p);
        let n_r = outward_normal(s, owner.f_r, p);
        let t_l = n_l.cross(dir).normalize_or_zero();
        let t_r = dir.cross(n_r).normalize_or_zero();
        let st = Station {
            p,
            d: dir,
            n_l,
            n_r,
            t_l,
            t_r,
            f_l: owner.f_l,
            f_r: owner.f_r,
            edge: owner.edge,
            u: a.u + (b.u - a.u) * t,
        };
        let mut rest = vec![st];
        rest.extend_from_slice(&self.stations[k..]);
        self.stations = rest;
        self.stations.len() >= 2
    }
}

/// Area-weighted normal of face `f`'s triangles touching the vertex nearest `p`.
fn mesh_normal_near(s: &Solid, f: usize, p: DVec3) -> DVec3 {
    let m = &s.mesh;
    let mut best = f64::INFINITY;
    let mut n = DVec3::ZERO;
    for (i, &fid) in m.face_ids.iter().enumerate() {
        if fid as usize != f {
            continue;
        }
        let tri = m.triangle(i);
        let d = tri.iter().map(|q| (*q - p).length()).fold(f64::INFINITY, f64::min);
        let tn = (tri[1] - tri[0]).cross(tri[2] - tri[0]);
        if d < best - 1e-12 {
            best = d;
            n = tn;
        } else if (d - best).abs() <= 1e-12 {
            n += tn;
        }
    }
    n.normalize_or_zero()
}

pub fn outward_normal(s: &Solid, f: usize, p: DVec3) -> DVec3 {
    s.faces[f].outward_normal_at(p).unwrap_or_else(|| mesh_normal_near(s, f, p))
}

/// Build the chain through edge `e` (tangent propagation) with stations.
pub fn build_chain(s: &Solid, e: usize) -> Chain {
    let (list, closed) = ordered_chain(s, e);
    let mut pts: Vec<(DVec3, usize, bool)> = Vec::new();
    for (k, &(ei, fwd)) in list.iter().enumerate() {
        let mut p = s.edges[ei].points.clone();
        if !fwd {
            p.reverse();
        }
        let is_last_open = !closed && k + 1 == list.len();
        let take = if is_last_open { p.len() } else { p.len().saturating_sub(1) };
        pts.extend(p.into_iter().take(take).map(|q| (q, ei, fwd)));
    }
    let n = pts.len();
    let mut stations = Vec::with_capacity(n);
    for i in 0..n {
        let (p, ei, fwd) = pts[i];
        let prev = if i > 0 { pts[i - 1].0 } else if closed { pts[n - 1].0 } else { p };
        let next = if i + 1 < n { pts[i + 1].0 } else if closed { pts[0].0 } else { p };
        let d = (next - prev).normalize_or_zero();
        let faces = s.edges[ei].faces;
        let (fl, fr) = if fwd { (faces[0], faces[1]) } else { (faces[1], faces[0]) };
        let n_l = outward_normal(s, fl, p);
        let n_r = outward_normal(s, fr, p);
        let t_l = n_l.cross(d).normalize_or_zero();
        let t_r = d.cross(n_r).normalize_or_zero();
        stations.push(Station { p, d, n_l, n_r, t_l, t_r, f_l: fl, f_r: fr, edge: ei, u: 0.0 });
    }
    let ends = if closed {
        [None, None]
    } else {
        let (e0, f0) = list[0];
        let (e1, f1) = *list.last().unwrap();
        [s.edges[e0].vertices[if f0 { 0 } else { 1 }], s.edges[e1].vertices[if f1 { 1 } else { 0 }]]
    };
    let mut chain = Chain { edges: list.iter().map(|x| x.0).collect(), stations, closed, ends };
    let total = chain.length().max(1e-300);
    let al = chain.arc_lengths();
    for (st, a) in chain.stations.iter_mut().zip(al) {
        st.u = a / total;
    }
    chain
}
