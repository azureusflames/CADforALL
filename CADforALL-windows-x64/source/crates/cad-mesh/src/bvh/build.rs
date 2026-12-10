//! Top-down median-split construction.

use super::{Bvh, Node};
use cad_core::BBox3;

const LEAF_SIZE: usize = 4;

impl Bvh {
    /// Builds a tree over arbitrary boxes (item id = index in `boxes`).
    pub fn build(boxes: Vec<BBox3>) -> Bvh {
        let mut items: Vec<u32> = (0..boxes.len() as u32).collect();
        let mut nodes = Vec::with_capacity(boxes.len().max(1) * 2 / LEAF_SIZE + 1);
        if !boxes.is_empty() {
            let centers: Vec<_> = boxes.iter().map(|b| b.center()).collect();
            nodes.push(Node { bbox: BBox3::EMPTY, start: 0, count: 0 });
            build_node(&boxes, &centers, &mut items, &mut nodes, 0, 0, boxes.len());
        }
        Bvh { nodes, items, boxes }
    }
}

fn build_node(
    boxes: &[BBox3],
    centers: &[cad_core::DVec3],
    items: &mut [u32],
    nodes: &mut Vec<Node>,
    ni: usize,
    lo: usize,
    hi: usize,
) {
    let mut bb = BBox3::EMPTY;
    let mut cb = BBox3::EMPTY;
    for &it in &items[lo..hi] {
        bb = bb.union(&boxes[it as usize]);
        cb.extend(centers[it as usize]);
    }
    nodes[ni].bbox = bb;
    let n = hi - lo;
    let size = cb.size();
    if n <= LEAF_SIZE || size.max_element() <= 0.0 {
        nodes[ni].start = lo as u32;
        nodes[ni].count = n as u32;
        return;
    }
    let axis = if size.x >= size.y && size.x >= size.z {
        0
    } else if size.y >= size.z {
        1
    } else {
        2
    };
    let mid = lo + n / 2;
    items[lo..hi].select_nth_unstable_by(n / 2, |&a, &b| {
        centers[a as usize][axis].total_cmp(&centers[b as usize][axis])
    });
    let left = nodes.len();
    nodes.push(Node { bbox: BBox3::EMPTY, start: 0, count: 0 });
    nodes.push(Node { bbox: BBox3::EMPTY, start: 0, count: 0 });
    nodes[ni].start = left as u32;
    nodes[ni].count = 0;
    build_node(boxes, centers, items, nodes, left, lo, mid);
    build_node(boxes, centers, items, nodes, left + 1, mid, hi);
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_core::DVec3;

    #[test]
    fn query_finds_all_overlaps() {
        let boxes: Vec<BBox3> = (0..100)
            .map(|i| {
                let p = DVec3::new(i as f64, (i % 7) as f64, 0.0);
                BBox3 { min: p, max: p + DVec3::splat(0.5) }
            })
            .collect();
        let bvh = Bvh::build(boxes.clone());
        let q = BBox3 { min: DVec3::new(10.2, -1.0, -1.0), max: DVec3::new(20.1, 10.0, 1.0) };
        let mut got = bvh.items_in_box(&q);
        got.sort();
        let want: Vec<u32> = (0..100u32).filter(|&i| boxes[i as usize].intersects(&q)).collect();
        assert_eq!(got, want);
    }
}
