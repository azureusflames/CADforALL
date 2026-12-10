//! Decomposition of the system into independent clusters of parameters.

use super::system::System;

/// Independent sub-problem: equation blocks and the free parameters they touch.
#[derive(Clone, Debug, Default)]
pub(crate) struct Cluster {
    pub blocks: Vec<usize>,
    pub cols: Vec<usize>,
}

fn find(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// Returns the clusters and the blocks that depend on no free parameter.
pub(crate) fn clusters(sys: &System) -> (Vec<Cluster>, Vec<usize>) {
    let n = sys.keys.len();
    let mut parent: Vec<usize> = (0..n).collect();
    let mut constant = Vec::new();
    for (bi, b) in sys.blocks.iter().enumerate() {
        let free: Vec<usize> = b.deps.iter().copied().filter(|p| !sys.fixed[*p]).collect();
        if free.is_empty() {
            constant.push(bi);
            continue;
        }
        let r0 = find(&mut parent, free[0]);
        for &p in &free[1..] {
            let r = find(&mut parent, p);
            parent[r] = r0;
        }
    }
    let mut root_to_cluster = vec![usize::MAX; n];
    let mut out: Vec<Cluster> = Vec::new();
    for p in (0..n).filter(|p| !sys.fixed[*p]) {
        let r = find(&mut parent, p);
        if root_to_cluster[r] == usize::MAX {
            root_to_cluster[r] = out.len();
            out.push(Cluster::default());
        }
        out[root_to_cluster[r]].cols.push(p);
    }
    for (bi, b) in sys.blocks.iter().enumerate() {
        if let Some(p) = b.deps.iter().copied().find(|p| !sys.fixed[*p]) {
            let r = find(&mut parent, p);
            out[root_to_cluster[r]].blocks.push(bi);
        }
    }
    (out, constant)
}
