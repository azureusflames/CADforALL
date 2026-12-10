//! Vertex blends where three convex fillets (or chamfers) meet.
//!
//! The edge tools stop at setback stations (planes perpendicular to each
//! edge); a corner piece closes the gap. It is bounded by the three end
//! sections (shared exactly with the edge tools, so the pieces concatenate
//! into one closed tool without a boolean), the faces pushed out by
//! `delta`, small walls where neighbouring arcs end apart (unequal radii /
//! setback) and the blend patch: a spherical triangle when the three arcs
//! lie on one sphere (equal radii), otherwise a radial fill (faceted).

use super::patch::{radial_fill, sphere_triangle};
use super::section::Profile;
use super::station::Station;
use crate::ops::linsolve::min_norm_offset;
use crate::solid::FaceDef;
use cad_core::{DVec3, FaceTag, Plane, Role};
use cad_geom::Surface;
use cad_mesh::Mesh;
use std::collections::HashMap;

/// One chain end arriving at the corner vertex.
pub struct CornerEnd {
    /// Section points `[K, A+, A, arc.., B, B+]` at the setback station.
    pub sec: Vec<DVec3>,
    /// Rolling-ball centre (rounds) / chamfer midpoint.
    pub centre: DVec3,
    pub station: Station,
    pub profile: Profile,
    pub edge_hash: u64,
}

pub struct CornerPiece {
    pub defs: Vec<FaceDef>,
    pub mesh: Mesh,
}

/// Build the corner piece at vertex `v` (open where the end sections are).
pub fn corner_piece(v: DVec3, ends: &[CornerEnd], delta: f64, feature: u64, role: Role) -> Option<CornerPiece> {
    if ends.len() != 3 {
        return None;
    }
    // Faces = distinct normals.
    let mut normals: Vec<DVec3> = Vec::new();
    let face_of = |n: DVec3, normals: &mut Vec<DVec3>| -> usize {
        if let Some(i) = normals.iter().position(|m| m.dot(n) > 1.0 - 1e-6) {
            i
        } else {
            normals.push(n);
            normals.len() - 1
        }
    };
    let mut ef: Vec<(usize, usize)> = Vec::new(); // (face of A, face of B)
    for e in ends {
        let a = face_of(e.station.n_l, &mut normals);
        let b = face_of(e.station.n_r, &mut normals);
        if a == b {
            return None;
        }
        ef.push((a, b));
    }
    if normals.len() != 3 {
        return None;
    }
    // Cycle the ends: each next end starts on the face the previous ended on.
    let mut order: Vec<(usize, bool)> = vec![(0, true)];
    let mut cur_face = ef[0].1;
    for _ in 0..2 {
        let (last, _) = *order.last().unwrap();
        let next = (0..3).find(|&i| i != last && !order.iter().any(|o| o.0 == i) && (ef[i].0 == cur_face || ef[i].1 == cur_face))?;
        let fwd = ef[next].0 == cur_face;
        cur_face = if fwd { ef[next].1 } else { ef[next].0 };
        order.push((next, fwd));
    }
    if cur_face != ef[0].0 {
        return None;
    }
    let q = ends[0].sec.len();
    let arc = |i: usize, fwd: bool| -> Vec<DVec3> {
        let s = &ends[i].sec;
        let mut a: Vec<DVec3> = s[2..q - 1].to_vec();
        if !fwd {
            a.reverse();
        }
        a
    };
    // Plus points: (start, end) of each oriented arc.
    let plus = |i: usize, fwd: bool| -> (DVec3, DVec3) {
        let s = &ends[i].sec;
        if fwd { (s[1], s[q - 1]) } else { (s[q - 1], s[1]) }
    };
    let arcs: Vec<Vec<DVec3>> = order.iter().map(|&(i, f)| arc(i, f)).collect();
    let size = ends.iter().map(|e| e.profile.size()).fold(0.0, f64::max);
    let tol = size * 1e-9 + 1e-12;
    let meet = (0..3).all(|k| (arcs[k].last().unwrap() - arcs[(k + 1) % 3][0]).length() <= tol);
    let round = ends.iter().all(|e| matches!(e.profile, Profile::Round(_)));
    let sphere = round
        && meet
        && ends.iter().all(|e| (e.centre - ends[0].centre).length() <= tol && e.profile == ends[0].profile)
        && arcs.iter().all(|a| a.len() == arcs[0].len());
    let hash = ends.iter().fold(0u64, |h, e| h ^ e.edge_hash.rotate_left(7));
    let mut defs = vec![
        FaceDef::new(FaceTag::new(feature, role, hash, 0), Surface::Faceted),
        FaceDef::new(FaceTag::new(feature, role, hash, 2001), Surface::Faceted),
        FaceDef::new(FaceTag::new(feature, role, hash, 2002), Surface::Faceted), // caps (dropped)
    ];
    let mut b = PieceBuilder::default();
    // Patch.
    let (ppos, ptri) = if sphere {
        let r = ends[0].profile.size();
        defs[0].surface = Surface::sphere(ends[0].centre, r);
        sphere_triangle(ends[0].centre, r, &arcs[0], &arcs[1], &arcs[2])
    } else {
        let mut boundary: Vec<DVec3> = Vec::new();
        for a in &arcs {
            for p in a {
                if boundary.last().is_none_or(|l: &DVec3| (*l - *p).length() > tol) {
                    boundary.push(*p);
                }
            }
        }
        if (boundary[0] - *boundary.last().unwrap()).length() <= tol {
            boundary.pop();
        }
        let mean = boundary.iter().copied().sum::<DVec3>() / boundary.len() as f64;
        let (apex, centre) = if round {
            let c = ends.iter().map(|e| e.centre).sum::<DVec3>() / 3.0;
            let r = ends.iter().map(|e| e.profile.size()).sum::<f64>() / 3.0;
            (c + (mean - c).normalize_or_zero() * r, Some(c))
        } else {
            (mean, None)
        };
        if !round && let Some(pl) = fit_plane(&boundary, tol * 100.0) {
            defs[0].surface = Surface::Plane(pl);
        }
        radial_fill(&boundary, apex, centre, if round { (arcs[0].len() / 2).max(2) } else { 1 })
    };
    let ids: Vec<u32> = ppos.iter().map(|p| b.vertex(*p)).collect();
    for t in ptri {
        b.tri([ids[t[0]], ids[t[1]], ids[t[2]]], 0);
    }
    // Pushed faces and walls.
    let vplus = v + min_norm_offset(&normals.iter().map(|n| (*n, delta)).collect::<Vec<_>>());
    for k in 0..3 {
        let (i, fi) = order[k];
        let (j, fj) = order[(k + 1) % 3];
        let p_end = *arcs[k].last().unwrap();
        let p_next = arcs[(k + 1) % 3][0];
        let (_, plus_end) = plus(i, fi);
        let (plus_next, _) = plus(j, fj);
        let (ci, cj) = (ends[i].sec[0], ends[j].sec[0]);
        let poly = [plus_end, ci, vplus, cj, plus_next];
        b.fan(&poly, 1);
        if (p_end - p_next).length() > tol {
            b.fan(&[p_end, p_next, plus_next, plus_end], 1);
        }
    }
    // Caps (for orientation only).
    for e in ends {
        b.fan(&e.sec, 2);
    }
    let mut mesh = b.finish(tol);
    super::orient::orient_consistently(&mut mesh);
    if mesh.volume() < 0.0 {
        for t in &mut mesh.triangles {
            t.swap(1, 2);
        }
    }
    let keep: Vec<usize> = (0..mesh.triangles.len()).filter(|&i| mesh.face_ids[i] != 2).collect();
    mesh.triangles = keep.iter().map(|&i| mesh.triangles[i]).collect();
    mesh.face_ids = keep.iter().map(|&i| mesh.face_ids[i]).collect();
    defs.truncate(2);
    Some(CornerPiece { defs, mesh })
}

/// Plane through all points within `tol`, if any.
fn fit_plane(pts: &[DVec3], tol: f64) -> Option<Plane> {
    let c = pts.iter().copied().sum::<DVec3>() / pts.len() as f64;
    let mut n = DVec3::ZERO;
    for i in 0..pts.len() {
        n += (pts[i] - c).cross(pts[(i + 1) % pts.len()] - c);
    }
    let n = n.normalize_or_zero();
    if n == DVec3::ZERO {
        return None;
    }
    pts.iter().all(|p| (*p - c).dot(n).abs() <= tol).then(|| Plane::from_normal(c, n))
}

/// Collects welded vertices and labelled triangles.
#[derive(Default)]
struct PieceBuilder {
    pos: Vec<DVec3>,
    map: HashMap<[u64; 3], u32>,
    tris: Vec<[u32; 3]>,
    fids: Vec<u32>,
}

impl PieceBuilder {
    fn vertex(&mut self, p: DVec3) -> u32 {
        let key = [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()];
        if let Some(&i) = self.map.get(&key) {
            return i;
        }
        let i = self.pos.len() as u32;
        self.pos.push(p);
        self.map.insert(key, i);
        i
    }
    fn tri(&mut self, t: [u32; 3], f: u32) {
        if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
            self.tris.push(t);
            self.fids.push(f);
        }
    }
    fn fan(&mut self, poly: &[DVec3], f: u32) {
        let ids: Vec<u32> = poly.iter().map(|p| self.vertex(*p)).collect();
        for k in 1..ids.len() - 1 {
            self.tri([ids[0], ids[k], ids[k + 1]], f);
        }
    }
    fn finish(self, tol: f64) -> Mesh {
        let (positions, triangles, kept) = crate::solid::weld::weld_mesh(&self.pos, &self.tris, tol);
        let face_ids = kept.iter().map(|&i| self.fids[i]).collect();
        Mesh { positions, triangles, face_ids }
    }
}
