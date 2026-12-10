//! Which vertices get a corner blend, and how far each edge tool stops
//! short of the vertex (setback distance along the edge).

use super::section::Profile;
use super::station::{Chain, Station};
use crate::solid::Solid;
use cad_core::DVec3;

pub struct CornerPlan {
    pub vertex: usize,
    /// (chain index, at chain end?, setback distance).
    pub ends: Vec<(usize, bool, f64)>,
}

/// Tangent distance of a profile on the face with outward normal `n`.
fn tangent_distance(st: &Station, prof: Profile, n: DVec3) -> f64 {
    let left = st.n_l.dot(n) > st.n_r.dot(n);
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
        let mut out = Vec::new();
        for i in 0..3 {
            let (si, pi, di) = data[i];
            let mut d: f64 = 0.0;
            for j in 0..3 {
                if i == j {
                    continue;
                }
                let (sj, pj, dj) = data[j];
                // Shared face: the normal both stations have.
                let shared = [si.n_l, si.n_r]
                    .into_iter()
                    .find(|n| sj.n_l.dot(*n) > 1.0 - 1e-6 || sj.n_r.dot(*n) > 1.0 - 1e-6);
                let Some(n) = shared else { continue };
                let cos = di.dot(dj).clamp(-1.0, 1.0);
                let sin = (1.0 - cos * cos).sqrt().max(1e-6);
                let (ti, tj) = (tangent_distance(&si, pi, n), tangent_distance(&sj, pj, n));
                d = d.max((tj + ti * cos) / sin);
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
