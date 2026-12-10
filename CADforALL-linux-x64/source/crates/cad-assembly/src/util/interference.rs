//! Interference detection between instance meshes.
//!
//! Pairs are pre-filtered by world bounding boxes; candidate triangles are then
//! bucketed in a uniform grid over the overlap box and tested exactly.
//! Only crossing surfaces are detected (a part fully enclosed inside another
//! without surface crossings is not reported).

use super::tri_tri::triangles_intersect;
use crate::ids::InstanceId;
use cad_core::{BBox3, DMat4, DVec3};
use cad_mesh::Mesh;

pub struct InterferenceInput<'a> {
    pub instance: InstanceId,
    pub mesh: &'a Mesh,
    pub transform: DMat4,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interference {
    pub a: InstanceId,
    pub b: InstanceId,
    /// Number of intersecting triangle pairs found (capped at `MAX_HITS`).
    pub hits: usize,
}

const MAX_HITS: usize = 64;

struct World {
    tris: Vec<[DVec3; 3]>,
    boxes: Vec<BBox3>,
    bbox: BBox3,
}

fn to_world(m: &Mesh, t: &DMat4) -> World {
    let pos: Vec<DVec3> = m.positions.iter().map(|p| t.transform_point3(*p)).collect();
    let tris: Vec<[DVec3; 3]> = m.triangles.iter().map(|t| t.map(|i| pos[i as usize])).collect();
    let boxes: Vec<BBox3> = tris.iter().map(|t| BBox3::from_points(t.iter().copied())).collect();
    World { bbox: BBox3::from_points(pos.iter().copied()), tris, boxes }
}

/// All pairs of instances whose surfaces cross.
pub fn find_interferences(inputs: &[InterferenceInput]) -> Vec<Interference> {
    let worlds: Vec<World> = inputs.iter().map(|i| to_world(i.mesh, &i.transform)).collect();
    let mut out = Vec::new();
    for i in 0..worlds.len() {
        for j in i + 1..worlds.len() {
            let hits = pair_hits(&worlds[i], &worlds[j]);
            if hits > 0 {
                out.push(Interference { a: inputs[i].instance, b: inputs[j].instance, hits });
            }
        }
    }
    out
}

fn intersect_box(a: &BBox3, b: &BBox3) -> BBox3 {
    BBox3 { min: a.min.max(b.min), max: a.max.min(b.max) }
}

fn pair_hits(a: &World, b: &World) -> usize {
    let scale = a.bbox.diagonal().max(b.bbox.diagonal()).max(1e-9);
    let eps = 1e-9 * scale;
    if !a.bbox.expanded(eps).intersects(&b.bbox) {
        return 0;
    }
    let region = intersect_box(&a.bbox, &b.bbox).expanded(eps);
    let ia: Vec<usize> = (0..a.tris.len()).filter(|&k| a.boxes[k].intersects(&region)).collect();
    let ib: Vec<usize> = (0..b.tris.len()).filter(|&k| b.boxes[k].intersects(&region)).collect();
    if ia.is_empty() || ib.is_empty() {
        return 0;
    }
    let grid = Grid::new(&region, ib.len());
    let mut cells: Vec<Vec<usize>> = vec![Vec::new(); grid.len()];
    for &k in &ib {
        grid.for_cells(&b.boxes[k], |c| cells[c].push(k));
    }
    let mut stamp = vec![usize::MAX; b.tris.len()];
    let mut hits = 0;
    for &ka in &ia {
        let mut found = false;
        grid.for_cells(&a.boxes[ka], |c| {
            for &kb in &cells[c] {
                if found || stamp[kb] == ka || !a.boxes[ka].intersects(&b.boxes[kb]) {
                    continue;
                }
                stamp[kb] = ka;
                found = triangles_intersect(&a.tris[ka], &b.tris[kb], eps);
            }
        });
        if found {
            hits += 1;
            if hits >= MAX_HITS {
                break;
            }
        }
    }
    hits
}

/// Uniform 3D grid over a box.
struct Grid {
    min: DVec3,
    cell: DVec3,
    n: [usize; 3],
}

impl Grid {
    fn new(b: &BBox3, items: usize) -> Grid {
        let res = ((items as f64).cbrt().ceil() as usize).clamp(1, 64);
        let size = b.size().max(DVec3::splat(1e-12));
        Grid { min: b.min, cell: size / res as f64, n: [res; 3] }
    }
    fn len(&self) -> usize {
        self.n[0] * self.n[1] * self.n[2]
    }
    fn coord(&self, p: DVec3, axis: usize) -> usize {
        let v = ((p[axis] - self.min[axis]) / self.cell[axis]).floor();
        (v.max(0.0) as usize).min(self.n[axis] - 1)
    }
    fn for_cells(&self, b: &BBox3, mut f: impl FnMut(usize)) {
        let lo = [0, 1, 2].map(|a| self.coord(b.min, a));
        let hi = [0, 1, 2].map(|a| self.coord(b.max, a));
        for z in lo[2]..=hi[2] {
            for y in lo[1]..=hi[1] {
                for x in lo[0]..=hi[0] {
                    f((z * self.n[1] + y) * self.n[0] + x);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn cube(size: f64) -> Mesh {
        let h = size / 2.0;
        let positions = (0..8)
            .map(|i| DVec3::new(if i & 1 == 0 { -h } else { h }, if i & 2 == 0 { -h } else { h }, if i & 4 == 0 { -h } else { h }))
            .collect();
        let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
        let mut triangles = Vec::new();
        for q in quads {
            triangles.push([q[0], q[1], q[2]]);
            triangles.push([q[0], q[2], q[3]]);
        }
        let face_ids = (0..12).map(|i| i / 2).collect();
        Mesh { positions, triangles, face_ids }
    }

    #[test]
    fn overlapping_cubes_interfere_touching_do_not() {
        let m = cube(10.0);
        let ids = [InstanceId(1), InstanceId(2), InstanceId(3)];
        let inputs = [
            InterferenceInput { instance: ids[0], mesh: &m, transform: DMat4::IDENTITY },
            InterferenceInput { instance: ids[1], mesh: &m, transform: DMat4::from_translation(DVec3::new(5.0, 3.0, 2.0)) },
            InterferenceInput { instance: ids[2], mesh: &m, transform: DMat4::from_translation(DVec3::new(-10.0, 0.0, 0.0)) },
        ];
        let r = find_interferences(&inputs);
        assert_eq!(r.len(), 1, "{r:?}");
        assert_eq!((r[0].a, r[0].b), (ids[0], ids[1]));
    }
}
