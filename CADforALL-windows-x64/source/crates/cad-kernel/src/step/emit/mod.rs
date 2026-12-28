//! Write a planned solid as an ADVANCED_BREP_SHAPE_REPRESENTATION: exact
//! faces on their surfaces, facet faces as planar triangles. Vertices and
//! edges are shared entities, so adjacent faces always reference the same
//! EDGE_CURVE and VERTEX_POINTs.

pub mod geometry;

use super::plan::fit::EdgeGeom;
use super::plan::seam::{Seam, SeamGeom};
use super::plan::setup::Closed;
use super::plan::{Geo, Plan};
use super::writer::{ref_list, StepWriter};
use crate::solid::{OrientedEdge, Solid};
use cad_core::DVec3;
use cad_geom::Surface;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum VKey {
    Mesh(u32),
    Closed(usize),
    Special(usize, u8),
}

struct Emitter<'a> {
    s: &'a Solid,
    plan: &'a Plan,
    mesh_index: HashMap<[u64; 3], u32>,
    vertex_mesh: Vec<u32>,
    mesh_vertex_of: HashMap<u32, usize>,
    vids: HashMap<VKey, usize>,
    edge_ids: HashMap<usize, usize>,
    seg_ids: HashMap<(u32, u32), usize>,
}

fn key(p: DVec3) -> [u64; 3] {
    [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()]
}

fn flag(b: bool) -> &'static str {
    if b { ".T." } else { ".F." }
}

impl Emitter<'_> {
    fn mesh_idx(&self, p: DVec3) -> u32 {
        self.mesh_index.get(&key(p)).copied().unwrap_or(u32::MAX)
    }
    fn vertex(&mut self, w: &mut StepWriter, k: VKey, pos: DVec3) -> usize {
        if let Some(&id) = self.vids.get(&k) {
            return id;
        }
        let p = w.point(pos);
        let id = w.add(format!("VERTEX_POINT('',#{p})"));
        self.vids.insert(k, id);
        id
    }
    /// Vertex at mesh point index `i` (solid vertices use their planned position).
    fn mesh_vertex(&mut self, w: &mut StepWriter, i: u32, pos: DVec3) -> usize {
        self.vertex(w, VKey::Mesh(i), pos)
    }
    fn seg_edge(&mut self, w: &mut StepWriter, a: u32, b: u32) -> (usize, bool) {
        let (lo, hi) = (a.min(b), a.max(b));
        let id = match self.seg_ids.get(&(lo, hi)) {
            Some(&id) => id,
            None => {
                let (pl, ph) = (self.pos_of(lo), self.pos_of(hi));
                let (vl, vh) = (self.mesh_vertex(w, lo, pl), self.mesh_vertex(w, hi, ph));
                let c = geometry::line(w, pl, ph);
                let id = w.add(format!("EDGE_CURVE('',#{vl},#{vh},#{c},.T.)"));
                self.seg_ids.insert((lo, hi), id);
                id
            }
        };
        (id, a == lo)
    }
    /// Written position of a mesh point (planned position for solid vertices).
    fn pos_of(&self, i: u32) -> DVec3 {
        if let Some(&v) = self.mesh_vertex_of.get(&i) {
            return self.plan.vertex_pos[v];
        }
        self.s.mesh.positions[i as usize]
    }
    fn edge_curve(&mut self, w: &mut StepWriter, e: usize) -> usize {
        if let Some(&id) = self.edge_ids.get(&e) {
            return id;
        }
        let ed = &self.s.edges[e];
        let fe = &self.plan.edges[e];
        let (v0, v1) = match ed.vertices {
            [Some(a), Some(b)] => {
                let (ma, mb) = (self.vertex_mesh[a], self.vertex_mesh[b]);
                (self.mesh_vertex(w, ma, self.plan.vertex_pos[a]), self.mesh_vertex(w, mb, self.plan.vertex_pos[b]))
            }
            _ => {
                let v = self.vertex(w, VKey::Closed(e), fe.points[0]);
                (v, v)
            }
        };
        let pts = match &fe.geom {
            EdgeGeom::Polyline(q) => q.clone(),
            _ => fe.points.clone(),
        };
        let c = geometry::edge_curve_geometry(w, &fe.geom, &pts);
        let id = w.add(format!("EDGE_CURVE('',#{v0},#{v1},#{c},.T.)"));
        self.edge_ids.insert(e, id);
        id
    }
    /// ORIENTED_EDGEs for one use of a solid edge.
    fn oriented(&mut self, w: &mut StepWriter, oe: &OrientedEdge) -> Vec<usize> {
        if let EdgeGeom::Segmented(pts) = &self.plan.edges[oe.edge].geom {
            let idx: Vec<u32> = pts.iter().map(|p| self.mesh_idx(*p)).collect();
            let mut out = Vec::new();
            let n = idx.len();
            for k in 0..n - 1 {
                let (a, b) = if oe.forward { (idx[k], idx[k + 1]) } else { (idx[n - 1 - k], idx[n - 2 - k]) };
                if a == b {
                    continue;
                }
                let (id, fwd) = self.seg_edge(w, a, b);
                out.push(w.add(format!("ORIENTED_EDGE('',*,*,#{id},{})", flag(fwd))));
            }
            return out;
        }
        let id = self.edge_curve(w, oe.edge);
        vec![w.add(format!("ORIENTED_EDGE('',*,*,#{id},{})", flag(oe.forward)))]
    }
}

/// Write the solid; returns the representation id.
pub fn write_advanced(w: &mut StepWriter, s: &Solid, plan: &Plan, ctx: usize) -> usize {
    let g = Geo::new(s);
    let mut mesh_index = HashMap::with_capacity(s.mesh.positions.len());
    for (i, p) in s.mesh.positions.iter().enumerate() {
        mesh_index.entry(key(*p)).or_insert(i as u32);
    }
    let vertex_mesh: Vec<u32> = s.vertices.iter().map(|p| mesh_index.get(&key(*p)).copied().unwrap_or(u32::MAX)).collect();
    let mesh_vertex_of = vertex_mesh.iter().enumerate().map(|(v, &m)| (m, v)).collect();
    let mut em = Emitter { s, plan, mesh_index, vertex_mesh, mesh_vertex_of, vids: HashMap::new(), edge_ids: HashMap::new(), seg_ids: HashMap::new() };
    let mut faces = Vec::new();
    for fi in 0..s.faces.len() {
        match &plan.setups[fi] {
            Some(st) => faces.push(exact_face(w, &mut em, &g, fi, &st.surface, st.closed)),
            None => faces.extend(facet_faces(w, &mut em, &g, fi)),
        }
    }
    let shell = w.add(format!("CLOSED_SHELL('',({}))", ref_list(&faces)));
    let brep = w.add(format!("MANIFOLD_SOLID_BREP('',#{shell})"));
    let origin = w.axis2(DVec3::ZERO, DVec3::Z, DVec3::X);
    w.add(format!("ADVANCED_BREP_SHAPE_REPRESENTATION('',(#{origin},#{brep}),#{ctx})"))
}

/// Does the face's outward normal agree with the written surface's natural normal?
fn same_sense(g: &Geo, fi: usize, surf: &Surface) -> bool {
    let mut vote = 0.0;
    for (c, n) in g.face_normals(fi, 32) {
        if let Some(m) = geometry::natural_normal(surf, c) {
            vote += m.dot(n);
        }
    }
    vote >= 0.0
}

fn exact_face(w: &mut StepWriter, em: &mut Emitter, g: &Geo, fi: usize, surf: &Surface, closed: Closed) -> usize {
    let s = em.s;
    let f = &s.faces[fi];
    let sense = match closed {
        Closed::No => same_sense(g, fi, surf),
        _ => !f.reversed,
    };
    let mut bounds = Vec::new();
    match closed {
        Closed::Sphere => bounds.push(sphere_bound(w, em, fi, surf, sense)),
        Closed::Torus => bounds.push(torus_bound(w, em, fi, surf, sense)),
        Closed::No => {
            if let Some(sm) = em.plan.seams.get(&fi) {
                bounds.push(seam_bound(w, em, f, sm));
            } else {
                let outer = if matches!(surf, Surface::Plane(_)) || f.loops.len() == 1 { Some(outer_loop(s, &f.loops)) } else { None };
                for (li, l) in f.loops.iter().enumerate() {
                    let oes: Vec<usize> = l.iter().flat_map(|oe| em.oriented(w, oe)).collect();
                    let lp = w.add(format!("EDGE_LOOP('',({}))", ref_list(&oes)));
                    let kind = if outer == Some(li) { "FACE_OUTER_BOUND" } else { "FACE_BOUND" };
                    bounds.push(w.add(format!("{kind}('',#{lp},.T.)")));
                }
            }
        }
    }
    let sid = geometry::surface(w, surf).expect("planned faces have exact surfaces");
    w.add(format!("ADVANCED_FACE('',({}),#{sid},{})", ref_list(&bounds), flag(sense)))
}

/// Band between two full circles: one loop with a seam edge used twice.
fn seam_bound(w: &mut StepWriter, em: &mut Emitter, f: &crate::solid::Face, sm: &Seam) -> usize {
    let (e1, e2) = (sm.e1, sm.e2);
    let (p1, p2) = (em.plan.edges[e1].points[0], em.plan.edges[e2].points[0]);
    let v1 = em.vertex(w, VKey::Closed(e1), p1);
    let v2 = em.vertex(w, VKey::Closed(e2), p2);
    let l = match &sm.geom {
        SeamGeom::Line => geometry::line(w, p1, p2),
        SeamGeom::Arc { center, normal, radius } => geometry::circle(w, *center, *normal, p1 - *center, *radius),
    };
    let seam = w.add(format!("EDGE_CURVE('',#{v1},#{v2},#{l},.T.)"));
    let fwd = |li: usize| f.loops[li][0].forward;
    let (c1, c2) = (em.edge_curve(w, e1), em.edge_curve(w, e2));
    // Loop order: circle 1, seam up, circle 2, seam down.
    let (first, second) = if f.loops[0][0].edge == e1 { (0, 1) } else { (1, 0) };
    let oes = [
        w.add(format!("ORIENTED_EDGE('',*,*,#{c1},{})", flag(fwd(first)))),
        w.add(format!("ORIENTED_EDGE('',*,*,#{seam},.T.)")),
        w.add(format!("ORIENTED_EDGE('',*,*,#{c2},{})", flag(fwd(second)))),
        w.add(format!("ORIENTED_EDGE('',*,*,#{seam},.F.)")),
    ];
    let lp = w.add(format!("EDGE_LOOP('',({}))", ref_list(&oes)));
    w.add(format!("FACE_OUTER_BOUND('',#{lp},.T.)"))
}

/// Full sphere: meridian seam from the south to the north pole, used twice.
fn sphere_bound(w: &mut StepWriter, em: &mut Emitter, fi: usize, surf: &Surface, sense: bool) -> usize {
    let Surface::Sphere { center, dir, ref_dir, radius } = surf else { unreachable!() };
    let d = dir.normalize();
    let e1 = (*ref_dir - d * ref_dir.dot(d)).normalize();
    let south = em.vertex(w, VKey::Special(fi, 0), *center - d * *radius);
    let north = em.vertex(w, VKey::Special(fi, 1), *center + d * *radius);
    let c = geometry::circle(w, *center, e1.cross(d), e1, *radius);
    let seam = w.add(format!("EDGE_CURVE('',#{south},#{north},#{c},.T.)"));
    let a = w.add(format!("ORIENTED_EDGE('',*,*,#{seam},.T.)"));
    let b = w.add(format!("ORIENTED_EDGE('',*,*,#{seam},.F.)"));
    let lp = w.add(format!("EDGE_LOOP('',(#{a},#{b}))"));
    w.add(format!("FACE_OUTER_BOUND('',#{lp},{})", flag(sense)))
}

/// Full torus: major circle (v = 0) and minor circle (u = 0) through one vertex.
fn torus_bound(w: &mut StepWriter, em: &mut Emitter, fi: usize, surf: &Surface, sense: bool) -> usize {
    let Surface::Torus { center, dir, ref_dir, major, minor } = surf else { unreachable!() };
    let d = dir.normalize();
    let e1 = (*ref_dir - d * ref_dir.dot(d)).normalize();
    let v = em.vertex(w, VKey::Special(fi, 0), *center + e1 * (major + minor));
    let cmaj = geometry::circle(w, *center, d, e1, major + minor);
    let cmin = geometry::circle(w, *center + e1 * *major, e1.cross(d), e1, *minor);
    let ea = w.add(format!("EDGE_CURVE('',#{v},#{v},#{cmaj},.T.)"));
    let eb = w.add(format!("EDGE_CURVE('',#{v},#{v},#{cmin},.T.)"));
    let oes = [
        w.add(format!("ORIENTED_EDGE('',*,*,#{ea},.T.)")),
        w.add(format!("ORIENTED_EDGE('',*,*,#{eb},.T.)")),
        w.add(format!("ORIENTED_EDGE('',*,*,#{ea},.F.)")),
        w.add(format!("ORIENTED_EDGE('',*,*,#{eb},.F.)")),
    ];
    let lp = w.add(format!("EDGE_LOOP('',({}))", ref_list(&oes)));
    w.add(format!("FACE_OUTER_BOUND('',#{lp},{})", flag(sense)))
}

/// A face written as planar triangles (edges shared through mesh indices).
fn facet_faces(w: &mut StepWriter, em: &mut Emitter, g: &Geo, fi: usize) -> Vec<usize> {
    let s = em.s;
    let mut out = Vec::new();
    for &t in g.face_triangles(fi) {
        let tri = s.mesh.triangles[t];
        if tri[0] == tri[1] || tri[1] == tri[2] || tri[0] == tri[2] {
            continue;
        }
        let ps = tri.map(|i| em.pos_of(i));
        let mut n = (ps[1] - ps[0]).cross(ps[2] - ps[0]);
        if n.length_squared() < 1e-300 {
            n = cad_core::any_perpendicular(ps[1] - ps[0]);
        }
        let oes: Vec<usize> = (0..3)
            .map(|k| {
                let (id, fwd) = em.seg_edge(w, tri[k], tri[(k + 1) % 3]);
                w.add(format!("ORIENTED_EDGE('',*,*,#{id},{})", flag(fwd)))
            })
            .collect();
        let lp = w.add(format!("EDGE_LOOP('',({}))", ref_list(&oes)));
        let b = w.add(format!("FACE_OUTER_BOUND('',#{lp},.T.)"));
        let ax = w.axis2(ps[0], n, ps[1] - ps[0]);
        let pl = w.add(format!("PLANE('',#{ax})"));
        out.push(w.add(format!("ADVANCED_FACE('',(#{b}),#{pl},.T.)")));
    }
    out
}

/// Index of the loop enclosing the largest area (Newell normal length).
fn outer_loop(s: &Solid, loops: &[Vec<OrientedEdge>]) -> usize {
    let area = |l: &Vec<OrientedEdge>| {
        let mut pts: Vec<DVec3> = Vec::new();
        for oe in l {
            let ep = &s.edges[oe.edge].points;
            let iter: Box<dyn Iterator<Item = DVec3>> =
                if oe.forward { Box::new(ep.iter().copied()) } else { Box::new(ep.iter().rev().copied()) };
            for p in iter {
                if pts.last().is_none_or(|&prev| (prev - p).length_squared() > 1e-24) {
                    pts.push(p);
                }
            }
        }
        if pts.len() > 1 && (pts[0] - *pts.last().unwrap()).length_squared() <= 1e-24 {
            pts.pop();
        }
        let mut n = DVec3::ZERO;
        for i in 0..pts.len() {
            n += pts[i].cross(pts[(i + 1) % pts.len()]);
        }
        n.length()
    };
    (0..loops.len()).max_by(|&a, &b| area(&loops[a]).total_cmp(&area(&loops[b]))).unwrap_or(0)
}
