//! Linear extrusion of planar regions (optionally drafted).

use super::common::{cap_tag, internal_edges, lift, regions_bbox, sample_regions, side_tag};
use super::draft::offset_dirs;
use crate::error::{invalid, KResult};
use crate::solid::Solid;
use crate::tess::{triangulate_polygon, SampledRegion, ShellBuilder, TessParams};
use cad_core::{Axis, DVec2, DVec3, Plane};
use cad_geom::{Curve2, Curve3, NurbsSurface, Region2, Surface};
use std::collections::HashMap;

/// Solid between `start` and `end` distances along `dir` (end > start).
/// `draft_angle` > 0 tapers the side faces inward with increasing distance.
pub fn extrude(feature: u64, plane: &Plane, regions: &[Region2], dir: DVec3, start: f64, end: f64, draft_angle: f64) -> KResult<Solid> {
    if !dir.is_finite() || !start.is_finite() || !end.is_finite() || !draft_angle.is_finite() {
        return invalid("extrude parameters must be finite");
    }
    if dir.length_squared() < 1e-24 {
        return invalid("extrude direction is zero");
    }
    let dir = dir.normalize();
    if dir.dot(plane.normal).abs() < 1e-9 {
        return invalid("extrude direction lies in the sketch plane");
    }
    if end - start <= 1e-9 {
        return invalid("extrude end must be greater than start");
    }
    if draft_angle.abs() >= std::f64::consts::FRAC_PI_2 - 1e-6 {
        return invalid("draft angle too large");
    }
    let bb = regions_bbox(regions);
    let size = bb.diagonal().max(end - start);
    let tp = TessParams::for_size(size);
    let sampled = sample_regions(regions, &tp)?;
    let internal = if draft_angle == 0.0 { internal_edges(&sampled, size * 1e-9) } else { Default::default() };
    let ctx = Ctx { feature, plane, dir, h: [start, end], tan: draft_angle.tan() };
    let mut b = ShellBuilder::new(size * 1e-9);
    for (ri, r) in sampled.iter().enumerate() {
        ctx.region(&mut b, ri, r, &internal)?;
    }
    b.finish()
}

struct Ctx<'a> {
    feature: u64,
    plane: &'a Plane,
    dir: DVec3,
    h: [f64; 2],
    tan: f64,
}

impl Ctx<'_> {
    /// Offset (outward) at distance h.
    fn off(&self, h: f64) -> f64 {
        -h * self.tan
    }

    fn region(&self, b: &mut ShellBuilder, ri: usize, r: &SampledRegion, internal: &std::collections::HashSet<(usize, usize, usize)>) -> KResult<()> {
        // Profile polygons at both ends (drafted).
        let mut ends: [Vec<Vec<DVec2>>; 2] = [Vec::new(), Vec::new()];
        for l in &r.loops {
            let m = offset_dirs(l);
            for (k, e) in ends.iter_mut().enumerate() {
                let o = self.off(self.h[k]);
                e.push(l.points.iter().zip(&m).map(|(p, d)| *p + *d * o).collect());
            }
        }
        let mut ids: [Vec<Vec<u32>>; 2] = [Vec::new(), Vec::new()];
        for k in 0..2 {
            for l in &ends[k] {
                ids[k].push(l.iter().map(|p| b.vertex(lift(self.plane, *p, self.dir, self.h[k]))).collect());
            }
        }
        // Caps.
        for (k, is_end) in [(0usize, false), (1usize, true)] {
            let tris = triangulate_polygon(&ends[k]);
            let flat: Vec<u32> = ids[k].iter().flatten().copied().collect();
            let pl = Plane { origin: self.plane.origin + self.dir * self.h[k], ..*self.plane };
            let f = b.add_face(cap_tag(self.feature, is_end, ri), Surface::Plane(pl));
            for t in tris {
                let (a, bb, c) = (flat[t[0]], flat[t[1]], flat[t[2]]);
                if is_end { b.tri(a, bb, c, f) } else { b.tri(a, c, bb, f) }
            }
        }
        // Sides, one face per segment.
        for (li, l) in r.loops.iter().enumerate() {
            let mut face_of: HashMap<usize, u32> = HashMap::new();
            let n = l.points.len();
            for i in 0..n {
                if internal.contains(&(ri, li, i)) {
                    continue;
                }
                let si = l.edge_segment[i];
                let f = match face_of.get(&si) {
                    Some(f) => *f,
                    None => {
                        let surf = self.side_surface(&l.segments[si].1, &ends, li, l, si);
                        let f = b.add_face(side_tag(self.feature, l.segments[si].0), surf);
                        face_of.insert(si, f);
                        f
                    }
                };
                let j = (i + 1) % n;
                b.quad(ids[0][li][i], ids[0][li][j], ids[1][li][j], ids[1][li][i], f);
            }
        }
        Ok(())
    }

    fn side_surface(&self, c: &Curve2, ends: &[Vec<Vec<DVec2>>; 2], li: usize, l: &crate::tess::SampledLoop, si: usize) -> Surface {
        let parallel = self.dir.dot(self.plane.normal).abs() > 1.0 - 1e-12;
        let pts: Vec<usize> = (0..l.points.len()).filter(|&i| l.edge_segment[i] == si).collect();
        if pts.is_empty() {
            return Surface::Faceted;
        }
        let first = pts[0];
        let last = (pts[pts.len() - 1] + 1) % l.points.len();
        let p3 = |k: usize, i: usize| lift(self.plane, ends[k][li][i], self.dir, self.h[k]);
        if self.tan == 0.0 {
            let base = Plane { origin: self.plane.origin + self.dir * self.h[0], ..*self.plane };
            return match c {
                Curve2::Line { a, b } => {
                    let (a3, b3) = (base.to_world(*a), base.to_world(*b));
                    Surface::Plane(Plane::new(a3, (b3 - a3).cross(self.dir), b3 - a3))
                }
                Curve2::Arc { center, radius, .. } | Curve2::Circle { center, radius } if parallel => Surface::Cylinder {
                    axis: Axis::new(base.to_world(*center), self.dir),
                    ref_dir: self.plane.x_dir,
                    radius: *radius,
                },
                _ => Surface::Extrusion { curve: Curve3::from_curve2_on_plane(c, &base), dir: self.dir },
            };
        }
        match c {
            Curve2::Line { .. } => {
                let (a0, b0, a1) = (p3(0, first), p3(0, last), p3(1, first));
                Surface::Plane(Plane::new(a0, (b0 - a0).cross(a1 - a0), b0 - a0))
            }
            Curve2::Arc { center, .. } | Curve2::Circle { center, .. } if parallel => {
                let r0 = (ends[0][li][first] - *center).length();
                let r1 = (ends[1][li][first] - *center).length();
                let dh = self.h[1] - self.h[0];
                let origin = lift(self.plane, *center, self.dir, self.h[0]);
                Surface::Cone {
                    axis: Axis::new(origin, self.dir),
                    ref_dir: self.plane.x_dir,
                    radius: r0,
                    half_angle: ((r1 - r0) / dh).atan(),
                }
            }
            _ => {
                let mut idx = pts.clone();
                idx.push(last);
                let grid: Vec<Vec<DVec3>> = idx.iter().map(|&i| vec![p3(0, i), p3(1, i)]).collect();
                Surface::Nurbs(NurbsSurface::from_grid_bilinear(&grid))
            }
        }
    }
}
