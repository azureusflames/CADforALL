//! Axis-aligned bounding-box tree over items (usually mesh triangles).
//!
//! Build with [`Bvh::build`] (any boxes) or [`Bvh::from_mesh`]; query with
//! [`Bvh::query_box`], [`Bvh::overlapping_pairs`], [`Bvh::ray_cast`] and
//! [`Bvh::nearest`].

mod build;
mod nearest;
mod overlap;
mod ray;

use crate::Mesh;
use cad_core::BBox3;

/// One tree node. Leaves have `count > 0` and reference
/// `items[start..start+count]`; inner nodes have children `start` and `start+1`.
#[derive(Clone, Debug)]
pub(crate) struct Node {
    pub bbox: BBox3,
    pub start: u32,
    pub count: u32,
}

/// AABB tree. Item ids are the indices of the boxes passed to [`Bvh::build`].
#[derive(Clone, Debug, Default)]
pub struct Bvh {
    pub(crate) nodes: Vec<Node>,
    pub(crate) items: Vec<u32>,
    pub(crate) boxes: Vec<BBox3>,
}

impl Bvh {
    /// Tree over the triangles of `mesh`; boxes are padded by `pad`.
    pub fn from_mesh_padded(mesh: &Mesh, pad: f64) -> Bvh {
        let boxes: Vec<BBox3> = (0..mesh.triangles.len())
            .map(|i| BBox3::from_points(mesh.triangle(i)).expanded(pad))
            .collect();
        Bvh::build(boxes)
    }

    /// Tree over the triangles of `mesh` with a tiny relative padding.
    pub fn from_mesh(mesh: &Mesh) -> Bvh {
        let pad = mesh.bbox().diagonal() * 1e-9;
        Bvh::from_mesh_padded(mesh, pad)
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Bounding box of everything in the tree.
    pub fn bbox(&self) -> BBox3 {
        self.nodes.first().map(|n| n.bbox).unwrap_or(BBox3::EMPTY)
    }

    /// Box of item `i` as stored in the tree.
    pub fn item_box(&self, i: u32) -> BBox3 {
        self.boxes[i as usize]
    }

    /// Calls `f` for every item whose box intersects `b`.
    pub fn query_box(&self, b: &BBox3, mut f: impl FnMut(u32)) {
        if self.nodes.is_empty() {
            return;
        }
        let mut stack = vec![0u32];
        while let Some(ni) = stack.pop() {
            let n = &self.nodes[ni as usize];
            if !n.bbox.intersects(b) {
                continue;
            }
            if n.count > 0 {
                for &it in &self.items[n.start as usize..(n.start + n.count) as usize] {
                    if self.boxes[it as usize].intersects(b) {
                        f(it);
                    }
                }
            } else {
                stack.push(n.start);
                stack.push(n.start + 1);
            }
        }
    }

    /// Items whose box intersects `b`, collected.
    pub fn items_in_box(&self, b: &BBox3) -> Vec<u32> {
        let mut v = Vec::new();
        self.query_box(b, |i| v.push(i));
        v
    }
}
