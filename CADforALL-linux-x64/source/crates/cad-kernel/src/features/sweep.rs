//! Sweep of planar regions along a path of 3D curves.

use super::common::{cap_tag, regions_bbox, sample_regions, side_tag};
use super::path::{chain_curves, rmf_rotations, sample_path};
use crate::error::{invalid, KResult};
use crate::solid::Solid;
use crate::tess::{triangulate_polygon, ShellBuilder, TessParams};
use cad_core::{DMat3, DQuat, DVec3, Plane};
use cad_geom::{Curve3, NurbsSurface, Region2, Surface};
use std::collections::HashMap;

/// Sweep `regions` along `path`. The profile stays where it is at the path
/// start and is carried along with rotation-minimising frames (or only
/// translated when `keep_orientation`); `twist` (radians) is applied
/// linearly along the path. Sharp path corners are mitred.
pub fn sweep(feature: u64, plane: &Plane, regions: &[Region2], path: &[Curve3], keep_orientation: bool, twist: f64) -> KResult<Solid> {
    let pb = regions_bbox(regions);
    let plen: f64 = path.iter().map(|c| c.length()).sum();
    let size = pb.diagonal().max(plen).max(1e-6);
    let curves = chain_curves(path, size * 1e-6)?;
    if plen < size * 1e-9 {
        return invalid("sweep path has zero length");
    }
    // Straight path without twist: exact extrusion.
    if let [Curve3::Line { a, b }] = curves.as_slice()
        && twist == 0.0
        && (*b - *a).dot(plane.normal).abs() > 1e-9 * (*b - *a).length()
    {
        return super::extrude::extrude(feature, plane, regions, *b - *a, 0.0, (*b - *a).length(), 0.0);
    }
    let tp = TessParams::for_size(size);
    let max_seg = if twist != 0.0 { plen * tp.angle_tol / twist.abs() } else { f64::INFINITY };
    let mut st = sample_path(&curves, &tp, max_seg);
    let closed = (curves[0].start() - curves.last().unwrap().end()).length() < size * 1e-7;
    if closed {
        st.pop();
    }
    let total = st.last().unwrap().s.max(1e-12);
    let mut rots = if keep_orientation { vec![DMat3::IDENTITY; st.len()] } else { rmf_rotations(&st) };
    if closed && !keep_orientation {
        // Distribute the frame mismatch after one loop.
        let mut ext = st.clone();
        ext.push(st[0]);
        ext.last_mut().unwrap().s = total + (st[0].p - st.last().unwrap().p).length();
        let r = rmf_rotations(&ext);
        let rl = *r.last().unwrap();
        let x = cad_core::any_perpendicular(st[0].t);
        let y = rl * x;
        let phi = x.cross(y).dot(st[0].t).atan2(x.dot(y));
        let full = ext.last().unwrap().s;
        for (i, q) in rots.iter_mut().enumerate() {
            *q = DMat3::from_quat(DQuat::from_axis_angle(st[i].t, -phi * st[i].s / full)) * *q;
        }
    }
    let p0 = st[0].p;
    let xf: Vec<Box<dyn Fn(DVec3) -> DVec3>> = st
        .iter()
        .zip(&rots)
        .map(|(s, q)| {
            let tw = DMat3::from_quat(DQuat::from_axis_angle(s.t, twist * s.s / total));
            let m = tw * *q;
            let (pi, miter) = (s.p, s.miter);
            Box::new(move |x: DVec3| {
                let mut v = m * (x - p0);
                if let Some((b, k)) = miter {
                    v += b * ((k - 1.0) * v.dot(b));
                }
                pi + v
            }) as Box<dyn Fn(DVec3) -> DVec3>
        })
        .collect();
    let sampled = sample_regions(regions, &tp)?;
    let mut b = ShellBuilder::new(size * 1e-9);
    let ns = st.len();
    for (ri, r) in sampled.iter().enumerate() {
        let ids: Vec<Vec<Vec<u32>>> = r
            .loops
            .iter()
            .map(|l| xf.iter().map(|f| l.points.iter().map(|p| b.vertex(f(plane.to_world(*p)))).collect()).collect())
            .collect();
        if !closed {
            let tris = triangulate_polygon(&r.polygons());
            for (k, is_end) in [(0usize, false), (ns - 1, true)] {
                let o = xf[k](plane.origin);
                let n = (xf[k](plane.origin + plane.normal) - o).normalize();
                let x = xf[k](plane.origin + plane.x_dir) - o;
                let f = b.add_face(cap_tag(feature, is_end, ri), Surface::Plane(Plane::new(o, n, x)));
                let flat: Vec<u32> = ids.iter().flat_map(|l| l[k].iter().copied()).collect();
                for t in &tris {
                    let (x0, x1, x2) = (flat[t[0]], flat[t[1]], flat[t[2]]);
                    if is_end { b.tri(x0, x1, x2, f) } else { b.tri(x0, x2, x1, f) }
                }
            }
        }
        for (li, l) in r.loops.iter().enumerate() {
            let np = l.points.len();
            let mut face_of: HashMap<usize, u32> = HashMap::new();
            for i in 0..np {
                let si = l.edge_segment[i];
                let f = *face_of.entry(si).or_insert_with(|| {
                    // Bilinear surface through the segment's sampled grid.
                    let idx: Vec<usize> = (0..np).filter(|&k| l.edge_segment[k] == si).chain([(i_last(l, si) + 1) % np]).collect();
                    let grid: Vec<Vec<DVec3>> =
                        (0..ns).map(|k| idx.iter().map(|&p| b.position(ids[li][k][p])).collect()).collect();
                    b.add_face(side_tag(feature, l.segments[si].0), Surface::Nurbs(NurbsSurface::from_grid_bilinear(&grid)))
                });
                let j = (i + 1) % np;
                let nk = if closed { ns } else { ns - 1 };
                for k in 0..nk {
                    let k2 = (k + 1) % ns;
                    b.quad(ids[li][k][i], ids[li][k][j], ids[li][k2][j], ids[li][k2][i], f);
                }
            }
        }
    }
    let mut s = b.finish()?;
    s.exact = false;
    Ok(s)
}

fn i_last(l: &crate::tess::SampledLoop, si: usize) -> usize {
    (0..l.points.len()).rev().find(|&k| l.edge_segment[k] == si).unwrap_or(0)
}
