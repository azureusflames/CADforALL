//! Which vertices get a corner blend, and how far each edge tool stops
//! short of the vertex (setback distance along the edge).

use super::section::Profile;
use super::station::{outward_normal, Chain, Station};
use crate::solid::Solid;
use cad_core::{cross2, DVec2, DVec3};
use cad_geom::Surface;

pub struct CornerPlan {
    pub vertex: usize,
    /// (chain index, at chain end?, setback distance).
    pub ends: Vec<(usize, bool, f64)>,
}

/// Tangent distance of a profile on topological face `face_id`.
fn tangent_distance(st: &Station, prof: Profile, face_id: usize) -> f64 {
    let left = st.f_l == face_id;
    match prof {
        Profile::Round(r) => r / (st.angle() / 2.0).tan(),
        Profile::Flat(dl, dr) => {
            if left {
                dl
            } else {
                dr
            }
        }
    }
}

/// Sample `(chord_arc_from_end, projected_offset_pt)` along `chain` on `face_id`.
fn offset_polyline_2d(
    chain: &Chain,
    profs: &[Profile],
    at_end: bool,
    face_id: usize,
    v_pos: DVec3,
    u_ax: DVec3,
    v_ax: DVec3,
) -> Vec<(f64, DVec2)> {
    let n = chain.stations.len();
    let mut out = Vec::with_capacity(n);
    let mut arc = 0.0;
    let mut prev_p = if at_end { chain.stations[n - 1].p } else { chain.stations[0].p };
    for step in 0..n {
        let idx = if at_end { n - 1 - step } else { step };
        let st = &chain.stations[idx];
        if st.f_l != face_id && st.f_r != face_id {
            break;
        }
        arc += (st.p - prev_p).length();
        prev_p = st.p;
        let t_dir = if st.f_l == face_id { st.t_l } else { st.t_r };
        let p3 = st.p + t_dir * tangent_distance(st, profs[idx], face_id) - v_pos;
        out.push((arc, DVec2::new(p3.dot(u_ax), p3.dot(v_ax))));
    }
    out
}

/// Arc-length setback along chain `i` where its offset curve on `face_id`
/// crosses chain `j`'s offset curve (projected to the corner tangent plane).
fn crossing_setback(
    s: &Solid,
    v_pos: DVec3,
    face_id: usize,
    ci: (&Chain, &[Profile], bool, DVec3),
    cj: (&Chain, &[Profile], bool),
) -> Option<f64> {
    let n_face = outward_normal(s, face_id, v_pos);
    let u_ax = (ci.3 - n_face * ci.3.dot(n_face)).normalize_or_zero();
    let v_ax = n_face.cross(u_ax).normalize_or_zero();
    if u_ax == DVec3::ZERO || v_ax == DVec3::ZERO {
        return None;
    }
    let pi = offset_polyline_2d(ci.0, ci.1, ci.2, face_id, v_pos, u_ax, v_ax);
    let pj = offset_polyline_2d(cj.0, cj.1, cj.2, face_id, v_pos, u_ax, v_ax);
    for wi in pi.windows(2) {
        let (a0, a1) = (wi[0].1, wi[1].1);
        let da = a1 - a0;
        for wj in pj.windows(2) {
            let (b0, b1) = (wj[0].1, wj[1].1);
            let db = b1 - b0;
            let denom = cross2(da, db);
            if denom.abs() <= 1e-12 {
                continue;
            }
            let t = cross2(b0 - a0, db) / denom;
            let u = cross2(b0 - a0, da) / denom;
            if (-1e-6..=1.0 + 1e-6).contains(&t) && (-1e-6..=1.0 + 1e-6).contains(&u) {
                return Some(wi[0].0 + (wi[1].0 - wi[0].0) * t.clamp(0.0, 1.0));
            }
        }
    }
    None
}

pub fn plan_corners(s: &Solid, chains: &[Chain], profiles: &[Vec<Profile>], setback: f64) -> Vec<CornerPlan> {
    let mut plans = Vec::new();
    for v in 0..s.vertices.len() {
        let degree = s.edges.iter().filter(|e| e.vertices.contains(&Some(v))).count();
        if degree != 3 {
            continue;
        }
        let mut ends: Vec<(usize, bool)> = Vec::new();
        for (ci, c) in chains.iter().enumerate() {
            if c.closed {
                continue;
            }
            for at_end in [false, true] {
                if c.ends[at_end as usize] == Some(v) {
                    ends.push((ci, at_end));
                }
            }
        }
        if ends.len() != 3 {
            continue;
        }
        let st = |&(ci, at_end): &(usize, bool)| -> (Station, Profile, DVec3) {
            let c = &chains[ci];
            let (st, p) = if at_end {
                (*c.stations.last().unwrap(), *profiles[ci].last().unwrap())
            } else {
                (c.stations[0], profiles[ci][0])
            };
            (st, p, if at_end { -st.d } else { st.d })
        };
        let data: Vec<(Station, Profile, DVec3)> = ends.iter().map(st).collect();
        let round = matches!(data[0].1, Profile::Round(_));
        if data.iter().any(|(st, p, _)| !st.convex() || matches!(p, Profile::Round(_)) != round) {
            continue;
        }
        let v_pos = s.vertices[v];
        let any_curved = data
            .iter()
            .flat_map(|(si, _, _)| [si.f_l, si.f_r])
            .any(|fid| !matches!(s.faces[fid].surface, Surface::Plane(_)));
        let margin = if any_curved { 1.02 } else { 1.0 };
        let mut out = Vec::new();
        for i in 0..3 {
            let (si, pi, di) = data[i];
            let mut d: f64 = 0.0;
            for j in 0..3 {
                if i == j {
                    continue;
                }
                let (sj, pj, dj) = data[j];
                // Shared face: the topological face both stations touch.
                let shared = [si.f_l, si.f_r].into_iter().find(|&f| sj.f_l == f || sj.f_r == f);
                let Some(f_shared) = shared else { continue };
                let cos = di.dot(dj).clamp(-1.0, 1.0);
                let sin = (1.0 - cos * cos).sqrt().max(1e-6);
                let (ti, tj) = (tangent_distance(&si, pi, f_shared), tangent_distance(&sj, pj, f_shared));
                let linear = (tj + ti * cos) / sin;
                let curved = crossing_setback(
                    s,
                    v_pos,
                    f_shared,
                    (&chains[ends[i].0], &profiles[ends[i].0], ends[i].1, di),
                    (&chains[ends[j].0], &profiles[ends[j].0], ends[j].1),
                );
                d = d.max(curved.unwrap_or(linear).max(linear) * margin);
            }
            out.push((ends[i].0, ends[i].1, d * setback));
        }
        plans.push(CornerPlan { vertex: v, ends: out });
    }
    // Drop corners whose trims would eat a chain.
    loop {
        let mut trim = vec![0.0; chains.len()];
        for p in &plans {
            for &(ci, _, d) in &p.ends {
                trim[ci] += d;
            }
        }
        let bad = plans.iter().position(|p| p.ends.iter().any(|&(ci, _, _)| trim[ci] >= chains[ci].length() * 0.98));
        match bad {
            Some(i) => {
                plans.remove(i);
            }
            None => break,
        }
    }
    plans
}
