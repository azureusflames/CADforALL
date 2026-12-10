//! Small median-split BVH over the triangles of one mesh, for CPU ray picking.

use super::ray::{ray_aabb, ray_triangle};
use cad_core::DVec3;
use cad_mesh::Mesh;

const LEAF_SIZE: usize = 8;

#[derive(Clone, Debug)]
struct Node {
    min: DVec3,
    max: DVec3,
    /// Leaf: range into `tris`; inner: `left` child index (right = left + 1 is not
    /// guaranteed, so both are stored).
    start: u32,
    count: u32,
    left: u32,
    right: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Bvh {
    nodes: Vec<Node>,
    tris: Vec<u32>,
}

/// Closest hit: (distance, triangle index).
pub type Hit = (f64, usize);

impl Bvh {
    pub fn build(mesh: &Mesh) -> Self {
        let n = mesh.triangles.len();
        let mut bvh = Bvh { nodes: Vec::with_capacity(n / 2 + 1), tris: (0..n as u32).collect() };
        if n == 0 {
            return bvh;
        }
        let centroids: Vec<DVec3> = (0..n).map(|i| {
            let [a, b, c] = mesh.triangle(i);
            (a + b + c) / 3.0
        }).collect();
        bvh.build_node(mesh, &centroids, 0, n);
        bvh
    }

    fn bounds(&self, mesh: &Mesh, start: usize, end: usize) -> (DVec3, DVec3) {
        let mut min = DVec3::splat(f64::INFINITY);
        let mut max = DVec3::splat(f64::NEG_INFINITY);
        for &t in &self.tris[start..end] {
            for p in mesh.triangle(t as usize) {
                min = min.min(p);
                max = max.max(p);
            }
        }
        (min, max)
    }

    fn build_node(&mut self, mesh: &Mesh, cent: &[DVec3], start: usize, end: usize) -> u32 {
        let (min, max) = self.bounds(mesh, start, end);
        let idx = self.nodes.len() as u32;
        self.nodes.push(Node { min, max, start: start as u32, count: (end - start) as u32, left: 0, right: 0 });
        if end - start <= LEAF_SIZE {
            return idx;
        }
        let ext = max - min;
        let axis = if ext.x >= ext.y && ext.x >= ext.z { 0 } else if ext.y >= ext.z { 1 } else { 2 };
        let mid = (start + end) / 2;
        self.tris[start..end].select_nth_unstable_by(mid - start, |a, b| {
            cent[*a as usize][axis].partial_cmp(&cent[*b as usize][axis]).unwrap_or(std::cmp::Ordering::Equal)
        });
        let l = self.build_node(mesh, cent, start, mid);
        let r = self.build_node(mesh, cent, mid, end);
        let node = &mut self.nodes[idx as usize];
        node.count = 0;
        node.left = l;
        node.right = r;
        idx
    }

    /// Closest triangle hit along the ray.
    pub fn raycast(&self, mesh: &Mesh, o: DVec3, d: DVec3) -> Option<Hit> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv = DVec3::ONE / d;
        let mut best: Option<Hit> = None;
        let mut stack = vec![0u32];
        while let Some(i) = stack.pop() {
            let n = &self.nodes[i as usize];
            let Some(t_box) = ray_aabb(o, inv, n.min, n.max) else { continue };
            if best.is_some_and(|(bt, _)| t_box > bt) {
                continue;
            }
            if n.count > 0 {
                for &t in &self.tris[n.start as usize..(n.start + n.count) as usize] {
                    let [a, b, c] = mesh.triangle(t as usize);
                    if let Some(dist) = ray_triangle(o, d, a, b, c)
                        && best.is_none_or(|(bt, _)| dist < bt) {
                            best = Some((dist, t as usize));
                        }
                }
            } else {
                stack.push(n.left);
                stack.push(n.right);
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::demo::{box_with_hole_mesh, faces};

    fn brute(mesh: &Mesh, o: DVec3, d: DVec3) -> Option<Hit> {
        (0..mesh.triangles.len())
            .filter_map(|i| {
                let [a, b, c] = mesh.triangle(i);
                ray_triangle(o, d, a, b, c).map(|t| (t, i))
            })
            .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap())
    }

    #[test]
    fn matches_brute_force() {
        let m = box_with_hole_mesh();
        let bvh = Bvh::build(&m);
        for i in 0..50 {
            let x = -35.0 + i as f64 * 1.4;
            let o = DVec3::new(x, 3.0 + i as f64 * 0.3, 100.0);
            let d = DVec3::new(0.05, -0.02, -1.0).normalize();
            let a = bvh.raycast(&m, o, d).map(|h| (h.0 * 1e6).round());
            let b = brute(&m, o, d).map(|h| (h.0 * 1e6).round());
            assert_eq!(a, b, "ray {i}");
        }
    }

    #[test]
    fn hole_is_empty_from_above() {
        let m = box_with_hole_mesh();
        let bvh = Bvh::build(&m);
        assert!(bvh.raycast(&m, DVec3::new(0.0, 0.0, 100.0), DVec3::NEG_Z).is_none());
        let (_, t) = bvh.raycast(&m, DVec3::new(20.0, 0.0, 100.0), DVec3::NEG_Z).unwrap();
        assert_eq!(m.face_ids[t], faces::TOP);
    }
}
