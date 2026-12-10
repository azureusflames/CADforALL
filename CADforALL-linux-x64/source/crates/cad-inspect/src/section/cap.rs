//! Solid caps on the cut: closed section loops of a body, triangulated in the
//! plane and trimmed by the other planes of the section.

use super::clip::clip_triangle;
use super::spec::{SectionMode, SectionSpec};
use cad_core::{DVec2, DVec3};
use cad_mesh::Mesh;

/// The cap of one body on one plane.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cap {
    /// Index of the plane in [`SectionSpec::planes`].
    pub plane: usize,
    /// Triangles facing along the plane normal (towards the removed side).
    pub triangles: Vec<[DVec3; 3]>,
    /// Closed section loops before trimming by the other planes (world, on
    /// the plane; counter-clockwise around material seen from the normal).
    pub loops: Vec<Vec<DVec3>>,
    /// Area of `triangles` (after trimming).
    pub area: f64,
}

fn box_corners(b: &cad_core::BBox3) -> [DVec3; 8] {
    let (a, z) = (b.min, b.max);
    [0, 1, 2, 3, 4, 5, 6, 7].map(|i| DVec3::new(if i & 1 == 0 { a.x } else { z.x }, if i & 2 == 0 { a.y } else { z.y }, if i & 4 == 0 { a.z } else { z.z }))
}

fn tri_area(t: &[DVec3; 3]) -> f64 {
    (t[1] - t[0]).cross(t[2] - t[0]).length() * 0.5
}

/// Caps of `mesh` (closed, outward oriented) for every plane of `spec`.
/// Open section chains (non-watertight input) are ignored.
pub fn body_caps(mesh: &Mesh, spec: &SectionSpec) -> Vec<Cap> {
    let bb = mesh.bbox();
    if bb.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (i, c) in spec.planes.iter().enumerate() {
        // quick reject: plane misses the box
        let (lo, hi) = box_corners(&bb).iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
            let d = c.distance(*p);
            (lo.min(d), hi.max(d))
        });
        if lo > 0.0 || hi < 0.0 {
            continue;
        }
        let plane = c.plane();
        let loops: Vec<Vec<DVec3>> = cad_mesh::section::section(mesh, &plane)
            .into_iter()
            .filter(|p| p.closed && p.points.len() >= 3)
            .map(|p| p.points)
            .collect();
        if loops.is_empty() {
            continue;
        }
        let loops2: Vec<Vec<DVec2>> = loops.iter().map(|l| l.iter().map(|p| plane.to_local(*p)).collect()).collect();
        let flat: Vec<DVec2> = loops2.iter().flatten().copied().collect();
        let tris = cad_kernel::tess::triangulate_polygon(&loops2);
        let bounds = SectionSpec { planes: spec.cap_bounds(i), mode: SectionMode::KeepInside };
        let mut triangles = Vec::with_capacity(tris.len());
        for t in tris {
            let w = t.map(|k| plane.to_world(flat[k]));
            // keep the orientation along the plane normal
            let w = if (w[1] - w[0]).cross(w[2] - w[0]).dot(c.normal) < 0.0 { [w[0], w[2], w[1]] } else { w };
            triangles.extend(clip_triangle(w, &bounds));
        }
        let area = triangles.iter().map(tri_area).sum();
        out.push(Cap { plane: i, triangles, loops, area });
    }
    out
}
