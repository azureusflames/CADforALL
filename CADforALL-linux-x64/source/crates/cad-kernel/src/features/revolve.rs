//! Revolution of planar regions about an axis lying in the sketch plane.

use super::common::{cap_tag, internal_edges, regions_bbox, sample_regions, side_tag};
use crate::error::{invalid, KResult};
use crate::solid::Solid;
use crate::tess::{triangulate_polygon, SampledRegion, ShellBuilder, TessParams};
use cad_core::{Axis, DMat4, DVec3, Plane};
use cad_geom::{Curve2, Curve3, Region2, Surface};
use std::collections::{HashMap, HashSet};
use std::f64::consts::TAU;

/// Revolve `regions` about `axis` from `start_angle` to `end_angle`
/// (radians, end > start; a sweep of 2pi gives a closed body without caps).
pub fn revolve(feature: u64, plane: &Plane, regions: &[Region2], axis: &Axis, start_angle: f64, end_angle: f64) -> KResult<Solid> {
    if !start_angle.is_finite() || !end_angle.is_finite() || !axis.origin.is_finite() || !axis.dir.is_finite() || axis.dir.length_squared() < 1e-24 {
        return invalid("revolve parameters must be finite and axis non-zero");
    }
    let sweep = (end_angle - start_angle).min(TAU);
    if sweep <= 1e-9 {
        return invalid("revolve angle must be positive");
    }
    let full = sweep >= TAU - 1e-9;
    let ax = Axis::new(axis.origin, axis.dir);
    let bb = regions_bbox(regions);
    let size = bb.diagonal().max(1e-6);
    if ax.dir.dot(plane.normal).abs() > 1e-6 || plane.signed_distance(ax.origin).abs() > size * 1e-6 {
        return invalid("revolve axis must lie in the sketch plane");
    }
    let tp = TessParams::for_size(size);
    let sampled = sample_regions(regions, &tp)?;
    // Profile must stay on one side of the axis.
    let side_dir = plane.normal.cross(ax.dir);
    let mut rmax: f64 = 0.0;
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for r in &sampled {
        for l in &r.loops {
            for p in &l.points {
                let d = (plane.to_world(*p) - ax.origin).dot(side_dir);
                lo = lo.min(d);
                hi = hi.max(d);
                rmax = rmax.max(d.abs());
            }
        }
    }
    if lo < -size * 1e-7 && hi > size * 1e-7 {
        return invalid("profile crosses the revolve axis");
    }
    if rmax < size * 1e-7 {
        return invalid("profile lies on the revolve axis");
    }
    let n = tp.arc_segments(rmax, sweep).max(if full { 3 } else { 1 });
    let rots: Vec<DMat4> = (0..=n).map(|k| ax.rotation(start_angle + sweep * k as f64 / n as f64)).collect();
    let internal = internal_edges(&sampled, size * 1e-9);
    let mut b = ShellBuilder::new(size * 1e-9);
    let ctx = Ctx { feature, plane, axis: ax, rots, full, ref_dir: side_dir.normalize() };
    for (ri, r) in sampled.iter().enumerate() {
        ctx.region(&mut b, ri, r, &internal);
    }
    b.finish()
}

struct Ctx<'a> {
    feature: u64,
    plane: &'a Plane,
    axis: Axis,
    rots: Vec<DMat4>,
    full: bool,
    ref_dir: DVec3,
}

impl Ctx<'_> {
    fn region(&self, b: &mut ShellBuilder, ri: usize, r: &SampledRegion, internal: &HashSet<(usize, usize, usize)>) {
        let ns = self.rots.len();
        // ids[loop][station][point]
        let ids: Vec<Vec<Vec<u32>>> = r
            .loops
            .iter()
            .map(|l| {
                self.rots
                    .iter()
                    .map(|m| l.points.iter().map(|p| b.vertex(m.transform_point3(self.plane.to_world(*p)))).collect())
                    .collect()
            })
            .collect();
        if !self.full {
            let tris = triangulate_polygon(&r.polygons());
            for (k, is_end) in [(0usize, false), (ns - 1, true)] {
                let pl = self.plane.transformed(&self.rots[k]);
                let f = b.add_face(cap_tag(self.feature, is_end, ri), Surface::Plane(pl));
                let flat: Vec<u32> = ids.iter().flat_map(|l| l[k].iter().copied()).collect();
                for t in &tris {
                    let (x, y, z) = (flat[t[0]], flat[t[1]], flat[t[2]]);
                    if is_end { b.tri(x, y, z, f) } else { b.tri(x, z, y, f) }
                }
            }
        }
        for (li, l) in r.loops.iter().enumerate() {
            let mut face_of: HashMap<usize, u32> = HashMap::new();
            let np = l.points.len();
            for i in 0..np {
                if internal.contains(&(ri, li, i)) {
                    continue;
                }
                let si = l.edge_segment[i];
                let f = *face_of.entry(si).or_insert_with(|| {
                    let surf = self.surface(&l.segments[si].1);
                    b.add_face(side_tag(self.feature, l.segments[si].0), surf)
                });
                let j = (i + 1) % np;
                for k in 0..ns - 1 {
                    b.quad(ids[li][k][i], ids[li][k][j], ids[li][k + 1][j], ids[li][k + 1][i], f);
                }
            }
        }
    }

    /// Exact surface swept by a profile segment.
    fn surface(&self, c: &Curve2) -> Surface {
        let ax = &self.axis;
        let tol = 1e-9 * (1.0 + (self.plane.origin - ax.origin).length());
        let zr = |p: DVec3| ((p - ax.origin).dot(ax.dir), ax.distance(p));
        match c {
            Curve2::Line { a, b } => {
                let (za, ra) = zr(self.plane.to_world(*a));
                let (zb, rb) = zr(self.plane.to_world(*b));
                let tol = tol.max(1e-9 * (za.abs() + zb.abs() + ra + rb));
                if (ra - rb).abs() < tol {
                    Surface::Cylinder { axis: *ax, ref_dir: self.ref_dir, radius: ra }
                } else if (za - zb).abs() < tol {
                    Surface::Plane(Plane::new(ax.origin + ax.dir * za, ax.dir, self.ref_dir))
                } else {
                    Surface::Cone {
                        axis: Axis::new(ax.origin + ax.dir * za, ax.dir),
                        ref_dir: self.ref_dir,
                        radius: ra,
                        half_angle: ((rb - ra) / (zb - za)).atan(),
                    }
                }
            }
            Curve2::Arc { center, radius, .. } | Curve2::Circle { center, radius } => {
                let c3 = self.plane.to_world(*center);
                let (zc, rc) = zr(c3);
                if rc < 1e-9 * (1.0 + radius) {
                    Surface::Sphere { center: ax.closest_point(c3), dir: ax.dir, ref_dir: self.ref_dir, radius: *radius }
                } else {
                    Surface::Torus { center: ax.origin + ax.dir * zc, dir: ax.dir, ref_dir: self.ref_dir, major: rc, minor: *radius }
                }
            }
            _ => Surface::Revolution { curve: Curve3::from_curve2_on_plane(c, self.plane), axis: *ax },
        }
    }
}
