//! Plane sections: intersect a mesh with a plane into polylines.
//!
//! Vertices exactly on the plane are treated as lying on the positive side
//! (symbolic perturbation), so every crossing is well defined and chains
//! close up for closed meshes. Loops are oriented counter-clockwise around
//! material when seen from the plane normal (holes are clockwise).

use crate::Mesh;
use cad_core::{DVec2, DVec3, Plane};
use std::collections::{BTreeMap, HashMap};

/// One section polyline. `face_ids[i]` is the face id of the triangle that
/// produced segment `points[i] -> points[i+1]` (wrapping for closed loops).
#[derive(Clone, Debug, PartialEq)]
pub struct SectionPolyline {
    pub points: Vec<DVec3>,
    pub face_ids: Vec<u32>,
    pub closed: bool,
}

impl SectionPolyline {
    /// Points in the plane's local 2D frame.
    pub fn to_2d(&self, plane: &Plane) -> Vec<DVec2> {
        self.points.iter().map(|&p| plane.to_local(p)).collect()
    }
    /// Signed area in the plane's frame (positive = counter-clockwise).
    pub fn signed_area(&self, plane: &Plane) -> f64 {
        let p = self.to_2d(plane);
        let n = p.len();
        (0..n).map(|i| cad_core::cross2(p[i], p[(i + 1) % n])).sum::<f64>() * 0.5
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
enum Key {
    V(u32),
    E(u32, u32),
}

/// Sections `mesh` with `plane`.
pub fn section(mesh: &Mesh, plane: &Plane) -> Vec<SectionPolyline> {
    let tol = mesh.bbox().diagonal() * 1e-12;
    let d: Vec<f64> = mesh.positions.iter().map(|&p| plane.signed_distance(p)).collect();
    let pos = |v: u32| d[v as usize] >= -tol;
    let mut points: HashMap<Key, DVec3> = HashMap::new();
    let mut crossing = |a: u32, b: u32| -> Key {
        // a is on the positive side, b strictly negative.
        if d[a as usize].abs() <= tol {
            points.entry(Key::V(a)).or_insert(mesh.positions[a as usize]);
            return Key::V(a);
        }
        let k = Key::E(a.min(b), a.max(b));
        points.entry(k).or_insert_with(|| {
            let (pa, pb) = (mesh.positions[a as usize], mesh.positions[b as usize]);
            let s = d[a as usize] / (d[a as usize] - d[b as usize]);
            plane.project(pa + (pb - pa) * s)
        });
        k
    };
    // start -> (end, face id)
    let mut next: BTreeMap<Key, Vec<(Key, u32)>> = BTreeMap::new();
    for (ti, t) in mesh.triangles.iter().enumerate() {
        let (mut start, mut end) = (None, None);
        for k in 0..3 {
            let (i, j) = (t[k], t[(k + 1) % 3]);
            match (pos(i), pos(j)) {
                (true, false) => start = Some(crossing(i, j)),
                (false, true) => end = Some(crossing(j, i)),
                _ => {}
            }
        }
        if let (Some(s), Some(e)) = (start, end)
            && s != e {
                next.entry(s).or_default().push((e, mesh.face_ids[ti]));
            }
    }
    chain(next, &points)
}

fn chain(mut next: BTreeMap<Key, Vec<(Key, u32)>>, points: &HashMap<Key, DVec3>) -> Vec<SectionPolyline> {
    for v in next.values_mut() {
        v.reverse();
    }
    // Prefer starting open chains at keys that never appear as an end.
    let ends: std::collections::HashSet<Key> = next.values().flatten().map(|x| x.0).collect();
    let mut starts: Vec<Key> = next.keys().copied().filter(|k| !ends.contains(k)).collect();
    starts.extend(next.keys().copied());
    let mut out = Vec::new();
    for s in starts {
        while let Some((e, f)) = next.get_mut(&s).and_then(|l| l.pop()) {
            let mut keys = vec![s];
            let mut fids = vec![f];
            let mut cur = e;
            let mut closed = false;
            loop {
                if cur == s {
                    closed = true;
                    break;
                }
                keys.push(cur);
                match next.get_mut(&cur).and_then(|l| l.pop()) {
                    Some((n, f)) => {
                        fids.push(f);
                        cur = n;
                    }
                    None => break,
                }
            }
            let points = keys.iter().map(|k| points[k]).collect();
            out.push(SectionPolyline { points, face_ids: fids, closed });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::{cuboid, cylinder};

    #[test]
    fn box_section_square() {
        let m = cuboid(DVec3::ZERO, DVec3::new(2.0, 3.0, 4.0));
        let pl = Plane::XY.offset(1.0);
        let s = section(&m, &pl);
        assert_eq!(s.len(), 1);
        assert!(s[0].closed);
        assert!((s[0].signed_area(&pl) - 6.0).abs() < 1e-12);
        assert_eq!(s[0].face_ids.len(), s[0].points.len());
    }

    #[test]
    fn section_through_vertices_and_holes() {
        let m = cuboid(DVec3::ZERO, DVec3::ONE);
        let s = section(&m, &Plane::XY.offset(1.0));
        assert_eq!(s.len(), 1);
        assert!(s[0].closed);
        assert!((s[0].signed_area(&Plane::XY).abs() - 1.0).abs() < 1e-12);

        let b = cuboid(DVec3::splat(-5.0), DVec3::splat(5.0));
        let c = cylinder(DVec3::new(0.0, 0.0, -6.0), 2.0, 12.0, 32);
        let r = crate::boolean(&b, &c, crate::BoolOp::Difference).unwrap();
        let s = section(&r, &Plane::XY);
        assert_eq!(s.len(), 2);
        let areas: Vec<f64> = s.iter().map(|l| l.signed_area(&Plane::XY)).collect();
        assert!(areas.iter().any(|&a| (a - 100.0).abs() < 1e-9), "{areas:?}");
        assert!(areas.iter().any(|&a| a < 0.0), "{areas:?}");
    }
}
