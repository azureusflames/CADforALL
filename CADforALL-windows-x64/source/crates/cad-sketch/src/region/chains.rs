//! Open / closed chain detection (curves joined at end points).

use super::ChainInfo;
use cad_core::DVec2;
use cad_geom::Curve2;

fn find(p: &mut [usize], mut i: usize) -> usize {
    while p[i] != i {
        p[i] = p[p[i]];
        i = p[i];
    }
    i
}

pub(crate) fn chains(curves: &[(u64, Curve2)], tol: f64) -> Vec<ChainInfo> {
    let mut verts: Vec<DVec2> = Vec::new();
    let mut vid = |p: DVec2| -> usize {
        if let Some(i) = verts.iter().position(|v| (*v - p).length() <= tol) {
            return i;
        }
        verts.push(p);
        verts.len() - 1
    };
    // (curve index, Some((v0, v1)) for open curves)
    let ends: Vec<Option<(usize, usize)>> =
        curves.iter().map(|(_, c)| if c.is_closed() { None } else { Some((vid(c.start()), vid(c.end()))) }).collect();
    let nv = verts.len();
    let mut parent: Vec<usize> = (0..curves.len()).collect();
    let mut first_at: Vec<Option<usize>> = vec![None; nv];
    let mut deg = vec![0usize; nv];
    for (i, e) in ends.iter().enumerate() {
        if let Some((a, b)) = e {
            for v in [*a, *b] {
                deg[v] += 1;
                match first_at[v] {
                    Some(j) => {
                        let (ra, rb) = (find(&mut parent, i), find(&mut parent, j));
                        parent[ra] = rb;
                    }
                    None => first_at[v] = Some(i),
                }
            }
        }
    }
    let mut groups: Vec<(usize, ChainInfo)> = Vec::new();
    for i in 0..curves.len() {
        let r = find(&mut parent, i);
        let closed_here = match ends[i] {
            None => true,
            Some((a, b)) => deg[a] >= 2 && deg[b] >= 2,
        };
        match groups.iter_mut().find(|(g, _)| *g == r) {
            Some((_, c)) => {
                c.entities.push(curves[i].0);
                c.closed &= closed_here;
            }
            None => groups.push((r, ChainInfo { entities: vec![curves[i].0], closed: closed_here })),
        }
    }
    groups.into_iter().map(|(_, mut c)| {
        c.entities.sort_unstable();
        c
    }).collect()
}
