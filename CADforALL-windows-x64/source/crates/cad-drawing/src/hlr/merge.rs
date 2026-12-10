//! Collinear overlap removal between line pieces of different priority, and
//! chaining of the survivors into polylines.

use cad_core::DVec2;
use std::collections::HashMap;
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub a: DVec2,
    pub b: DVec2,
    /// 0 = visible edge, 1 = visible silhouette, 2 = hidden. Lower wins.
    pub prio: u8,
}

struct Keyed {
    theta: f64,
    offset: f64,
    idx: usize,
}

/// Union intervals per priority within collinear clusters; lower priorities
/// remove overlapping parts of higher ones. Returns segments per priority.
pub fn merge_pieces(pieces: &[Piece], ang_tol: f64, tol: f64) -> [Vec<[DVec2; 2]>; 3] {
    let mut keyed: Vec<Keyed> = pieces
        .iter()
        .enumerate()
        .filter(|(_, p)| (p.b - p.a).length() > tol)
        .map(|(idx, p)| {
            let d = p.b - p.a;
            let mut theta = d.y.atan2(d.x).rem_euclid(PI);
            if theta > PI - ang_tol {
                theta -= PI;
            }
            let n = DVec2::new(-theta.sin(), theta.cos());
            Keyed { theta, offset: n.dot(p.a), idx }
        })
        .collect();
    keyed.sort_by(|a, b| a.theta.total_cmp(&b.theta));
    let mut out: [Vec<[DVec2; 2]>; 3] = Default::default();
    let mut i = 0;
    while i < keyed.len() {
        let mut j = i + 1;
        while j < keyed.len() && keyed[j].theta - keyed[j - 1].theta <= ang_tol {
            j += 1;
        }
        let group = &mut keyed[i..j];
        group.sort_by(|a, b| a.offset.total_cmp(&b.offset));
        let mut k = 0;
        while k < group.len() {
            let mut m = k + 1;
            while m < group.len() && group[m].offset - group[m - 1].offset <= tol {
                m += 1;
            }
            merge_cluster(pieces, &group[k..m], tol, &mut out);
            k = m;
        }
        i = j;
    }
    out
}

fn merge_cluster(pieces: &[Piece], cluster: &[Keyed], tol: f64, out: &mut [Vec<[DVec2; 2]>; 3]) {
    let theta = cluster[0].theta;
    let d = DVec2::new(theta.cos(), theta.sin());
    let n = DVec2::new(-d.y, d.x);
    let offset = cluster.iter().map(|k| k.offset).sum::<f64>() / cluster.len() as f64;
    let mut covered: Vec<(f64, f64)> = Vec::new();
    for prio in 0..3u8 {
        let mut iv: Vec<(f64, f64)> = cluster
            .iter()
            .map(|k| &pieces[k.idx])
            .filter(|p| p.prio == prio)
            .map(|p| {
                let (s0, s1) = (p.a.dot(d), p.b.dot(d));
                (s0.min(s1), s0.max(s1))
            })
            .collect();
        let merged = union(&mut iv, tol);
        for &(s0, s1) in &merged {
            for (a, b) in subtract((s0, s1), &covered, tol) {
                out[prio as usize].push([n * offset + d * a, n * offset + d * b]);
            }
        }
        covered.extend(merged);
        covered = union(&mut covered, tol);
    }
}

fn union(iv: &mut [(f64, f64)], tol: f64) -> Vec<(f64, f64)> {
    iv.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for &(a, b) in iv.iter() {
        match out.last_mut() {
            Some(last) if a <= last.1 + tol => last.1 = last.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}

/// `(a, b)` minus sorted disjoint `cover` intervals; drops slivers ≤ tol.
fn subtract(iv: (f64, f64), cover: &[(f64, f64)], tol: f64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    let mut cur = iv.0;
    for &(c0, c1) in cover {
        if c1 <= cur || c0 >= iv.1 {
            continue;
        }
        if c0 > cur + tol {
            out.push((cur, c0));
        }
        cur = cur.max(c1);
    }
    if iv.1 > cur + tol {
        out.push((cur, iv.1));
    }
    out
}

/// Chain segments sharing end points into polylines, continuing only through
/// gentle turns (< `max_turn` radians) so corners stay separate lines.
pub fn chain(segs: &[[DVec2; 2]], tol: f64, max_turn: f64) -> Vec<Vec<DVec2>> {
    let key = |p: DVec2| ((p.x / tol).round() as i64, (p.y / tol).round() as i64);
    let mut at: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, s) in segs.iter().enumerate() {
        at.entry(key(s[0])).or_default().push(i);
        at.entry(key(s[1])).or_default().push(i);
    }
    let mut used = vec![false; segs.len()];
    let mut out = Vec::new();
    for start in 0..segs.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let mut pts = vec![segs[start][0], segs[start][1]];
        for forward in [true, false] {
            if !forward {
                pts.reverse();
            }
            loop {
                let n = pts.len();
                let (prev, end) = (pts[n - 2], pts[n - 1]);
                let dir = (end - prev).normalize();
                let next = at.get(&key(end)).and_then(|c| {
                    c.iter()
                        .filter(|&&i| !used[i])
                        .map(|&i| {
                            let s = segs[i];
                            let far = if key(s[0]) == key(end) { s[1] } else { s[0] };
                            (i, far, dir.angle_to((far - end).normalize()).abs())
                        })
                        .filter(|c| c.2 < max_turn)
                        .min_by(|a, b| a.2.total_cmp(&b.2))
                });
                let Some((i, far, _)) = next else { break };
                used[i] = true;
                pts.push(far);
            }
        }
        out.push(pts);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn visible_removes_coincident_hidden() {
        let p = |a: (f64, f64), b: (f64, f64), prio| Piece { a: DVec2::new(a.0, a.1), b: DVec2::new(b.0, b.1), prio };
        let pieces = [p((0.0, 0.0), (5.0, 0.0), 0), p((4.0, 0.0), (10.0, 0.0), 0), p((10.0, 0.0), (0.0, 0.0), 2), p((0.0, 1.0), (3.0, 1.0), 2)];
        let r = merge_pieces(&pieces, 1e-9, 1e-9);
        assert_eq!(r[0].len(), 1);
        assert_eq!(r[2].len(), 1);
        assert!((r[2][0][0].y - 1.0).abs() < 1e-12);
    }
    #[test]
    fn chain_keeps_corners() {
        let s = |a: (f64, f64), b: (f64, f64)| [DVec2::new(a.0, a.1), DVec2::new(b.0, b.1)];
        let segs = [s((0.0, 0.0), (1.0, 0.0)), s((1.0, 0.0), (2.0, 0.1)), s((2.0, 0.1), (2.0, 5.0))];
        let c = chain(&segs, 1e-9, 0.6);
        assert_eq!(c.len(), 2);
    }
}
