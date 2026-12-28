//! Primitive geometric decisions. Each is a pure function of the entities
//! involved (never of the triangle pair being processed), which makes all
//! triangles sharing an entity agree on the outcome.

use super::ctx::Ctx;
use crate::topology::{edge_key, EdgeKey};

impl Ctx {
    /// Side of input vertex `v` relative to the plane of triangle `t`
    /// (-1, 0, +1 with tolerance; vertices of `t` are exactly 0).
    pub fn side(&self, v: u32, t: u32) -> i8 {
        if self.tris[t as usize].contains(&v) {
            return 0;
        }
        let d = self.plane_dist(self.pts[v as usize], t);
        if d > self.eps {
            1
        } else if d < -self.eps {
            -1
        } else {
            0
        }
    }

    /// True if vertex `w` lies on the interior of edge `e` (not near its ends).
    pub fn on_edge(&self, w: u32, e: EdgeKey) -> bool {
        if w == e.0 || w == e.1 {
            return false;
        }
        let (a, b, p) = (self.pts[e.0 as usize], self.pts[e.1 as usize], self.pts[w as usize]);
        let d = b - a;
        let l2 = d.length_squared();
        if l2 == 0.0 {
            return false;
        }
        let t = (p - a).dot(d) / l2;
        let l = l2.sqrt();
        if t * l <= self.eps || (1.0 - t) * l <= self.eps {
            return false;
        }
        (a + d * t - p).length_squared() < self.eps * self.eps
    }

    /// True if edges `e` and `f` cross at a single point interior to both.
    pub fn edges_cross(&self, e: EdgeKey, f: EdgeKey) -> bool {
        if e.0 == f.0 || e.0 == f.1 || e.1 == f.0 || e.1 == f.1 {
            return false;
        }
        let p = |i: u32| self.pts[i as usize];
        let r = crate::geom::segment_segment(p(e.0), p(e.1), p(f.0), p(f.1));
        if r.parallel {
            return false;
        }
        let (l1, l2) = ((p(e.1) - p(e.0)).length(), (p(f.1) - p(f.0)).length());
        let eps = self.eps;
        if r.s * l1 <= eps || (1.0 - r.s) * l1 <= eps || r.t * l2 <= eps || (1.0 - r.t) * l2 <= eps {
            return false;
        }
        if self.on_edge(e.0, f) || self.on_edge(e.1, f) || self.on_edge(f.0, e) || self.on_edge(f.1, e) {
            return false;
        }
        (r.p - r.q).length_squared() < eps * eps
    }

    /// Which local edges of triangle `t` a resolved point `(key, id)` lies on,
    /// including edges accumulated when multiple keys snap to the same `id`.
    pub fn point_edges_pt(&self, pt: super::ctx::Pt, t: u32) -> [bool; 3] {
        self.point_edges_id(&pt.key, Some(pt.id), t)
    }

    fn point_edges_id(&self, key: &super::ctx::PKey, id: Option<u32>, t: u32) -> [bool; 3] {
        use super::ctx::PKey;
        let v = self.tris[t as usize];
        let known = id.and_then(|i| self.pt_edges.get(&i));
        let mut out = [false; 3];
        for (k, o) in out.iter_mut().enumerate() {
            let (a, b) = (v[k], v[(k + 1) % 3]);
            let ek = edge_key(a, b);
            let by_key = match *key {
                PKey::V(w) => w == a || w == b || self.on_edge(w, ek),
                PKey::EP(e, _) => e == ek,
                PKey::EE(e, f) => e == ek || f == ek,
            };
            let by_id = id.is_some_and(|w| w < self.n_input && (w == a || w == b || self.on_edge(w, ek)))
                || known.is_some_and(|list| list.contains(&ek));
            *o = by_key || by_id;
        }
        out
    }
}
